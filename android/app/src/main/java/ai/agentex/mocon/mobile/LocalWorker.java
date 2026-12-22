package ai.agentex.mocon.mobile;

import android.content.Context;
import android.system.Os;
import android.util.Base64;

import java.io.File;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.InetAddress;
import java.net.Proxy;
import java.net.ServerSocket;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.security.SecureRandom;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.BooleanSupplier;

import org.json.JSONObject;

final class LocalWorker {
    private static native long nativeStart(String files, String routes, String token, String alias, SystemModel model);
    private static native void nativeStop(long worker);
    private static native int nativeStatus(long worker);
    private static native void nativeDestroy(long worker);
    private static native long nativeOpenHome(String directory, String token);
    private static native int nativeHomePort(long home);
    private static native boolean nativeHomeModel(long home, int port, String bearer, SystemModel model);
    private static native void nativeCloseHome(long home);

    private static final String KEY_ENV = "MOCON_ANDROID_LOOPBACK_KEY";
    private static final String STOPPED = "Local worker stopped";
    private static final String LOADING = "Loading the local model";
    private static final String PREPARING_SYSTEM = "Android is preparing its system model";
    private static final long MODEL_LIMIT = 6L * 1024 * 1024 * 1024;
    private static final byte[] MAGIC = {'G', 'G', 'U', 'F'};
    private static String processKey;
    private final Context context;
    private final ExecutorService serial = Executors.newSingleThreadExecutor();
    private int generation;
    private long worker;
    private long home;
    private EdgeClient personal;
    private boolean personalModel;
    private boolean closed;
    private SystemModel systemModel;
    private Process modelProcess;
    private volatile String status = STOPPED;

    LocalWorker(Context owner) { context = owner.getApplicationContext(); }

    private File model() { return new File(context.getFilesDir(), "model.gguf"); }
    boolean hasModel() { return model().isFile(); }
    String status() { return status; }
    boolean starting() {
        String state = status;
        return LOADING.equals(state) || PREPARING_SYSTEM.equals(state);
    }

    synchronized EdgeClient personalWorkspace() throws IOException {
        if (closed) throw new IOException("The app is closed.");
        if (personal != null) return personal;
        try { System.loadLibrary("mocon_worker_bridge"); }
        catch (LinkageError error) { throw new IOException("The on-device workspace is unavailable in this build.", error); }
        byte[] bytes = new byte[32];
        new SecureRandom().nextBytes(bytes);
        String token = Base64.encodeToString(bytes, Base64.NO_WRAP | Base64.URL_SAFE | Base64.NO_PADDING);
        long opened = nativeOpenHome(new File(context.getFilesDir(), "personal-workspace").getAbsolutePath(), token);
        if (opened == 0) throw new IOException("Could not open the on-device workspace.");
        int port = nativeHomePort(opened);
        if (port == 0) {
            nativeCloseHome(opened);
            throw new IOException("Could not open the on-device workspace.");
        }
        home = opened;
        personal = EdgeClient.personal(port, token);
        return personal;
    }

    void awaitPersonalModel(EdgeClient edge, BooleanSupplier active) throws Exception {
        final int attempt;
        synchronized (this) {
            if (closed || !active.getAsBoolean()) throw new IOException("Reopen the task to continue.");
            if (personalModel && !STOPPED.equals(status) && !starting()) return;
            if (!starting()) start(edge, "local", true);
            attempt = generation;
        }
        while (current(attempt) && active.getAsBoolean() && starting()) Thread.sleep(150);
        synchronized (this) {
            if (!current(attempt) || !active.getAsBoolean()) throw new IOException("Reopen the task to continue.");
            if (!personalModel) throw new IOException(status);
        }
    }

    // Called by the storage picker on a background thread. Keep the installed model
    // usable until a complete replacement is written.
    void importModel(InputStream input) throws IOException {
        importModel(input, model());
    }

    static void importModel(InputStream input, File destination) throws IOException {
        File partial = File.createTempFile("model-", ".import", destination.getParentFile());
        try {
            byte[] magic = new byte[4];
            new DataInputStream(input).readFully(magic);
            if (!Arrays.equals(magic, MAGIC)) throw new IOException("Select a GGUF model file.");
            try (OutputStream output = Files.newOutputStream(partial.toPath())) {
                output.write(magic);
                byte[] buffer = new byte[1024 * 1024];
                long total = magic.length;
                int count;
                while ((count = input.read(buffer)) != -1) {
                    total += count;
                    if (total > MODEL_LIMIT) throw new IOException("The model exceeds the 6 GiB import limit.");
                    output.write(buffer, 0, count);
                }
            }
            Files.move(partial.toPath(), destination.toPath(), StandardCopyOption.REPLACE_EXISTING,
                       StandardCopyOption.ATOMIC_MOVE);
        } finally {
            Files.deleteIfExists(partial.toPath());
        }
    }

