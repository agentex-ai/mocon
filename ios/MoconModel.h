#ifndef MOCON_MODEL_H
#define MOCON_MODEL_H

#include <stdint.h>

#if defined(_WIN32)
#define MOCON_MODEL_API __declspec(dllexport)
#else
#define MOCON_MODEL_API
#endif

#ifdef __cplusplus
extern "C" {
#endif

typedef struct MoconModel MoconModel;
typedef int32_t (*MoconModelCanceled)(void *context);
/* Returns a malloc-allocated OpenAI Chat reply, or NULL on failure. */
typedef char *(*MoconModelReply)(const char *request, MoconModelCanceled canceled, void *context);

/* Starts one text GGUF in this process. Strings are copied before returning. */
MOCON_MODEL_API MoconModel *mocon_model_start(const char *path, const char *bearer);
MOCON_MODEL_API MoconModel *mocon_model_start_system(MoconModelReply reply, const char *bearer);
/* Returns its loopback port, 0 while loading, -1 on failure, or -2 when stopped. */
MOCON_MODEL_API int32_t mocon_model_port(const MoconModel *model);
MOCON_MODEL_API void mocon_model_stop(MoconModel *model);
/* Call once on a background thread after all other calls using the handle return. */
MOCON_MODEL_API void mocon_model_destroy(MoconModel *model);

#ifdef __cplusplus
}
#endif

#endif
