#include <jni.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include "mocon_foreground.h"

/* A supplied worker library may predate the optional session transport. */
extern __attribute__((weak)) MoconWorkspace *mocon_workspace_open(const char *);
extern __attribute__((weak)) void mocon_workspace_close(MoconWorkspace *);
extern __attribute__((weak)) char *mocon_workspace_relay_proxy(const MoconWorkspace *);
extern __attribute__((weak)) void mocon_workspace_relay_proxy_failed(const MoconWorkspace *, uint16_t);
extern __attribute__((weak)) char *mocon_workspace_open_project(const MoconWorkspace *, const char *, uint32_t);
extern __attribute__((weak)) void mocon_workspace_free(char *);
extern __attribute__((weak)) MoconWorker *mocon_worker_start_system(
    const char *, const char *, const char *, const char *, void *, MoconSystemGenerate, MoconSystemRelease);
extern __attribute__((weak)) MoconLocalHome *mocon_local_home_open(const char *, const char *);
extern __attribute__((weak)) uint16_t mocon_local_home_port(const MoconLocalHome *);
extern __attribute__((weak)) bool mocon_local_home_set_model(MoconLocalHome *, uint16_t, const char *);
extern __attribute__((weak)) bool mocon_local_home_set_system(
    MoconLocalHome *, void *, MoconSystemGenerate, MoconSystemRelease);
extern __attribute__((weak)) void mocon_local_home_close(MoconLocalHome *);

struct SystemModel {
    JavaVM *vm;
    jobject model;
    jmethodID generate;
};

static JNIEnv *system_env(struct SystemModel *model, int *attached) {
    JNIEnv *env = NULL;
    *attached = 0;
    jint status = (*model->vm)->GetEnv(model->vm, (void **) &env, JNI_VERSION_1_6);
    if (status == JNI_EDETACHED && (*model->vm)->AttachCurrentThread(model->vm, &env, NULL) == JNI_OK) {
        *attached = 1;
        return env;
    }
    return status == JNI_OK ? env : NULL;
}

static void release_system(void *context) {
    struct SystemModel *model = context;
    int attached;
    JNIEnv *env = system_env(model, &attached);
    if (env && model->model) (*env)->DeleteGlobalRef(env, model->model);
    if (attached) (*model->vm)->DetachCurrentThread(model->vm);
    free(model);
}

static size_t generate_system(void *context, const uint8_t *prompt, size_t length,
                              uint8_t *reply, size_t capacity) {
    struct SystemModel *model = context;
    if (length > INT32_MAX) return 0;
    int attached;
    JNIEnv *env = system_env(model, &attached);
    if (!env) return 0;
    size_t written = 0;
    jbyteArray input = (*env)->NewByteArray(env, (jsize) length);
    jbyteArray output = NULL;
    if (input) {
        (*env)->SetByteArrayRegion(env, input, 0, (jsize) length, (const jbyte *) prompt);
        if (!(*env)->ExceptionCheck(env)) {
            output = (jbyteArray) (*env)->CallObjectMethod(env, model->model, model->generate, input);
        }
    }
    if (output && !(*env)->ExceptionCheck(env)) {
        jsize size = (*env)->GetArrayLength(env, output);
        if (size > 0 && (size_t) size <= capacity) {
            (*env)->GetByteArrayRegion(env, output, 0, size, (jbyte *) reply);
            if (!(*env)->ExceptionCheck(env)) written = (size_t) size;
        }
    }
    if ((*env)->ExceptionCheck(env)) (*env)->ExceptionClear(env);
    if (input) (*env)->DeleteLocalRef(env, input);
    if (output) (*env)->DeleteLocalRef(env, output);
    if (attached) (*model->vm)->DetachCurrentThread(model->vm);
    return written;
}

static struct SystemModel *retain_system(JNIEnv *env, jobject object) {
    jclass type = (*env)->GetObjectClass(env, object);
    if (!type) return NULL;
    jmethodID method = (*env)->GetMethodID(env, type, "generate", "([B)[B");
    (*env)->DeleteLocalRef(env, type);
    if (!method) return NULL;
    struct SystemModel *model = calloc(1, sizeof(*model));
    if (!model) return NULL;
    if ((*env)->GetJavaVM(env, &model->vm) != JNI_OK) {
        free(model);
        return NULL;
    }
    model->model = (*env)->NewGlobalRef(env, object);
    model->generate = method;
    if (!model->model) {
        free(model);
        return NULL;
    }
    return model;
}

static MoconWorker *start_system(JNIEnv *env, jobject object, const char *root, const char *routes,
                                 const char *token, const char *alias) {
    if (!mocon_worker_start_system) return NULL;
    struct SystemModel *model = retain_system(env, object);
    return model ? mocon_worker_start_system(root, routes, token, alias, model, generate_system, release_system) : NULL;
}

