package ai.agentex.mocon.mobile;

import android.Manifest;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.os.Build;
import java.io.IOException;
import java.util.UUID;
import org.json.JSONObject;

final class TaskPush {
    static final String OPEN_INBOX = "ai.agentex.mocon.mobile.OPEN_TASK_INBOX";
    private static final String CHANNEL = "mocon_task_notifications";
    private static final Object ENROLLMENT = new Object();
    private static long revision;

    private TaskPush() { }

    private static SharedPreferences preferences(Context context) {
        return context.getSharedPreferences(CHANNEL, Context.MODE_PRIVATE);
    }

    static String device(Context context) { return preferences(context).getString("device", ""); }

    static boolean permitted(Context context) {
        return (Build.VERSION.SDK_INT < 33 || context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
            == PackageManager.PERMISSION_GRANTED)
            && context.getSystemService(NotificationManager.class).areNotificationsEnabled();
    }

    static void configure(Context context, EdgeClient edge, boolean enable) throws Exception {
        synchronized (ENROLLMENT) {
            if (enable) {
                if (!permitted(context)) throw new IOException("Allow notifications in Android settings.");
                long started;
                synchronized (TaskPush.class) { started = revision; }
                String token = FcmService.token();
                register(edge, token);
                synchronized (TaskPush.class) {
                    if (revision == started) {
                        preferences(context).edit().putString("device", edge.deviceId).apply();
                        return;
                    }
                }
                register(edge, "");
            } else {
                forget(context);
                register(edge, "");
            }
        }
    }

    static void forget(Context context) {
        synchronized (TaskPush.class) {
            revision++;
            if (device(context).isEmpty()) return;
            preferences(context).edit().remove("device").apply();
        }
        context.getSystemService(NotificationManager.class).cancel(1);
        FcmService.deleteToken();
    }

    static void reconnect(Context context) {
        if (device(context).isEmpty() || !permitted(context)) return;
        try { refresh(context, FcmService.token()); }
        catch (Exception ignored) { }
    }

    static void refresh(Context context, String token) {
        synchronized (ENROLLMENT) {
            String device = device(context);
            if (device.isEmpty() || !permitted(context)) return;
            EdgeClient edge = null;
            try {
                edge = EdgeClient.restore(context);
                if (edge != null && device.equals(edge.deviceId)) register(edge, token);
            } catch (Exception ignored) {
                // The next foreground start retries registration.
            } finally {
                if (edge != null) edge.close();
            }
        }
    }

    private static void register(EdgeClient edge, String token) throws Exception {
        JSONObject reply = edge.post("notifications/fcm", new JSONObject().put("token", token), UUID.randomUUID().toString());
        if (reply.getBoolean("registered") != !token.isEmpty()) throw new IOException("The home node did not confirm notifications.");
    }

    static void show(Context context) {
        if (device(context).isEmpty() || !permitted(context)) return;
        NotificationManager manager = context.getSystemService(NotificationManager.class);
        manager.createNotificationChannel(new NotificationChannel(CHANNEL, "Mocon task notifications", NotificationManager.IMPORTANCE_DEFAULT));
        Intent open = new Intent(context, MainActivity.class).setAction(OPEN_INBOX)
            .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP | Intent.FLAG_ACTIVITY_SINGLE_TOP);
        PendingIntent action = PendingIntent.getActivity(context, 0, open, PendingIntent.FLAG_IMMUTABLE);
        Notification notice = new Notification.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_task).setContentTitle("Mocon").setContentText("You have a new task notification.")
            .setContentIntent(action).setAutoCancel(true).build();
        manager.notify(1, notice);
    }
}
