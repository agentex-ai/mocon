package ai.agentex.mocon.mobile;

import android.content.Context;
import android.net.Uri;
import android.view.View;

import java.util.function.Consumer;

final class FilensPreview {
    static boolean available() { return false; }

    static View open(Context context, Uri file, String name, Runnable rendered, Consumer<String> failed) {
        throw new IllegalStateException("The FiLens SDK was not included in this build.");
    }
}