JNIEXPORT jlong JNICALL
Java_ai_agentex_mocon_mobile_LocalWorker_nativeOpenHome(JNIEnv *env, jclass type, jstring directory, jstring token) {
    (void) type;
    if (!mocon_local_home_open || !mocon_local_home_port || !mocon_local_home_close || !mocon_local_home_set_model) return 0;
    const char *root = (*env)->GetStringUTFChars(env, directory, NULL);
    if (!root) return 0;
    const char *key = (*env)->GetStringUTFChars(env, token, NULL);
    MoconLocalHome *home = key ? mocon_local_home_open(root, key) : NULL;
    if (key) (*env)->ReleaseStringUTFChars(env, token, key);
    (*env)->ReleaseStringUTFChars(env, directory, root);
    return (jlong) (intptr_t) home;
}

JNIEXPORT jint JNICALL
Java_ai_agentex_mocon_mobile_LocalWorker_nativeHomePort(JNIEnv *env, jclass type, jlong handle) {
    (void) env;
    (void) type;
    return mocon_local_home_port((const MoconLocalHome *) (intptr_t) handle);
}

JNIEXPORT jboolean JNICALL
Java_ai_agentex_mocon_mobile_LocalWorker_nativeHomeModel(JNIEnv *env, jclass type, jlong handle,
                                                         jint port, jstring bearer, jobject object) {
    (void) type;
    MoconLocalHome *home = (MoconLocalHome *) (intptr_t) handle;
    if (object) {
        if (!mocon_local_home_set_system) return JNI_FALSE;
        struct SystemModel *model = retain_system(env, object);
        return model && mocon_local_home_set_system(home, model, generate_system, release_system);
    }
    if (port == 0) return mocon_local_home_set_model(home, 0, NULL);
    if (port < 1 || port > UINT16_MAX || !bearer) return JNI_FALSE;
    const char *key = (*env)->GetStringUTFChars(env, bearer, NULL);
    if (!key) return JNI_FALSE;
    jboolean success = mocon_local_home_set_model(home, (uint16_t) port, key);
    (*env)->ReleaseStringUTFChars(env, bearer, key);
    return success;
}

JNIEXPORT void JNICALL
Java_ai_agentex_mocon_mobile_LocalWorker_nativeCloseHome(JNIEnv *env, jclass type, jlong handle) {
    (void) env;
    (void) type;
    mocon_local_home_close((MoconLocalHome *) (intptr_t) handle);
}

JNIEXPORT jlong JNICALL
Java_ai_agentex_mocon_mobile_WebRtcRoute_nativeOpen(JNIEnv *env, jclass type, jstring pairing) {
    (void) type;
    if (!mocon_workspace_open || !mocon_workspace_close || !mocon_workspace_free
        || !mocon_workspace_relay_proxy || !mocon_workspace_relay_proxy_failed) return 0;
    const char *value = (*env)->GetStringUTFChars(env, pairing, NULL);
    if (!value) return 0;
    MoconWorkspace *workspace = mocon_workspace_open(value);
    (*env)->ReleaseStringUTFChars(env, pairing, value);
    return (jlong) (intptr_t) workspace;
}

JNIEXPORT jstring JNICALL
Java_ai_agentex_mocon_mobile_WebRtcRoute_nativeProxy(JNIEnv *env, jclass type, jlong handle) {
    (void) type;
    char *reply = mocon_workspace_relay_proxy((const MoconWorkspace *) (intptr_t) handle);
    if (!reply) return NULL;
    jstring result = (*env)->NewStringUTF(env, reply);
    mocon_workspace_free(reply);
    return result;
}

JNIEXPORT jstring JNICALL
Java_ai_agentex_mocon_mobile_WebRtcRoute_nativeProject(JNIEnv *env, jclass type, jlong handle,
                                                       jstring run, jint number) {
    (void) type;
    if (!mocon_workspace_open_project || number < 1) return NULL;
    const char *id = (*env)->GetStringUTFChars(env, run, NULL);
    if (!id) return NULL;
    char *reply = mocon_workspace_open_project((const MoconWorkspace *) (intptr_t) handle,
                                               id, (uint32_t) number);
    (*env)->ReleaseStringUTFChars(env, run, id);
    if (!reply) return NULL;
    jstring result = (*env)->NewStringUTF(env, reply);
    mocon_workspace_free(reply);
    return result;
}

