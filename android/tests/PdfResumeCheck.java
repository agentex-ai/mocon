package ai.agentex.mocon.mobile;

import java.io.BufferedReader;
import java.io.File;
import java.io.IOException;
import java.io.InputStreamReader;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.security.MessageDigest;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.Locale;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.FutureTask;
import java.util.concurrent.TimeUnit;

public final class PdfResumeCheck {
    private static final byte[] ORIGINAL = "%PDF-preview contents".getBytes(StandardCharsets.UTF_8);
    private static final byte[] REPLACEMENT = "%PDF-revised".getBytes(StandardCharsets.UTF_8);
    private static final int CUT = 5;

    private enum Reply { REMAINDER, NO_LENGTH, REPLACED, REVOKED, WRONG_RANGE, CORRUPTED, MISSING_TAG }

    public static void main(String[] args) throws Exception {
        for (Reply reply : Reply.values()) {
            if (reply != Reply.MISSING_TAG) check(reply, "application/pdf", ORIGINAL);
            check(reply, EdgeClient.documentMime("pptx"), ORIGINAL);
            check(reply, EdgeClient.VIDEO_MIME, ORIGINAL);
        }
        check(Reply.REMAINDER, EdgeClient.VIDEO_MIME, new byte[8 * 1024 * 1024 + 1]);
    }

    private static void check(Reply reply, String mime, byte[] original) throws Exception {
        String tag = etag(original);
        File destination = File.createTempFile("mocon-pdf-resume-check", ".pdf");
        try (ServerSocket server = new ServerSocket()) {
            server.bind(new InetSocketAddress("127.0.0.1", 0));
            server.setSoTimeout(4000);
            FutureTask<Void> responses = new FutureTask<>(() -> {
                serve(server, reply, tag, mime, original);
                return null;
            });
            Thread.startVirtualThread(responses);
            var constructor = EdgeClient.class.getDeclaredConstructors()[0];
            constructor.setAccessible(true);
            EdgeClient client = (EdgeClient) constructor.newInstance("http://127.0.0.1:" + server.getLocalPort() + "/", "", "fixture", null, null, null, false);
            boolean succeeds = reply == Reply.REMAINDER || reply == Reply.NO_LENGTH || reply == Reply.REPLACED;
            try {
                client.downloadPreview("preview", mime, destination, () -> false);
                require(succeeds, "unexpected success " + reply);
                byte[] expected = reply == Reply.REPLACED ? REPLACEMENT : original;
                require(Arrays.equals(Files.readAllBytes(destination.toPath()), expected), "incorrect assembled copy " + reply);
            } catch (EdgeClient.Failure error) {
                if (succeeds) throw error;
                int expected = reply == Reply.REVOKED ? 404 : reply == Reply.MISSING_TAG ? 200 : 206;
                require(error.status == expected, "incorrect failure " + reply);
            }
            responses.get(5, TimeUnit.SECONDS);
        } finally {
            Files.deleteIfExists(destination.toPath());
        }
    }

    private static void serve(ServerSocket server, Reply reply, String tag, String mime, byte[] original) throws Exception {
        try (Socket first = server.accept()) {
            Map<String, String> request = headers(first);
            require(!request.containsKey("range") && mime.equals(request.get("accept")), "incorrect format or range");
            int length = reply == Reply.NO_LENGTH ? -1 : original.length;
            send(first, mime, 200, reply == Reply.MISSING_TAG ? null : tag, "", length, Arrays.copyOf(original, CUT));
        }
        if (reply == Reply.MISSING_TAG) return;
        try (Socket retry = server.accept()) {
            Map<String, String> request = headers(retry);
            require(("bytes=" + CUT + "-").equals(request.get("range")), "incorrect resume offset");
            require(tag.equals(request.get("if-range")), "missing version validator");
            if (reply == Reply.REVOKED) {
                send(retry, mime, 404, tag, "", 0, new byte[0]);
            } else if (reply == Reply.REPLACED) {
                send(retry, mime, 200, etag(REPLACEMENT), "", REPLACEMENT.length, REPLACEMENT);
            } else {
                int start = CUT + (reply == Reply.WRONG_RANGE ? 1 : 0);
                byte[] body = Arrays.copyOfRange(original, start, original.length);
                if (reply == Reply.CORRUPTED) body[0] ^= 1;
                String range = "Content-Range: bytes " + start + "-" + (original.length - 1) + "/" + original.length + "\r\n";
                send(retry, mime, 206, tag, range, body.length, body);
            }
        }
    }

    private static Map<String, String> headers(Socket socket) throws IOException {
        socket.setSoTimeout(4000);
        BufferedReader request = new BufferedReader(new InputStreamReader(socket.getInputStream(), StandardCharsets.US_ASCII));
        require("GET /v1/preview HTTP/1.1".equals(request.readLine()), "unexpected request path");
        Map<String, String> headers = new TreeMap<>();
        String field;
        while ((field = request.readLine()) != null && !field.isEmpty()) {
            int separator = field.indexOf(':');
            headers.put(field.substring(0, separator).toLowerCase(Locale.ROOT), field.substring(separator + 1).trim());
        }
        require("Bearer fixture".equals(headers.get("authorization")), "missing credential");
        require("identity".equals(headers.get("accept-encoding")), "missing transfer encoding");
        return headers;
    }

    private static void send(Socket socket, String mime, int status, String tag, String range, int length, byte[] body) throws IOException {
        String headers = "HTTP/1.1 " + status + " File\r\nConnection: close\r\nContent-Type: " + mime + "\r\n"
            + (tag == null ? "" : "ETag: " + tag + "\r\n") + range + (length >= 0 ? "Content-Length: " + length + "\r\n" : "") + "\r\n";
        socket.getOutputStream().write(headers.getBytes(StandardCharsets.US_ASCII));
        socket.getOutputStream().write(body);
        socket.shutdownOutput();
    }

    private static String etag(byte[] content) throws Exception {
        return "\"" + HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(content)) + "\"";
    }

    private static void require(boolean condition, String reason) {
        if (!condition) throw new AssertionError(reason);
    }
}
