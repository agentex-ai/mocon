#include "llama.h"
#include <algorithm>
#include <array>
#include <charconv>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <filesystem>
#include <limits>
#include <memory>
#include <stdexcept>
#include <string>
#include <vector>

#ifdef _WIN32
#include <fcntl.h>
#include <io.h>
#endif

namespace {
constexpr std::size_t hidden_size = 1024;
constexpr std::uint32_t context_size = 8192;
constexpr std::uint32_t batch_size = 512;
constexpr char hello[] = "mocon-valen-v1\n";

void write(const void *data, std::size_t size) {
    if (std::fwrite(data, 1, size, stdout) != size || std::fflush(stdout) != 0) {
        throw std::runtime_error("could not write a response");
    }
}
}

#ifdef _WIN32
int wmain(int argc, wchar_t **argv) try {
    _setmode(_fileno(stdin), _O_BINARY);
    _setmode(_fileno(stdout), _O_BINARY);
#else
int main(int argc, char **argv) try {
#endif
    if (argc != 3) {
        throw std::runtime_error("Usage: mocon-valen-worker <model.gguf> <threads>");
    }
    const auto model_path = std::filesystem::path(argv[1]).u8string();
    const auto thread_text = std::filesystem::path(argv[2]).string();
    int threads = 0;
    const auto parsed = std::from_chars(thread_text.data(), thread_text.data() + thread_text.size(), threads);
    if (parsed.ec != std::errc{} || parsed.ptr != thread_text.data() + thread_text.size() || threads <= 0) {
        throw std::runtime_error("invalid thread count");
    }

    ggml_backend_load_all();
    auto model_params = llama_model_default_params();
    model_params.n_gpu_layers = 0;
    const std::unique_ptr<llama_model, decltype(&llama_model_free)> model(
        llama_model_load_from_file(model_path.c_str(), model_params), llama_model_free);
    if (!model || llama_model_n_embd_out(model.get()) != hidden_size) {
        throw std::runtime_error("expected a VALEN GGUF with a 1024-wide hidden state");
    }
    auto context_params = llama_context_default_params();
    context_params.n_ctx = context_size;
    context_params.n_batch = batch_size;
    context_params.n_ubatch = batch_size;
    context_params.n_threads = threads;
    context_params.n_threads_batch = threads;
    context_params.embeddings = true;
    context_params.pooling_type = LLAMA_POOLING_TYPE_LAST;
    const std::unique_ptr<llama_context, decltype(&llama_free)> ctx(
        llama_init_from_model(model.get(), context_params), llama_free);
    if (!ctx) {
        throw std::runtime_error("could not create the VALEN inference context");
    }

    write(hello, sizeof(hello) - 1);
    const auto *vocab = llama_model_get_vocab(model.get());
    std::vector<llama_token> tokens(context_size);
    std::array<unsigned char, 4> header{};
    while (const auto got = std::fread(header.data(), 1, header.size(), stdin)) {
        const auto size = std::uint32_t(header[0]) | (std::uint32_t(header[1]) << 8)
            | (std::uint32_t(header[2]) << 16) | (std::uint32_t(header[3]) << 24);
        if (got != header.size() || size == 0 || size > 128 * 1024) {
            throw std::runtime_error("invalid VALEN request size");
        }
        std::string prompt(size, '\0');
        if (std::fread(prompt.data(), 1, size, stdin) != size) {
            throw std::runtime_error("incomplete VALEN request");
        }
        const auto count = llama_tokenize(vocab, prompt.data(), size, tokens.data(),
                                          static_cast<int>(tokens.size()), true, true);
        if (count <= 0) {
            throw std::runtime_error("VALEN prompt does not fit the model context");
        }
        llama_memory_clear(llama_get_memory(ctx.get()), false);
        for (int offset = 0; offset < count;) {
            const int length = (std::min)(static_cast<int>(batch_size), count - offset);
            if (llama_decode(ctx.get(), llama_batch_get_one(tokens.data() + offset, length)) != 0) {
                throw std::runtime_error("VALEN prompt decoding failed");
            }
            offset += length;
        }
        const auto *hidden = llama_get_embeddings_seq(ctx.get(), 0);
        if (!hidden) {
            throw std::runtime_error("VALEN decoder returned no hidden state");
        }
        static_assert(sizeof(float) == 4 && std::numeric_limits<float>::is_iec559);
        std::array<unsigned char, hidden_size * 4> response{};
        for (std::size_t i = 0; i < hidden_size; ++i) {
            std::uint32_t bits;
            std::memcpy(&bits, hidden + i, sizeof(bits));
            for (std::size_t byte = 0; byte < 4; ++byte) {
                response[i * 4 + byte] = static_cast<unsigned char>(bits >> (byte * 8));
            }
        }
        write(response.data(), response.size());
    }
    return 0;
} catch (const std::exception &error) {
    std::fprintf(stderr, "%s\n", error.what());
    return 1;
}
