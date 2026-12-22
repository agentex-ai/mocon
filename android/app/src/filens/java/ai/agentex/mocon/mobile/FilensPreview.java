package ai.agentex.mocon.mobile;

import android.content.Context;
import android.net.Uri;
import android.view.View;

import app.filens.preview.FilensPreviewView;

import java.util.function.Consumer;

final class FilensPreview {
    static boolean available() { return true; }

    static View open(Context context, Uri file, String name, Runnable rendered, Consumer<String> failed) {
        FilensPreviewView preview = new FilensPreviewView(context);
        preview.setListener(new FilensPreviewView.Listener() {
            @Override public void onRendered() { rendered.run(); }
            @Override public void onError(String code, String message) { failed.accept(message); }
        });
        preview.addOnAttachStateChangeListener(new View.OnAttachStateChangeListener() {
            @Override public void onViewAttachedToWindow(View view) {
                preview.open(file, name, new FilensPreviewView.Options(null, false));
            }
            @Override public void onViewDetachedFromWindow(View view) {
                preview.destroy();
                preview.removeOnAttachStateChangeListener(this);
            }
        });
        return preview;
    }
}
