package ai.agentex.mocon.mobile;

import android.content.Context;

import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.util.Arrays;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

import org.json.JSONArray;
import org.json.JSONObject;

final class LocalIntent {
    private static native long nativeOpen(String directory);
    private static native byte[] nativeRecommend(long handle, byte[] request);
    private static native void nativeClose(long handle);

    private final Context context;
    private final File directory;
    private final File program;
    private final File model;
    private final boolean available;
    private final ExecutorService serial = Executors.newSingleThreadExecutor();
    private long handle;

    LocalIntent(Context owner) {
        context = owner.getApplicationContext();
        directory = new File(context.getFilesDir(), "valen-intent");
        model = new File(directory, "model.gguf");
        program = new File(context.getApplicationInfo().nativeLibraryDir, "libmocon_valen_worker.so");
        available = program.isFile();
    }

    boolean available() { return available; }
    boolean installed() { return available() && model.isFile(); }

    void install(InputStream input) throws Exception {
        serial.submit(() -> {
            unload();
            if (!available() || (!directory.isDirectory() && !directory.mkdirs())) {
                throw new IOException("Local recommendation is unavailable.");
            }
            try (InputStream head = context.getAssets().open("valen/tool-route.json")) {
                Files.copy(head, new File(directory, "tool-route.json").toPath(), StandardCopyOption.REPLACE_EXISTING);
            }
            LocalWorker.importModel(input, model);
            return null;
        }).get();
    }

    void remove() throws Exception {
        serial.submit(() -> {
            unload();
            Files.deleteIfExists(model.toPath());
            return null;
        }).get();
    }

    JSONObject recommend(String prompt, String previous, JSONArray workflows) throws Exception {
        return serial.submit(() -> {
            if (!installed()) throw new IOException("Choose a VALEN GGUF model first.");
            if (handle == 0) {
                System.loadLibrary("mocon_worker_bridge");
                // Rebuild the manifest after app updates, which can move the native library directory.
                String manifest = "version=1\nbackend=\"libllama\"\nmodel=\"model.gguf\"\nprogram="
                    + JSONObject.quote(program.getAbsolutePath()).replace("\\/", "/") + "\nthreads="
                    + Math.max(1, Math.min(Runtime.getRuntime().availableProcessors(), 4)) + "\n";
                Files.write(new File(directory, "intent.toml").toPath(), manifest.getBytes(StandardCharsets.UTF_8));
                handle = nativeOpen(directory.getAbsolutePath());
                if (handle == 0) throw new IOException("Could not open the local recommendation plugin.");
            }
            byte[] request = new JSONObject().put("prompt", prompt).put("previous", previous).put("workflows", workflows)
                .toString().getBytes(StandardCharsets.UTF_8);
            byte[] result = nativeRecommend(handle, Arrays.copyOf(request, request.length + 1));
            if (result == null) throw new IOException("Could not get a local recommendation.");
            JSONObject reply = new JSONObject(new String(result, StandardCharsets.UTF_8));
            if (reply.has("error")) throw new IOException(reply.getString("error"));
            return reply.getJSONObject("data");
        }).get();
    }

    void stop() { if (available) serial.execute(this::unload); }
    void close() {
        stop();
        serial.shutdown();
    }

    private void unload() {
        if (handle != 0) nativeClose(handle);
        handle = 0;
    }
}
