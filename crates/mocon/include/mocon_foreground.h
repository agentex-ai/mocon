#ifndef MOCON_FOREGROUND_H
#define MOCON_FOREGROUND_H

#include <stddef.h>
#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct MoconWorker MoconWorker;
typedef struct MoconWorkspace MoconWorkspace;
typedef struct MoconIntent MoconIntent;
typedef struct MoconLocalHome MoconLocalHome;

enum {
    MOCON_WORKER_ACTIVE = 0,
    MOCON_WORKER_OFFLINE = 1,
    MOCON_WORKER_LEASE_EXPIRY = 2,
    MOCON_WORKER_FAILED = -1,
    MOCON_WORKER_INVALID_HANDLE = -2
};

/* Strings are NUL-terminated UTF-8. start copies them before returning. */
MoconWorker *mocon_worker_start(const char *directory, const char *endpoint, const char *token);
/* Use the DER certificate validated during LAN pairing. NULL and 0 use platform trust. */
MoconWorker *mocon_worker_start_pinned(const char *directory, const char *endpoint, const char *token,
                                      const uint8_t *certificate, size_t length);
/* Routes is JSON with home and optional pin, lan, lan_pin fields. Both routes in a dual pairing need pins. */
MoconWorker *mocon_worker_start_routes(const char *directory, const char *routes, const char *token);

/* Android system inference. The callback writes UTF-8 JSON and returns its byte length or zero. */
typedef size_t (*MoconSystemGenerate)(void *context, const uint8_t *prompt, size_t length,
                                      uint8_t *reply, size_t capacity);
typedef void (*MoconSystemRelease)(void *context);
/* Takes ownership of context when both callbacks are supplied, including startup failure. */
MoconWorker *mocon_worker_start_system(const char *directory, const char *routes, const char *token,
                                      const char *alias, void *context,
                                      MoconSystemGenerate generate, MoconSystemRelease release);

/* May be called repeatedly. Signals the worker without waiting for the network. */
void mocon_worker_stop(const MoconWorker *worker);

/* Active includes the initial connection. The home node reports readiness. */
int32_t mocon_worker_status(const MoconWorker *worker);

/* Returns the UTF-8 error size, including NUL, or 0. Pass NULL to query size. */
size_t mocon_worker_error(const MoconWorker *worker, char *buffer, size_t capacity);

/* Call once, off the UI thread, after all other calls using the handle return. */
void mocon_worker_destroy(MoconWorker *worker);

/* Private phone workspace. Only an authenticated loopback listener is opened. */
/* All calls using this handle are serialized off the UI thread. Port 0 detaches the model. */
MoconLocalHome *mocon_local_home_open(const char *directory, const char *token);
uint16_t mocon_local_home_port(const MoconLocalHome *home);
bool mocon_local_home_set_model(MoconLocalHome *home, uint16_t port, const char *bearer);
/* As for mocon_worker_start_system, takes ownership of context when both callbacks are supplied. */
bool mocon_local_home_set_system(MoconLocalHome *home, void *context,
                                 MoconSystemGenerate generate, MoconSystemRelease release);
void mocon_local_home_close(MoconLocalHome *home);

/* Run workspace calls off the UI thread. A single workspace handle is used serially. */
/* Returns {"data":...} or {"error":...,"status":...}. Free returned strings using mocon_workspace_free. */
char *mocon_workspace_pair(const char *invitation, const char *device_name);
/* Pass the data object returned by pair as UTF-8 JSON. Store it in the platform credential store. */
MoconWorkspace *mocon_workspace_open(const char *pairing);
/* Open a standalone workspace with its own on-device history. No pairing is created. */
MoconWorkspace *mocon_workspace_open_local(const char *directory);
bool mocon_workspace_set_local_model(MoconWorkspace *workspace, uint16_t port, const char *bearer);
/* path is relative to the authenticated household API. NULL body sends GET. POST requires a key. */
char *mocon_workspace_request(const MoconWorkspace *workspace, const char *path,
                              const char *body, const char *idempotency_key);
