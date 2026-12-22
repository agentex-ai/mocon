package ai.agentex.mocon.mobile;

import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.FutureTask;
import java.util.concurrent.TimeUnit;

public final class RouteRetryCheck {
    public static void main(String[] args) throws Exception {
        InetAddress loopback = InetAddress.getByName("127.0.0.1");
        try (ServerSocket lan = new ServerSocket(0, 1, loopback);
             ServerSocket relay = new ServerSocket(0, 1, loopback)) {
            lan.setSoTimeout(5000);
            relay.setSoTimeout(5000);
            FutureTask<Void> home = new FutureTask<>(() -> {
                reply(lan, null);
                reply(relay, "relay");
                reply(relay, null);
                reply(lan, "lan");
                return null;
            });
            new Thread(home).start();

            var constructor = EdgeClient.class.getDeclaredConstructors()[0];
            constructor.setAccessible(true);
            EdgeClient client = (EdgeClient) constructor.newInstance(
                address(relay), "device", "fixture", null, address(lan), null, false);
            try {
                if (!"relay".equals(client.get("runs/example").getString("route"))) {
                    throw new AssertionError("Interrupted LAN read did not recover through the relay");
                }
                if (!"lan".equals(client.get("runs/example").getString("route"))) {
                    throw new AssertionError("Interrupted relay read did not recover through the LAN");
                }
                home.get(5, TimeUnit.SECONDS);
            } finally {
                client.close();
            }
        }
        System.out.println("The same paired GET recovered in both directions.");
    }

    private static String address(ServerSocket server) {
        return "http://127.0.0.1:" + server.getLocalPort() + "/";
    }

    private static void reply(ServerSocket server, String route) throws Exception {
        try (Socket client = server.accept()) {
            client.setSoTimeout(5000);
            BufferedReader input = new BufferedReader(new InputStreamReader(client.getInputStream(), StandardCharsets.US_ASCII));
            if (!"GET /v1/runs/example HTTP/1.1".equals(input.readLine())) {
                throw new AssertionError("Expected the same run on each route");
            }
            boolean paired = false;
            for (String header; (header = input.readLine()) != null && !header.isEmpty();) {
                if (header.equalsIgnoreCase("Authorization: Bearer fixture")) paired = true;
            }
            if (!paired) throw new AssertionError("Expected to reuse the paired credential");
            String body = route == null ? "" : "{\"route\":\"" + route + "\"}";
            String headers = route == null
                ? "Transfer-Encoding: chunked\r\n\r\n8\r\n{"
                : "Content-Length: " + body.length() + "\r\n\r\n" + body;
            String response = "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\n" + headers;
            client.getOutputStream().write(response.getBytes(StandardCharsets.US_ASCII));
        }
    }
}
