#include "MoconModel.h"

#include "common.h"
#include "ggml-backend.h"
#include "llama.h"
#include "server-context.h"

#include <algorithm>
#include <atomic>
#include <condition_variable>
#include <cstdlib>
#include <filesystem>
#include <fstream>
#include <mutex>
#include <string_view>
#include <thread>

namespace {
// ponytail: one loaded model bounds mobile RAM. Add model scheduling when simultaneous jobs are supported.
std::atomic_flag occupied = ATOMIC_FLAG_INIT;

struct ChatRequest {
    std::function<bool()> canceled;
    server_http_req request;

    ChatRequest(const server_http_req &incoming, const std::atomic<bool> &stopping)
        : canceled([&incoming, &stopping] { return stopping || incoming.should_stop(); }),
          request{incoming.params, {}, incoming.path, incoming.query_string,
                  incoming.body, {}, canceled} {}
};

server_http_res_ptr error_reply(int status, const char *body) {
    auto response = std::make_unique<server_http_res>();
    response->status = status;
    response->data = body;
    return response;
}
}

struct MoconModel {
    std::atomic<bool> stopping{false};
    std::atomic<int32_t> port{0};
    std::mutex mutex;
    std::condition_variable changed;
    std::thread thread;

    void stop() {
        std::lock_guard lock(mutex);
        stopping = true;
        changed.notify_all();
    }

    int32_t serve_system(MoconModelReply reply, const std::string &token) {
        common_params params;
        params.hostnames = {"127.0.0.1"};
        params.api_keys = {token};
        params.port = 0;
        params.n_threads_http = 2;
        server_http_context http;
        if (!http.init(params)) return -1;
        http.post("/v1/chat/completions", [&](const server_http_req &incoming) -> server_http_res_ptr {
            if (incoming.body.size() > 64 * 1024 || !incoming.files.empty()) {
                return error_reply(413, R"({"error":{"message":"System model request too large"}})");
            }
            ChatRequest request(incoming, stopping);
            const auto canceled = [](void *context) -> int32_t {
                return static_cast<ChatRequest *>(context)->canceled();
            };
            std::unique_ptr<char, decltype(&std::free)> response(
                reply(incoming.body.c_str(), canceled, &request), std::free);
            if (!response) return error_reply(502, R"({"error":{"message":"System model unavailable or response invalid"}})");
            return error_reply(200, response.get());
        });
        if (!http.start()) return -1;
        {
            std::unique_lock lock(mutex);
            if (!stopping) {
                http.is_ready = true;
                port = http.port;
                changed.wait(lock, [&] { return stopping.load(); });
            }
        }
        http.is_ready = false;
        http.stop();
        http.join();
        return -2;
    }

