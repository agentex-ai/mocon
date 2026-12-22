package ai.agentex.mocon.mobile;

import com.google.android.gms.tasks.Tasks;
import com.google.firebase.messaging.FirebaseMessaging;
import com.google.firebase.messaging.FirebaseMessagingService;
import com.google.firebase.messaging.RemoteMessage;
import java.util.concurrent.TimeUnit;

public final class FcmService extends FirebaseMessagingService {
    static final boolean AVAILABLE = true;

    static String token() throws Exception {
        return Tasks.await(FirebaseMessaging.getInstance().getToken(), 15, TimeUnit.SECONDS);
    }

    static void deleteToken() { FirebaseMessaging.getInstance().deleteToken(); }

    @Override public void onNewToken(String token) {
        TaskPush.refresh(this, token);
    }

    @Override public void onMessageReceived(RemoteMessage message) {
        if ("1".equals(message.getData().get("mocon_inbox"))) TaskPush.show(this);
    }
}
