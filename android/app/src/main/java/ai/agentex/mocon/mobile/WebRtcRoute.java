package ai.agentex.mocon.mobile;

import java.io.IOException;
import java.net.Authenticator;
import java.net.InetSocketAddress;
import java.net.PasswordAuthentication;
import java.net.Proxy;
import java.util.concurrent.ConcurrentHashMap;
import org.json.JSONException;
import org.json.JSONObject;

final class WebRtcRoute implements AutoCloseable {
    private static native long nativeOpen(String pairing);
    private static native String nativeProxy(long workspace);
    private static native String nativeProject(long workspace, String run, int number);
    private static native void nativeFailed(long workspace, int port);
    private static native void nativeClose(long workspace);

    static final class Path {
        final int port;
        final String realm;
        final String password;
        final Proxy proxy;

        Path(int port, String realm, String password) {
            this.port = port;
            this.realm = realm;
            this.password = password;
            this.proxy = new Proxy(Proxy.Type.HTTP, new InetSocketAddress("127.0.0.1", port));
        }
    }

    private static final class AndroidProxy {
        static final ConcurrentHashMap<Integer, Path> paths = new ConcurrentHashMap<>();
        static final boolean available = install();

        private static boolean install() {
            try {
                System.loadLibrary("mocon_worker_bridge");
                // Android's HTTPS stack handles CONNECT challenges through the process authenticator.
                Authenticator.setDefault(new Authenticator() {
                    @Override protected PasswordAuthentication getPasswordAuthentication() {
                        if (getRequestorType() != RequestorType.PROXY
                            || getRequestingSite() == null
                            || !"127.0.0.1".equals(getRequestingSite().getHostAddress())
                            || !"basic".equalsIgnoreCase(getRequestingScheme())) return null;
                        Path path = paths.get(getRequestingPort());
                        return path != null && path.realm.equals(getRequestingPrompt())
                            ? new PasswordAuthentication("mocon", path.password.toCharArray()) : null;
                    }
                });
                return true;
            } catch (LinkageError | SecurityException unavailable) {
                return false;
            }
        }
    }

    private long workspace;
    private long projectWorkspace;
    private String projectAddress;
    private String home;
    private String fingerprint;
    private Path active;
    private boolean closed;

    synchronized Path select(String address, String pin, String device, String token) {
        if (closed || !AndroidProxy.available) return null;
        try {
            if (!address.equals(home) || !pin.equals(fingerprint)) {
                reset();
                home = address;
                fingerprint = pin;
                workspace = nativeOpen(new JSONObject().put("home", home).put("pin", pin)
                    .put("device_id", device).put("token", token).toString());
            }
            String response = workspace == 0 ? null : nativeProxy(workspace);
            if (response == null) {
                unregister();
                return null;
            }
            JSONObject route = new JSONObject(response).getJSONObject("data");
            int port = route.getInt("port");
            String realm = route.getString("realm");
            if (active != null && active.port == port && active.realm.equals(realm)) return active;
            String password = route.getString("password");
            if (port < 1 || port > 65535 || !realm.matches("[A-Za-z0-9_-]{43}")
                || !password.matches("[A-Za-z0-9_-]{43}")) return null;
            unregister();
            active = new Path(port, realm, password);
            AndroidProxy.paths.put(port, active);
            return active;
        } catch (JSONException | LinkageError unavailable) {
            reset();
            return null;
        }
    }

    synchronized void failed(Path path) {
        if (path == null || active != path) return;
        unregister();
        nativeFailed(workspace, path.port);
    }

    String openProject(String pairing, String run, int number) throws Exception {
        if (!AndroidProxy.available) throw new IOException("Shared web projects require the native worker.");
        long candidate = nativeOpen(pairing);
        if (candidate == 0) throw new IOException("Could not open the paired workspace.");
        try {
            String reply = nativeProject(candidate, run, number);
            if (reply == null) throw new IOException("Update Mocon to open shared web projects.");
            JSONObject result = new JSONObject(reply);
            if (result.optInt("status") == 401) throw new EdgeClient.Failure(401, "Device access was revoked.");
            if (result.has("error")) throw new IOException(result.getString("error"));
            String address = result.getString("data");
            synchronized (this) {
                if (closed) throw new IOException("Workspace disconnected.");
                if (projectWorkspace != 0) nativeClose(projectWorkspace);
                projectWorkspace = candidate;
                projectAddress = address;
                candidate = 0;
            }
            return address;
        } finally {
            if (candidate != 0) nativeClose(candidate);
        }
    }

    synchronized void closeProject(String address) {
        if (projectWorkspace != 0 && projectAddress.equals(address)) {
            nativeClose(projectWorkspace);
            projectWorkspace = 0;
            projectAddress = null;
        }
    }

    private void unregister() {
        if (active != null) {
            AndroidProxy.paths.remove(active.port, active);
            active = null;
        }
    }

    private void reset() {
        unregister();
        if (workspace != 0) {
            nativeClose(workspace);
            workspace = 0;
        }
    }

    @Override public synchronized void close() {
        closed = true;
        closeProject(projectAddress);
        reset();
    }
}
