package ai.agentex.mocon.mobile;

import android.app.Service;
import android.content.Intent;
import android.os.IBinder;

public final class FcmService extends Service {
    static final boolean AVAILABLE = false;

    static String token() { throw new IllegalStateException("Firebase task notifications are unavailable."); }
    static void deleteToken() { }

    @Override public IBinder onBind(Intent intent) { return null; }
}