JNIEXPORT void JNICALL
Java_ai_agentex_mocon_mobile_WebRtcRoute_nativeFailed(JNIEnv *env, jclass type, jlong handle, jint port) {
    (void) env;
    (void) type;
    mocon_workspace_relay_proxy_failed((const MoconWorkspace *) (intptr_t) handle, (uint16_t) port);
}

JNIEXPORT void JNICALL
Java_ai_agentex_mocon_mobile_WebRtcRoute_nativeClose(JNIEnv *env, jclass type, jlong handle) {
    (void) env;
    (void) type;
    mocon_workspace_close((MoconWorkspace *) (intptr_t) handle);
}

JNIEXPORT jlong JNICALL
Java_ai_agentex_mocon_mobile_LocalWorker_nativeStart(JNIEnv *env, jclass type,
                                                     jstring root, jstring routes, jstring token,
                                                     jstring alias, jobject model) {
    (void) type;
    const char *root_text = (*env)->GetStringUTFChars(env, root, NULL);
    if (!root_text) return 0;
    const char *route_text = (*env)->GetStringUTFChars(env, routes, NULL);
    if (!route_text) {
        (*env)->ReleaseStringUTFChars(env, root, root_text);
        return 0;
    }
    const char *token_text = (*env)->GetStringUTFChars(env, token, NULL);
    MoconWorker *worker = NULL;
    if (token_text && !model) {
        worker = mocon_worker_start_routes(root_text, route_text, token_text);
    } else if (token_text && alias) {
        const char *alias_text = (*env)->GetStringUTFChars(env, alias, NULL);
        if (alias_text) {
            worker = start_system(env, model, root_text, route_text, token_text, alias_text);
            (*env)->ReleaseStringUTFChars(env, alias, alias_text);
        }
    }
    if (token_text) (*env)->ReleaseStringUTFChars(env, token, token_text);
    (*env)->ReleaseStringUTFChars(env, routes, route_text);
    (*env)->ReleaseStringUTFChars(env, root, root_text);
    return (jlong) (intptr_t) worker;
}

JNIEXPORT void JNICALL
Java_ai_agentex_mocon_mobile_LocalWorker_nativeStop(JNIEnv *env, jclass type, jlong worker) {
    (void) env;
    (void) type;
    mocon_worker_stop((MoconWorker *) (intptr_t) worker);
}

JNIEXPORT jint JNICALL
Java_ai_agentex_mocon_mobile_LocalWorker_nativeStatus(JNIEnv *env, jclass type, jlong worker) {
    (void) env;
    (void) type;
    return mocon_worker_status((MoconWorker *) (intptr_t) worker);
}

JNIEXPORT void JNICALL
Java_ai_agentex_mocon_mobile_LocalWorker_nativeDestroy(JNIEnv *env, jclass type, jlong worker) {
    (void) env;
    (void) type;
    mocon_worker_destroy((MoconWorker *) (intptr_t) worker);
}

#ifdef MOCON_LOCAL_INTENT
JNIEXPORT jlong JNICALL
Java_ai_agentex_mocon_mobile_LocalIntent_nativeOpen(JNIEnv *env, jclass type, jstring root) {
    (void) type;
    const char *path = (*env)->GetStringUTFChars(env, root, NULL);
    if (!path) return 0;
    MoconIntent *intent = mocon_intent_open(path);
    (*env)->ReleaseStringUTFChars(env, root, path);
    return (jlong) (intptr_t) intent;
}

JNIEXPORT jbyteArray JNICALL
Java_ai_agentex_mocon_mobile_LocalIntent_nativeRecommend(JNIEnv *env, jclass type,
                                                        jlong handle, jbyteArray request) {
    (void) type;
    jsize length = (*env)->GetArrayLength(env, request);
    if (length < 1 || length > 128 * 1024 + 1) return NULL;
    jbyte *input = (*env)->GetByteArrayElements(env, request, NULL);
    if (!input) return NULL;
    char *reply = input[length - 1] == 0
        ? mocon_intent_recommend((MoconIntent *) (intptr_t) handle, (const char *) input)
        : NULL;
    (*env)->ReleaseByteArrayElements(env, request, input, JNI_ABORT);
    if (!reply) return NULL;
    jsize size = (jsize) strlen(reply);
    jbyteArray result = (*env)->NewByteArray(env, size);
    if (result) (*env)->SetByteArrayRegion(env, result, 0, size, (const jbyte *) reply);
    mocon_workspace_free(reply);
    return result;
}

JNIEXPORT void JNICALL
Java_ai_agentex_mocon_mobile_LocalIntent_nativeClose(JNIEnv *env, jclass type, jlong handle) {
    (void) env;
    (void) type;
    mocon_intent_close((MoconIntent *) (intptr_t) handle);
}
#endif
