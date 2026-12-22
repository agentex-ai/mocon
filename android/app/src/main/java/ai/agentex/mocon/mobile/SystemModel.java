package ai.agentex.mocon.mobile;

import com.google.mlkit.genai.common.DownloadCallback;
import com.google.mlkit.genai.common.FeatureStatus;
import com.google.mlkit.genai.prompt.Candidate;
import com.google.mlkit.genai.prompt.GenerateContentRequest;
import com.google.mlkit.genai.prompt.GenerateContentResponse;
import com.google.mlkit.genai.prompt.Generation;
import com.google.mlkit.genai.prompt.TextPart;
import com.google.mlkit.genai.prompt.java.GenerativeModelFutures;

import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.function.BooleanSupplier;

final class SystemModel {
    static final int PREPARATION_SECONDS = 300;
    private final GenerativeModelFutures client;
    private Future<GenerateContentResponse> active;
    private boolean stopped;

    private SystemModel(GenerativeModelFutures client) { this.client = client; }

    static SystemModel open(BooleanSupplier current, Runnable preparing, boolean allowDownload) {
        try {
            GenerativeModelFutures client = GenerativeModelFutures.from(Generation.INSTANCE.getClient());
            int state = status(client);
            if (allowDownload && current.getAsBoolean()
                && (state == FeatureStatus.DOWNLOADABLE || state == FeatureStatus.DOWNLOADING)) {
                preparing.run();
                state = prepare(client, state, current);
            }
            return current.getAsBoolean() && state == FeatureStatus.AVAILABLE ? new SystemModel(client) : null;
        } catch (InterruptedException interrupted) {
            Thread.currentThread().interrupt();
            return null;
        } catch (Exception | LinkageError unavailable) {
            return null;
        }
    }

    private static int status(GenerativeModelFutures client) throws Exception {
        Future<Integer> status = client.checkStatus();
        try {
            return status.get(5, TimeUnit.SECONDS);
        } finally {
            if (!status.isDone()) status.cancel(true);
        }
    }

    private static int prepare(GenerativeModelFutures client, int state, BooleanSupplier current) throws Exception {
        if (!current.getAsBoolean()) return FeatureStatus.UNAVAILABLE;
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(PREPARATION_SECONDS);
        if (state == FeatureStatus.DOWNLOADABLE) {
            Future<Void> download = client.download(new DownloadCallback() {});
            if (!awaitDownload(download, current, deadline)) return FeatureStatus.UNAVAILABLE;
        }
        while (current.getAsBoolean() && System.nanoTime() < deadline) {
            state = status(client);
            if (state != FeatureStatus.DOWNLOADING) return state;
            Thread.sleep(1000);
        }
        return FeatureStatus.UNAVAILABLE;
    }

    static boolean awaitDownload(Future<?> download, BooleanSupplier current, long deadline)
            throws InterruptedException, ExecutionException {
        try {
            while (current.getAsBoolean()) {
                long left = deadline - System.nanoTime();
                if (left <= 0) return false;
                // ponytail: poll the vendor future so a foreground worker can stop waiting promptly.
                try {
                    download.get(Math.min(left, TimeUnit.MILLISECONDS.toNanos(500)), TimeUnit.NANOSECONDS);
                    return current.getAsBoolean();
                } catch (TimeoutException waiting) { }
            }
            return false;
        } finally {
            if (!download.isDone()) download.cancel(true);
        }
    }

    byte[] generate(byte[] prompt) throws Exception {
        GenerateContentRequest.Builder request = new GenerateContentRequest.Builder(
            new TextPart(new String(prompt, StandardCharsets.UTF_8)));
        request.setTemperature(0f);
        request.setMaxOutputTokens(512);
        Future<GenerateContentResponse> generation;
        synchronized (this) {
            if (stopped || active != null) return null;
            generation = client.generateContent(request.build());
            active = generation;
        }
        try {
            List<Candidate> candidates = generation.get(45, TimeUnit.SECONDS).getCandidates();
            String answer = candidates.isEmpty() ? null : candidates.get(0).getText();
            return answer == null ? null : answer.getBytes(StandardCharsets.UTF_8);
        } finally {
            synchronized (this) {
                if (!generation.isDone()) generation.cancel(true);
                active = null;
            }
        }
    }

    synchronized void stop() {
        stopped = true;
        if (active != null) active.cancel(true);
    }
}