/* Save a confirmed reply line or revoke a memory revision. NULL body revokes. */
char *mocon_workspace_change_memory(const MoconWorkspace *workspace, const char *path, const char *body);
/* Search titles and notes. before=0 starts at the newest page. */
char *mocon_workspace_search_knowledge(const MoconWorkspace *workspace, const char *query, int64_t before);
char *mocon_workspace_search_knowledge_filtered(const MoconWorkspace *workspace,
                                               const char *query, int64_t before, bool issues_only);
/* Save a run as a knowledge page with a NULL body, or revise an existing page with JSON. */
char *mocon_workspace_change_knowledge(const MoconWorkspace *workspace, const char *path, const char *body);
/* operation is create, edit, run, or delete. Create uses empty id and revision.
   Run and delete use an empty body. Retry the same operation with the same idempotency key. */
char *mocon_workspace_change_schedule(const MoconWorkspace *workspace, const char *operation,
                                      const char *schedule_id, const char *revision,
                                      const char *idempotency_key, const char *body);
/* Set title, pinned, or archived on a shared task. The reply contains the updated task. */
char *mocon_workspace_edit_task(const MoconWorkspace *workspace, const char *task_id,
                               const char *change);
/* Stage a selected local file on the household node. The reply contains its upload ID. */
char *mocon_workspace_upload_document(const MoconWorkspace *workspace, const char *local_file);
char *mocon_workspace_upload_library_document(const MoconWorkspace *workspace, const char *local_file);
/* Discard a staged document before submitting it with a run. */
char *mocon_workspace_discard_document(const MoconWorkspace *workspace, const char *upload_id);
/* NULL directory returns source metadata. Otherwise returns the path to a verified PDF.
   The caller owns cleanup of a successfully downloaded temporary file. */
char *mocon_workspace_library_source(const MoconWorkspace *workspace, const char *reference,
                                     const char *preview_directory);
/* NULL directory returns the cited line. Otherwise downloads a verified copy in the given format.
   Use format "image" for a JPEG or PNG attachment. The caller removes the file after preview. */
char *mocon_workspace_run_source(const MoconWorkspace *workspace, const char *run_id,
                                 const char *reference, const char *format, const char *preview_directory);
/* Returns the path to a verified DOCX, XLSX or PPTX file. The caller removes it after preview. */
char *mocon_workspace_office_artifact(const MoconWorkspace *workspace, const char *run_id,
                                     uint32_t number, const char *format, const char *preview_directory);
/* Returns the path to a verified MP4 file. The caller removes it after playback. */
char *mocon_workspace_video_artifact(const MoconWorkspace *workspace, const char *run_id,
                                    uint32_t number, const char *preview_directory);
/* Returns a loopback address for a shared web project. Closing the workspace also closes the project. */
char *mocon_workspace_open_project(const MoconWorkspace *workspace, const char *run_id, uint32_t number);
void mocon_workspace_close_project(const MoconWorkspace *workspace, const char *address);
/* NULL until this workspace learns a pinned relay. Save the returned credential in the same store. */
char *mocon_workspace_updated_pairing(const MoconWorkspace *workspace);
/* WebRTC builds only. NULL while TCP is used. Free the loopback proxy descriptor after use. */
char *mocon_workspace_relay_proxy(const MoconWorkspace *workspace);
void mocon_workspace_relay_proxy_failed(const MoconWorkspace *workspace, uint16_t port);
/* Start the foreground worker against an authenticated embedded model on 127.0.0.1. */
MoconWorker *mocon_workspace_start_worker(const MoconWorkspace *workspace, const char *directory,
                                          uint16_t port, const char *model, const char *bearer);
void mocon_workspace_close(MoconWorkspace *workspace);
void mocon_workspace_free(char *string);

/* Local draft recommendation. Serialize calls per handle on a background thread. */
MoconIntent *mocon_intent_open(const char *directory);
/* request is UTF-8 JSON with prompt, previous and workflows. Free the JSON reply with mocon_workspace_free. */
char *mocon_intent_recommend(const MoconIntent *intent, const char *request);
void mocon_intent_close(MoconIntent *intent);

#ifdef __cplusplus
}
#endif

#endif
