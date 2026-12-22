package ai.agentex.mocon.mobile;

import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;

public final class SystemModelPreparationCheck {
    public static void main(String[] args) throws Exception {
        long future = System.nanoTime() + TimeUnit.SECONDS.toNanos(2);
        var completed = CompletableFuture.completedFuture(null);
        if (!SystemModel.awaitDownload(completed, () -> true, future) || completed.isCancelled()) {
            throw new AssertionError("Finished system downloads should be accepted");
        }

        var leftForeground = new CompletableFuture<>();
        if (SystemModel.awaitDownload(leftForeground, () -> false, future) || !leftForeground.isCancelled()) {
            throw new AssertionError("Leaving the foreground should cancel the app's wait");
        }

        var unfinished = new CompletableFuture<>();
        long timeout = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(20);
        if (SystemModel.awaitDownload(unfinished, () -> true, timeout) || !unfinished.isCancelled()) {
            throw new AssertionError("An unfinished system download should have a bounded wait");
        }
    }
}