    synchronized void start(EdgeClient edge, String modelAlias, boolean allowDownload) {
        int start = ++generation;
        if (worker != 0) nativeStop(worker);
        if (systemModel != null) systemModel.stop();
        status = LOADING;
        serial.execute(() -> launch(start, edge, modelAlias, allowDownload));
    }

    synchronized void stop() {
        generation++;
        if (worker != 0) nativeStop(worker);
        if (systemModel != null) systemModel.stop();
        status = STOPPED;
        serial.execute(this::cleanup);
    }

    synchronized void close() {
        closed = true;
        stop();
        serial.execute(() -> {
            if (personal != null) personal.close();
            if (home != 0) nativeCloseHome(home);
        });
        serial.shutdown();
    }

    private synchronized boolean current(int start) { return start == generation; }

    private void launch(int start, EdgeClient edge, String modelAlias, boolean allowDownload) {
        cleanup();
        if (!current(start)) return;
        try {
            boolean onPhone = edge.isPersonal();
            if (modelAlias.isEmpty() || modelAlias.length() > 128 ||
                modelAlias.chars().anyMatch(Character::isISOControl)) {
                throw new IOException("Invalid model route.");
            }
            System.loadLibrary("mocon_worker_bridge");
            File files = context.getFilesDir();
            SystemModel system = SystemModel.open(() -> current(start), () -> {
                synchronized (this) {
                    if (current(start)) status = PREPARING_SYSTEM;
                }
            }, allowDownload && !hasModel());
            if (system != null) {
                synchronized (this) {
                    if (!current(start)) { system.stop(); return; }
                    if (onPhone) personalModel = nativeHomeModel(home, 0, null, system);
                    else worker = nativeStart(files.getAbsolutePath(), edge.workerRoutes(), edge.workerToken(), modelAlias, system);
                    if (personalModel || worker != 0) {
                        systemModel = system;
                        status = "Using the Android system model";
                        return;
                    }
                    system.stop();
                }
            }
            if (!current(start)) return;
            if (!hasModel()) throw new IOException(onPhone
                ? "The system model is unavailable. Enable it in Android settings or import a backup GGUF in Mocon Settings."
                : "System model unavailable. Choose another device or import a GGUF model.");
            String key = localKey();
            int port;
            try (ServerSocket socket = new ServerSocket(0, 1, InetAddress.getByName("127.0.0.1"))) {
                port = socket.getLocalPort();
            }
            String config = "[providers.local]\nbase_url=\"http://127.0.0.1:" + port
                + "/v1\"\napi_key_env=\"" + KEY_ENV + "\"\n[routes]\n"
                + JSONObject.quote(modelAlias).replace("\\/", "/")
                + "=[{provider=\"local\", model=\"mocon-on-device\", tools=true}]\n";
            if (!onPhone) Files.write(new File(files, "models.toml").toPath(), config.getBytes(StandardCharsets.UTF_8));
            File server = new File(context.getApplicationInfo().nativeLibraryDir, "libmocon_llama_server.so");
            // ponytail: one low-variance sampling policy and a fixed per-round limit for on-device work.
            List<String> command = new ArrayList<>(Arrays.asList(
                server.getAbsolutePath(), "-m", model().getAbsolutePath(),
                "--host", "127.0.0.1", "--port", Integer.toString(port), "--api-key", key,
                "--alias", "mocon-on-device", "--jinja", "--reasoning", "off",
                "--temp", "0", "--n-predict", "512",
                "-c", "8192", "-b", "512", "-ub", "256", "-np", "1", "-ngl", "0"));
            appendCpuScheduleArgs(command, readMaxCpuFreqsKhz());
            modelProcess = new ProcessBuilder(command)
                .redirectErrorStream(true).redirectOutput(new File(files, "model.log")).start();
            long deadline = System.nanoTime() + 90_000_000_000L;
            while (current(start) && modelProcess.isAlive() && System.nanoTime() < deadline) {
                if (healthy(port, key)) {
                    synchronized (this) {
                        if (!current(start)) break;
                        if (onPhone) personalModel = nativeHomeModel(home, port, key, null);
                        else worker = nativeStart(files.getAbsolutePath(), edge.workerRoutes(), edge.workerToken(), null, null);
                        if (!personalModel && worker == 0) throw new IOException("Could not start the local agent.");
                        status = "Local model ready";
                    }
                    return;
                }
                Thread.sleep(200);
            }
            if (current(start)) throw new IOException("Could not load the local model. Check model.log.");
        } catch (Exception | LinkageError error) {
            synchronized (this) {
                if (current(start)) status = error.getMessage();
            }
        }
        cleanup();
    }

    synchronized boolean running() { return worker != 0 && nativeStatus(worker) == 0; }