    int32_t serve(const std::string &path, const std::string &token) {
        char magic[4]{};
        std::ifstream file(std::filesystem::u8path(path), std::ios::binary);
        if (!file.read(magic, sizeof(magic)) || std::string_view(magic, sizeof(magic)) != "GGUF") {
            return -1;
        }
        file.close();
        static std::once_flag initialized;
        std::call_once(initialized, [] {
            common_init();
            ggml_backend_load_all();
            llama_backend_init();
        });
        common_params params;
        params.model.path = path;
        params.model_alias.insert("mocon-on-device");
        params.hostnames = {"127.0.0.1"};
        params.api_keys = {token};
        params.port = 0;
        params.n_ctx = 8192;
        params.n_parallel = 1;
        params.n_predict = 512;
        params.n_threads_http = 2;
        params.timeout_read = 5;
        params.timeout_write = 10;
        params.cpuparams.n_threads = std::clamp(static_cast<int>(std::thread::hardware_concurrency()), 1, 6);
        params.cpuparams_batch.n_threads = params.cpuparams.n_threads;
        params.sampling.temp = 0;
        params.enable_reasoning = 0;
        params.cache_ram_mib = 0;
        params.cache_idle_slots = false;
        params.use_jinja = true;
        params.load_progress_callback = [](float, void *model) {
            return !static_cast<MoconModel *>(model)->stopping.load();
        };
        params.load_progress_callback_user_data = this;

        server_context context;
        server_routes routes(params, context);
        if (stopping || !context.load_model(params) || stopping) {
            return stopping ? -2 : -1;
        }
        routes.update_meta(context);
        server_http_context http;
        if (!http.init(params)) {
            return -1;
        }
        http.post("/v1/chat/completions", [&](const server_http_req &incoming) -> server_http_res_ptr {
            if (incoming.body.size() > 2 * 1024 * 1024 || !incoming.files.empty()) {
                return error_reply(413, R"({"error":{"message":"Request too large"}})");
            }
            try {
                auto keep = std::make_shared<ChatRequest>(incoming, stopping);
                auto response = routes.post_chat_completions(keep->request);
                // The upstream stream retains the request until its final chunk.
                if (response->is_stream()) {
                    response->next = [keep, next = std::move(response->next)](std::string &chunk) {
                        return next(chunk);
                    };
                }
                return response;
            } catch (...) {
                return error_reply(400, R"({"error":{"message":"Invalid chat request"}})");
            }
        });
        if (!http.start()) {
            return -1;
        }

        // A metrics reply proves start_loop has entered the queue before terminate can run.
        auto probe = context.get_response_reader();
        server_task started(SERVER_TASK_TYPE_METRICS);
        started.id = probe.get_new_id();
        probe.post_task(std::move(started));
        bool ended = false;
        std::thread inference([&] {
            try {
                context.start_loop();
            } catch (...) {
                // The listener is drained on the serving thread below.
            }
            std::lock_guard lock(mutex);
            ended = true;
            changed.notify_all();
        });
        const bool loop_started = [&] {
            try {
                return probe.next([&] {
                    std::lock_guard lock(mutex);
                    return ended;
                }) != nullptr;
            } catch (...) {
                // Stop during shutdown is safe once the queue has returned a response.
                return false;
            }
        }();
        {
            std::unique_lock lock(mutex);
            if (loop_started && !ended && !stopping) {
                http.is_ready = true;
                port = http.port;
                changed.wait(lock, [&] { return stopping.load() || ended; });
            }
        }
        const bool requested = stopping.load();
        stopping = true;
        http.is_ready = false;
        http.stop();
        // Join the HTTP handlers first so request destructors can still cancel queued decode work.
        http.join();
        context.terminate();
        inference.join();
        return requested ? -2 : -1;
    }
};

template<typename Serve>
static MoconModel *start_model(const char *bearer, Serve serve) {
    if (!bearer) return nullptr;
    const std::string_view key(bearer);
    if (key.size() != 64 || key.find_first_not_of("0123456789abcdef") != key.npos) return nullptr;
    if (occupied.test_and_set()) return nullptr;
    try {
        auto model = std::make_unique<MoconModel>();
        model->thread = std::thread([handle = model.get(), serve, token = std::string(bearer)] {
            try {
                handle->port = serve(*handle, token);
            } catch (...) {
                handle->port = -1;
            }
        });
        return model.release();
    } catch (...) {
        occupied.clear();
        return nullptr;
    }
}

MoconModel *mocon_model_start(const char *path, const char *bearer) {
    if (!path || !*path) return nullptr;
    try {
        return start_model(bearer, [path = std::string(path)](MoconModel &model, const std::string &token) {
            return model.serve(path, token);
        });
    } catch (...) {
        return nullptr;
    }
}

MoconModel *mocon_model_start_system(MoconModelReply reply, const char *bearer) {
    if (!reply) return nullptr;
    return start_model(bearer, [reply](MoconModel &model, const std::string &token) {
        return model.serve_system(reply, token);
    });
}

int32_t mocon_model_port(const MoconModel *model) {
    return model ? model->port.load() : -1;
}

void mocon_model_stop(MoconModel *model) {
    if (model) model->stop();
}

void mocon_model_destroy(MoconModel *model) {
    if (!model) return;
    model->stop();
    model->thread.join();
    delete model;
    occupied.clear();
}