    private void cleanup() {
        long previous;
        boolean detach;
        synchronized (this) {
            previous = worker;
            worker = 0;
            detach = personalModel;
            personalModel = false;
            if (systemModel != null) {
                systemModel.stop();
                systemModel = null;
            }
        }
        if (detach) nativeHomeModel(home, 0, null, null);
        if (previous != 0) {
            nativeStop(previous);
            nativeDestroy(previous);
        }
        if (modelProcess != null) {
            modelProcess.destroy();
            modelProcess = null;
        }
    }

    private static boolean healthy(int port, String key) {
        HttpURLConnection connection = null;
        try {
            connection = (HttpURLConnection) new URL("http://127.0.0.1:" + port + "/health")
                .openConnection(Proxy.NO_PROXY);
            connection.setInstanceFollowRedirects(false);
            connection.setRequestProperty("Authorization", "Bearer " + key);
            connection.setConnectTimeout(500);
            connection.setReadTimeout(500);
            return connection.getResponseCode() == 200;
        } catch (IOException retry) {
            return false;
        } finally {
            if (connection != null) connection.disconnect();
        }
    }

    private static long[] readMaxCpuFreqsKhz() {
        int count = Math.max(1, Math.min(Runtime.getRuntime().availableProcessors(), 64));
        long[] freqs = new long[count];
        for (int i = 0; i < count; i++) {
            File f = new File("/sys/devices/system/cpu/cpu" + i + "/cpufreq/cpuinfo_max_freq");
            if (!f.isFile()) return new long[0];
            try {
                String raw = new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8).trim();
                freqs[i] = Long.parseLong(raw);
            } catch (IOException | NumberFormatException ignored) {
                return new long[0];
            }
        }
        return freqs;
    }

    /**
     * Schedules asymmetric big.LITTLE cores: prefill (-tb / --cpu-mask-batch) uses all non-little
     * cores (prime + big/mid), while memory-bandwidth-bound decode (-t / --cpu-mask) pins to prime
     * cores to avoid little-core stragglers and reduce thermal throttling.
     */
    static void appendCpuScheduleArgs(List<String> command, long[] freqsKhz) {
        int fallback = Math.max(1, Math.min(Runtime.getRuntime().availableProcessors(), 4));
        if (freqsKhz == null || freqsKhz.length == 0) {
            command.add("-t");
            command.add(Integer.toString(fallback));
            return;
        }
        long minFreq = Long.MAX_VALUE;
        long maxFreq = 0;
        for (long f : freqsKhz) {
            if (f <= 0) {
                command.add("-t");
                command.add(Integer.toString(fallback));
                return;
            }
            if (f < minFreq) minFreq = f;
            if (f > maxFreq) maxFreq = f;
        }
        // Homogeneous CPU: no asymmetric affinity needed.
        if (maxFreq * 100 <= minFreq * 105) {
            int threads = Math.max(1, Math.min(freqsKhz.length, 4));
            command.add("-t");
            command.add(Integer.toString(threads));
            return;
        }
        long nonLittleMask = 0;
        int nonLittleCount = 0;
        long primeMask = 0;
        int primeCount = 0;
        for (int i = 0; i < freqsKhz.length; i++) {
            if (freqsKhz[i] * 100 > minFreq * 105) {
                nonLittleMask |= (1L << i);
                nonLittleCount++;
            }
            if (freqsKhz[i] * 100 >= maxFreq * 90) {
                primeMask |= (1L << i);
                primeCount++;
            }
        }
        if (nonLittleCount == 0) {
            command.add("-t");
            command.add(Integer.toString(fallback));
            return;
        }
        // Decode needs >= 2 cores when available; fall back to all non-little cores if only 1 prime core exists.
        long decodeMask = (primeCount >= 2 || nonLittleCount == 1) ? primeMask : nonLittleMask;
        int decodeThreads = Long.bitCount(decodeMask);
        if (decodeThreads > 4) {
            decodeThreads = 4;
        }
        int batchThreads = Math.min(nonLittleCount, 6);
        command.add("-t");
        command.add(Integer.toString(decodeThreads));
        command.add("-tb");
        command.add(Integer.toString(batchThreads));
        command.add("--cpu-mask");
        command.add("0x" + Long.toHexString(decodeMask));
        command.add("--cpu-mask-batch");
        command.add("0x" + Long.toHexString(nonLittleMask));
    }

    private static synchronized String localKey() throws Exception {
        if (processKey == null) {
            byte[] bytes = new byte[32];
            new SecureRandom().nextBytes(bytes);
            StringBuilder hex = new StringBuilder(64);
            for (byte value : bytes) hex.append(Character.forDigit((value & 255) >>> 4, 16))
                .append(Character.forDigit(value & 15, 16));
            processKey = hex.toString();
            Os.setenv(KEY_ENV, processKey, true);
        }
        return processKey;
    }
}
