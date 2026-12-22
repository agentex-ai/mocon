package ai.agentex.mocon.mobile;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Color;
import android.graphics.pdf.PdfRenderer;
import android.net.Uri;
import android.net.nsd.NsdManager;
import android.net.nsd.NsdServiceInfo;
import android.os.Build;
import android.os.ParcelFileDescriptor;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.EOFException;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.RandomAccessFile;
import java.net.HttpURLConnection;
import java.net.Inet4Address;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.NetworkInterface;
import java.net.Socket;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.KeyFactory;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.KeyStore;
import java.security.MessageDigest;
import java.security.PrivateKey;
import java.security.PublicKey;
import java.security.SecureRandom;
import java.security.cert.CertificateException;
import java.security.cert.Certificate;
import java.security.cert.X509Certificate;
import java.security.spec.X509EncodedKeySpec;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Enumeration;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicReference;
import java.util.function.BooleanSupplier;
import java.util.function.Consumer;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

import javax.crypto.Cipher;
import javax.crypto.KeyAgreement;
import javax.crypto.KeyGenerator;
import javax.crypto.Mac;
import javax.crypto.SecretKey;
import javax.crypto.SecretKeyFactory;
import javax.crypto.spec.GCMParameterSpec;
import javax.crypto.spec.IvParameterSpec;
import javax.crypto.spec.PBEKeySpec;
import javax.crypto.spec.SecretKeySpec;
import javax.net.ssl.HttpsURLConnection;
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLSocketFactory;
import javax.net.ssl.TrustManager;
import javax.net.ssl.X509TrustManager;

final class EdgeClient {
    private static final int PREVIEW_PIXELS = 2048;
    private static final int DOCUMENT_PREVIEW_BYTES = 8 * 1024 * 1024;
    private static final int VIDEO_PREVIEW_BYTES = 32 * 1024 * 1024;
    private static final int LIBRARY_SITE_BYTES = 13 * 1024 * 1024;
    static final String VIDEO_MIME = "video/mp4";
    private static final Pattern PREVIEW_RANGE = Pattern.compile("bytes ([0-9]+)-([0-9]+)/([0-9]+)");
    private static final long ROUTE_CLOCK_START = System.nanoTime();
    private static final long LAN_RETRY_DELAY = TimeUnit.SECONDS.toNanos(6);
    final String home;
    final String deviceId;
    private final String token;
    private final PinnedServer pinned;
    private final String lan;
    private final PinnedServer lanPinned;
    private final boolean localOnly;
    private final WebRtcRoute webRtc = new WebRtcRoute();
    private volatile PinnedRoute learnedRelay;
    private volatile PinnedRoute learnedLan;
    private volatile long retryLan;
    private volatile boolean supportsPinnedFirst = true;
    private Context pairingContext;
    private String savedPairing;
    private long lastLanResponse;
    private long nextLanSearch;

    private static long routeTime() { return System.nanoTime() - ROUTE_CLOCK_START; }

    private static final class Connection {
        final HttpURLConnection http;
        final WebRtcRoute.Path proxy;
        final long started;

        Connection(HttpURLConnection http, WebRtcRoute.Path proxy, long started) {
            this.http = http;
            this.proxy = proxy;
            this.started = started;
        }
    }

    private EdgeClient(String home, String deviceId, String token, PinnedServer pinned,
                       String lan, PinnedServer lanPinned, boolean localOnly) {
        this.home = home;
        this.deviceId = deviceId;
        this.token = token;
        this.pinned = pinned;
        this.lan = lan;
        this.lanPinned = lanPinned;
        this.localOnly = localOnly;
    }

    static EdgeClient personal(int port, String token) {
        return new EdgeClient("http://127.0.0.1:" + port + "/", "personal", token, null, null, null, true);
    }

    boolean isPersonal() { return "personal".equals(deviceId); }

    private static final class PinnedRoute {
        final String home;
        final PinnedServer pin;
        PinnedRoute(String home, PinnedServer pin) {
            this.home = home;
            this.pin = pin;
        }
    }

    static final class Invitation {
        final String home;
        final String code;
        final PinnedServer pin;
        final String lan;
        final PinnedServer lanPin;
        final boolean localOnly;
        Invitation(String home, String code, PinnedServer pin, String lan, PinnedServer lanPin, boolean localOnly) {
            this.home = home;
            this.code = code;
            this.pin = pin;
            this.lan = lan;
            this.lanPin = lanPin;
            this.localOnly = localOnly;
        }
    }

    static Invitation invitation(String text) throws Exception {
        Uri link = Uri.parse(text.trim());
        if (text.length() > 2048 || !"mocon".equals(link.getScheme()) || !"pair".equals(link.getAuthority())
            || link.getFragment() != null || (link.getPath() != null && !link.getPath().isEmpty())) {
            throw new IOException("Scan a Mocon invite or paste its link.");
        }
        String address = link.getQueryParameter("home");
        String code = link.getQueryParameter("code");
        String pin = link.getQueryParameter("pin");
        String lan = link.getQueryParameter("lan");
        String lanPin = link.getQueryParameter("lan_pin");
        String local = link.getQueryParameter("local");
        if (address == null || code == null || !code.matches("[a-zA-Z0-9_-]{43}")
            || link.getQueryParameters("home").size() != 1 || link.getQueryParameters("code").size() != 1
            || link.getQueryParameters("pin").size() > 1 || link.getQueryParameters("lan").size() > 1
            || link.getQueryParameters("lan_pin").size() > 1 || link.getQueryParameters("local").size() > 1
            || (local != null && (!"1".equals(local) || lan != null))) {
            throw new IOException("The invitation is incomplete.");
        }
        String home = normalizedHome(address);
        lan = lan == null ? null : normalizedHome(lan);
        if ((lan == null) != (lanPin == null) || (lan != null && (pin == null || lan.equals(home)))) {
            throw new IOException("Both connection paths need their own fingerprint.");
        }
        return new Invitation(home, code, readPin(home, pin), lan, readPin(lan, lanPin), local != null);
    }

    private static PinnedServer readPin(String address, String pin) throws IOException {
        if (pin == null) return null;
        if (address == null || !"https".equalsIgnoreCase(Uri.parse(address).getScheme()) || !pin.matches("[a-fA-F0-9]{64}")) {
            throw new IOException("The invitation's home-node fingerprint is invalid.");
        }
        byte[] bytes = new byte[32];
        for (int i = 0; i < bytes.length; i++) bytes[i] = (byte) Integer.parseInt(pin.substring(i * 2, i * 2 + 2), 16);
        return new PinnedServer(bytes);
    }

    static EdgeClient pair(Invitation invite, String name) throws Exception {
        EdgeClient setup = new EdgeClient(invite.home, "", "", invite.pin, invite.lan, invite.lanPin, invite.localOnly);
        JSONObject response = setup.post(
            "pair", new JSONObject().put("name", name).put("code", invite.code), null);
        EdgeClient paired = new EdgeClient(invite.home, id(response.getJSONObject("device")), response.getString("token"),
            invite.pin, invite.lan, invite.lanPin, invite.localOnly);
        paired.retryLan = setup.retryLan;
        return paired;
    }

    private static final byte[] X25519_SPKI_PREFIX = new byte[]{
        0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x6e, 0x03, 0x21, 0x00
    };

    static String normalizeByocHubAddress(String raw) throws Exception {
        String trimmed = raw == null ? "" : raw.trim()
            .replace('\uff1a', ':')
            .replace('\u3002', '.')
            .replace('\uff0e', '.')
            .replace('\uff0f', '/');
        if (trimmed.isEmpty()) throw new IOException("Enter your home node address (e.g. 192.168.1.3:9443).");
        if (!trimmed.contains("://")) trimmed = "https://" + trimmed;
        return normalizedHome(trimmed);
    }

    private static PinnedServer captureTlsLeafPin(String home) throws Exception {
        URI uri = new URI(home);
        if (!"https".equalsIgnoreCase(uri.getScheme())) return null;
        String expectedHost = uri.getHost();
        AtomicReference<byte[]> capturedDer = new AtomicReference<>();
        X509TrustManager capturing = new X509TrustManager() {
            @Override public void checkServerTrusted(X509Certificate[] chain, String authType) throws CertificateException {
                if (chain == null || chain.length == 0) throw new CertificateException("No home-node TLS certificate.");
                chain[0].checkValidity();
                capturedDer.set(chain[0].getEncoded());
            }
            @Override public void checkClientTrusted(X509Certificate[] chain, String authType) throws CertificateException {
                throw new CertificateException("Client certificates are not expected.");
            }
            @Override public X509Certificate[] getAcceptedIssuers() { return new X509Certificate[0]; }
        };
        SSLContext tls = SSLContext.getInstance("TLS");
        tls.init(null, new TrustManager[]{capturing}, null);
        HttpsURLConnection conn = (HttpsURLConnection) new URI(home + "v1/pair/hello").toURL().openConnection(java.net.Proxy.NO_PROXY);
        conn.setInstanceFollowRedirects(false);
        conn.setSSLSocketFactory(tls.getSocketFactory());
        conn.setHostnameVerifier((hostname, session) -> expectedHost != null && expectedHost.equalsIgnoreCase(hostname));
        conn.setConnectTimeout(4000);
        conn.setReadTimeout(5000);
        conn.setRequestMethod("GET");
        try {
            int code = conn.getResponseCode();
            if (code < 200 || code >= 300) throw new IOException("Home node hello returned HTTP " + code);
        } finally {
            conn.disconnect();
        }
        byte[] der = capturedDer.get();
        if (der == null) throw new IOException("Could not capture TLS leaf certificate from home node.");
        byte[] fp = MessageDigest.getInstance("SHA-256").digest(der);
        PinnedServer pin = new PinnedServer(fp);
        pin.certificate = der;
        return pin;
    }

    private static String b64UrlNoPad(byte[] data) {
        return Base64.encodeToString(data, Base64.URL_SAFE | Base64.NO_WRAP | Base64.NO_PADDING);
    }

    private static byte[] b64UrlDecode(String value) {
        return Base64.decode(value, Base64.URL_SAFE);
    }

    private static byte[] sha256Bytes(String text) throws Exception {
        return MessageDigest.getInstance("SHA-256").digest(text.getBytes(StandardCharsets.UTF_8));
    }

    private static byte[] hmacSha256(byte[] key, byte[] msg) throws Exception {
        Mac mac = Mac.getInstance("HmacSHA256");
        mac.init(new SecretKeySpec(key, "HmacSHA256"));
        return mac.doFinal(msg);
    }

    private static byte[] hkdfSha256(byte[] salt, byte[] ikm, String info) throws Exception {
        byte[] prk = hmacSha256(salt, ikm);
        byte[] infoBytes = info.getBytes(StandardCharsets.UTF_8);
        byte[] expandMsg = Arrays.copyOf(infoBytes, infoBytes.length + 1);
        expandMsg[infoBytes.length] = 1;
        return hmacSha256(prk, expandMsg);
    }

    private static byte[] x25519Agree(PrivateKey clientPriv, String hubPkB64) throws Exception {
        byte[] rawHub = b64UrlDecode(hubPkB64);
        if (rawHub.length != 32) throw new IOException("Invalid X25519 public key length from home node.");
        byte[] spki44 = new byte[X25519_SPKI_PREFIX.length + 32];
        System.arraycopy(X25519_SPKI_PREFIX, 0, spki44, 0, X25519_SPKI_PREFIX.length);
        System.arraycopy(rawHub, 0, spki44, X25519_SPKI_PREFIX.length, 32);
        PublicKey hubPub = KeyFactory.getInstance("X25519").generatePublic(new X509EncodedKeySpec(spki44));
        KeyAgreement ka = KeyAgreement.getInstance("X25519");
        ka.init(clientPriv);
        ka.doPhase(hubPub, true);
        return ka.generateSecret();
    }

    private static byte[] openChaCha20Poly1305(byte[] key32, byte[] nonce12, byte[] aad, byte[] sealed) throws Exception {
        Cipher cipher;
        try {
            cipher = Cipher.getInstance("ChaCha20-Poly1305");
        } catch (GeneralSecurityException fallback) {
            cipher = Cipher.getInstance("ChaCha20/Poly1305/NoPadding");
        }
        cipher.init(Cipher.DECRYPT_MODE, new SecretKeySpec(key32, "ChaCha20"), new IvParameterSpec(nonce12));
        cipher.updateAAD(aad);
        return cipher.doFinal(sealed);
    }

    static EdgeClient pairWithShortCode(String rawHome, String rawCode, String name) throws Exception {
        String home = normalizeByocHubAddress(rawHome);
        String digits = rawCode == null ? "" : rawCode.replaceAll("[\\s-]", "");
        if (!digits.matches("[0-9]{6}")) {
            throw new IOException("Enter a 6-digit pairing code (for example 482-915).");
        }
        PinnedServer pin = captureTlsLeafPin(home);
        String observedFp = pin == null ? "" : "sha256:" + pin.hex();
        String channelMode = pin == null ? "relay-e2ee" : "tls-x509";
        String channelLabel = pin == null ? "relay-e2ee" : ("tls-x509|" + observedFp);

        byte[] rnd = new byte[16];
        new SecureRandom().nextBytes(rnd);
        String clientNonce = "scn_" + b64UrlNoPad(rnd);

        KeyPair kp = KeyPairGenerator.getInstance("X25519").generateKeyPair();
        byte[] spki = kp.getPublic().getEncoded();
        if (spki.length < 32) throw new IOException("Unexpected X25519 SPKI encoding.");
        byte[] rawClientPub = Arrays.copyOfRange(spki, spki.length - 32, spki.length);
        String clientPkB64 = b64UrlNoPad(rawClientPub);

        String rendezvousTag = hex(sha256Bytes("mocon-rendezvous-tag-v1|" + digits));
        byte[] sasKey = SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256").generateSecret(
            new PBEKeySpec(digits.toCharArray(),
                ("mocon-sas-pbkdf2-v1|" + clientNonce).getBytes(StandardCharsets.UTF_8), 60000, 256)
        ).getEncoded();

        String proofInput = "mocon-sas-client-v1|" + channelLabel + "|" + clientNonce + "|" + clientPkB64 + "|" + name;
        String proofHex = hex(hmacSha256(sasKey, proofInput.getBytes(StandardCharsets.UTF_8)));

        JSONObject req = new JSONObject()
            .put("rendezvous_tag", rendezvousTag)
            .put("client_nonce", clientNonce)
            .put("client_x25519_pk_b64", clientPkB64)
            .put("channel_mode", channelMode)
            .put("client_proof_hmac_hex", proofHex)
            .put("display_name", name)
            .put("role", "mobile-android")
            .put("capabilities", new JSONArray().put("mobile-android").put("hitl-approver").put("camera"));

        EdgeClient setup = new EdgeClient(home, "", "", pin, null, null, true);
        JSONObject resp = setup.post("pair/short-code", req, null);

        byte[] ecdh = x25519Agree(kp.getPrivate(), resp.getString("hub_x25519_pk_b64"));
        byte[] ikm = new byte[ecdh.length + sasKey.length];
        System.arraycopy(ecdh, 0, ikm, 0, ecdh.length);
        System.arraycopy(sasKey, 0, ikm, ecdh.length, sasKey.length);
        byte[] aeadKey = hkdfSha256(clientNonce.getBytes(StandardCharsets.UTF_8), ikm, "mocon-sas-x25519-aead-v1");
        byte[] aad = ("mocon-sas-seal-v1|" + channelLabel + "|" + clientNonce).getBytes(StandardCharsets.UTF_8);
        byte[] plain = openChaCha20Poly1305(
            aeadKey,
            b64UrlDecode(resp.getString("nonce_b64")),
            aad,
            b64UrlDecode(resp.getString("ciphertext_b64"))
        );

        JSONObject secret = new JSONObject(new String(plain, StandardCharsets.UTF_8));
        if (pin != null && !observedFp.equals(secret.optString("hub_cert_fingerprint"))) {
            throw new CertificateException("TLS leaf X.509 fingerprint mismatch against sealed Hub identity.");
        }
        String edgeDeviceId = hex(sha256Bytes(secret.getString("device_id"))).substring(0, 32);
        return new EdgeClient(home, edgeDeviceId, secret.getString("device_bearer_token"), pin, null, null, true);
    }

    static final class PendingKnock {
        final String home;
        final PinnedServer pin;
        final String observedFp;
        final String channelLabel;
        final PrivateKey clientPriv;
        final String knockId;
        final String visualPhrase;

        PendingKnock(String home, PinnedServer pin, String observedFp, String channelLabel,
                     PrivateKey clientPriv, String knockId, String visualPhrase) {
            this.home = home;
            this.pin = pin;
            this.observedFp = observedFp;
            this.channelLabel = channelLabel;
            this.clientPriv = clientPriv;
            this.knockId = knockId;
            this.visualPhrase = visualPhrase;
        }
    }

    static PendingKnock submitPeerKnock(String rawHome, String name) throws Exception {
        String home = normalizeByocHubAddress(rawHome);
        PinnedServer pin = captureTlsLeafPin(home);
        String observedFp = pin == null ? "" : "sha256:" + pin.hex();
        String channelMode = pin == null ? "relay-e2ee" : "tls-x509";
        String channelLabel = pin == null ? "relay-e2ee" : ("tls-x509|" + observedFp);

        KeyPair kp = KeyPairGenerator.getInstance("X25519").generateKeyPair();
        byte[] spki = kp.getPublic().getEncoded();
        byte[] rawClientPub = Arrays.copyOfRange(spki, spki.length - 32, spki.length);
        String clientPkB64 = b64UrlNoPad(rawClientPub);

        JSONObject req = new JSONObject()
            .put("client_x25519_pk_b64", clientPkB64)
            .put("channel_mode", channelMode)
            .put("display_name", name)
            .put("role", "mobile-android")
            .put("capabilities", new JSONArray().put("mobile-android").put("hitl-approver").put("camera"));

        EdgeClient setup = new EdgeClient(home, "", "", pin, null, null, true);
        JSONObject ticket = setup.post("pair/knock", req, null);
        return new PendingKnock(home, pin, observedFp, channelLabel, kp.getPrivate(),
            ticket.getString("knock_id"), ticket.getString("visual_phrase"));
    }

    static EdgeClient pollPeerKnock(PendingKnock session) throws Exception {
        EdgeClient setup = new EdgeClient(session.home, "", "", session.pin, null, null, true);
        JSONObject status = setup.get("pair/knock/" + Uri.encode(session.knockId));
        String state = status.optString("status");
        if ("pending".equals(state)) return null;
        if ("denied".equals(state)) throw new IOException("Peer device denied the knock request.");
        if (!"approved".equals(state)) throw new IOException("Unexpected knock status: " + state);

        JSONObject sealed = status.getJSONObject("sealed");
        byte[] ecdh = x25519Agree(session.clientPriv, sealed.getString("hub_x25519_pk_b64"));
        byte[] salt = (session.channelLabel + "|" + session.knockId).getBytes(StandardCharsets.UTF_8);
        byte[] aeadKey = hkdfSha256(salt, ecdh, "mocon-knock-x25519-aead-v1");
        byte[] aad = ("mocon-knock-seal-v1|" + session.channelLabel + "|" + session.knockId).getBytes(StandardCharsets.UTF_8);
        byte[] plain = openChaCha20Poly1305(
            aeadKey,
            b64UrlDecode(sealed.getString("nonce_b64")),
            aad,
            b64UrlDecode(sealed.getString("ciphertext_b64"))
        );
        JSONObject secret = new JSONObject(new String(plain, StandardCharsets.UTF_8));
        if (session.pin != null && !session.observedFp.equals(secret.optString("hub_cert_fingerprint"))) {
            throw new CertificateException("TLS leaf X.509 fingerprint mismatch on peer-approved knock.");
        }
        String edgeDeviceId = hex(sha256Bytes(secret.getString("device_id"))).substring(0, 32);
        return new EdgeClient(session.home, edgeDeviceId, secret.getString("device_bearer_token"),
            session.pin, null, null, true);
    }

    JSONObject mobileInbox() throws Exception {
        return get("mobile/inbox");
    }

    JSONObject respondMobileInbox(JSONObject body) throws Exception {
        return post("mobile/respond", body, null);
    }

    private static volatile List<String> cachedByocHubs = Collections.emptyList();
    private static volatile long cachedByocHubsAt = 0;
    private static final String DEFAULT_BLIND_RELAY_PREF = "default_blind_relay";

    static List<String> cachedHubsSnapshot() {
        return cachedByocHubs;
    }

    static String shortHubHostLabel(String hubUrl) {
        try {
            URI u = new URI(hubUrl);
            if (u.getHost() != null) {
                return u.getPort() > 0 && u.getPort() != 9443 ? (u.getHost() + ":" + u.getPort()) : u.getHost();
            }
        } catch (Exception ignored) { }
        return hubUrl;
    }

    static EdgeClient pairViaBlindRelayShortCode(String rawRelayUrl, String rawCode, String name) throws Exception {
        String relayHome = normalizeByocHubAddress(rawRelayUrl);
        String digits = rawCode == null ? "" : rawCode.replaceAll("[\\s-]", "");
        if (!digits.matches("[0-9]{6}")) {
            throw new IOException("Enter a 6-digit pairing code (for example 482-915).");
        }
        PinnedServer relayPin = captureTlsLeafPin(relayHome);

        byte[] rnd = new byte[16];
        new SecureRandom().nextBytes(rnd);
        String clientNonce = "scn_" + b64UrlNoPad(rnd);

        KeyPair kp = KeyPairGenerator.getInstance("X25519").generateKeyPair();
        byte[] spki = kp.getPublic().getEncoded();
        byte[] rawClientPub = Arrays.copyOfRange(spki, spki.length - 32, spki.length);
        String clientPkB64 = b64UrlNoPad(rawClientPub);

        String rendezvousTag = hex(sha256Bytes("mocon-rendezvous-tag-v1|" + digits));
        byte[] sasKey = SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256").generateSecret(
            new PBEKeySpec(digits.toCharArray(),
                ("mocon-sas-pbkdf2-v1|" + clientNonce).getBytes(StandardCharsets.UTF_8), 60000, 256)
        ).getEncoded();

        String channelLabel = "relay-e2ee";
        String proofInput = "mocon-sas-client-v1|" + channelLabel + "|" + clientNonce + "|" + clientPkB64 + "|" + name;
        String proofHex = hex(hmacSha256(sasKey, proofInput.getBytes(StandardCharsets.UTF_8)));

        JSONObject req = new JSONObject()
            .put("rendezvous_tag", rendezvousTag)
            .put("client_nonce", clientNonce)
            .put("client_x25519_pk_b64", clientPkB64)
            .put("channel_mode", "relay-e2ee")
            .put("client_proof_hmac_hex", proofHex)
            .put("display_name", name)
            .put("role", "mobile-android")
            .put("capabilities", new JSONArray().put("mobile-android").put("hitl-approver").put("camera"));

        EdgeClient relaySetup = new EdgeClient(relayHome, "", "", relayPin, null, null, true);
        JSONObject resp = relaySetup.post("dark-tunnel/rendezvous/pair", req, null);

        byte[] ecdh = x25519Agree(kp.getPrivate(), resp.getString("hub_x25519_pk_b64"));
        byte[] ikm = new byte[ecdh.length + sasKey.length];
        System.arraycopy(ecdh, 0, ikm, 0, ecdh.length);
        System.arraycopy(sasKey, 0, ikm, ecdh.length, sasKey.length);
        byte[] aeadKey = hkdfSha256(clientNonce.getBytes(StandardCharsets.UTF_8), ikm, "mocon-sas-x25519-aead-v1");
        byte[] aad = ("mocon-sas-seal-v1|" + channelLabel + "|" + clientNonce).getBytes(StandardCharsets.UTF_8);
        byte[] plain = openChaCha20Poly1305(
            aeadKey,
            b64UrlDecode(resp.getString("nonce_b64")),
            aad,
            b64UrlDecode(resp.getString("ciphertext_b64"))
        );

        JSONObject secret = new JSONObject(new String(plain, StandardCharsets.UTF_8));
        String hubFp = secret.getString("hub_cert_fingerprint");
        String hexFp = hubFp.startsWith("sha256:") ? hubFp.substring("sha256:".length()) : hubFp;
        JSONArray endpoints = secret.optJSONArray("hub_endpoints");
        String targetHome = null;
        if (endpoints != null) {
            for (int i = 0; i < endpoints.length(); i++) {
                String ep = endpoints.optString(i, "");
                if (ep.startsWith("https://")) {
                    targetHome = normalizedHome(ep);
                    break;
                }
            }
        }
        if (targetHome == null) throw new IOException("Paired via relay, but home node advertised no HTTPS endpoint.");
        PinnedServer hubPin = readPin(targetHome, hexFp);
        String edgeDeviceId = hex(sha256Bytes(secret.getString("device_id"))).substring(0, 32);
        return new EdgeClient(targetHome, edgeDeviceId, secret.getString("device_bearer_token"), hubPin, null, null, true);
    }

    static EdgeClient pairZeroUrlShortCode(Context context, String manualOverride, String rawCode, String name) throws Exception {
        String digits = rawCode == null ? "" : rawCode.replaceAll("[\\s-]", "");
        if (!digits.matches("[0-9]{6}")) {
            throw new IOException("Enter the 6-digit pairing code shown on your home node.");
        }
        String manual = manualOverride == null ? "" : manualOverride.trim();
        if (!manual.isEmpty()) {
            try {
                return pairWithShortCode(manual, digits, name);
            } catch (Failure f) {
                if (f.status == 404) return pairViaBlindRelayShortCode(manual, digits, name);
                throw f;
            }
        }

        List<String> hubs = autoLocateByocHubs(context, false);
        if (hubs.isEmpty()) hubs = autoLocateByocHubs(context, true);

        Exception lastError = null;
        for (String candidate : hubs) {
            try {
                return pairWithShortCode(candidate, digits, name);
            } catch (Exception err) {
                lastError = err;
            }
        }

        String defaultRelay = settings(context).getString(DEFAULT_BLIND_RELAY_PREF, "");
        if (defaultRelay != null && !defaultRelay.trim().isEmpty()) {
            return pairViaBlindRelayShortCode(defaultRelay.trim(), digits, name);
        }

        if (lastError != null) throw lastError;
        throw new IOException("No Mocon home node detected on Wi-Fi. Connect to the same network or expand Advanced options.");
    }

    static PendingKnock submitZeroUrlPeerKnock(Context context, String manualOverride, String name) throws Exception {
        String manual = manualOverride == null ? "" : manualOverride.trim();
        if (!manual.isEmpty()) return submitPeerKnock(manual, name);

        List<String> hubs = autoLocateByocHubs(context, false);
        if (hubs.isEmpty()) hubs = autoLocateByocHubs(context, true);
        if (hubs.isEmpty()) {
            throw new IOException("No Mocon home node detected on Wi-Fi. Connect to the same network or use 6-digit pairing.");
        }
        return submitPeerKnock(hubs.get(0), name);
    }

    static List<String> autoLocateByocHubs(Context context, boolean forceRefresh) {
        long now = routeTime();
        List<String> snapshot = cachedByocHubs;
        if (!forceRefresh && !snapshot.isEmpty() && (now - cachedByocHubsAt) < TimeUnit.SECONDS.toNanos(45)) {
            return snapshot;
        }
        Set<String> discovered = new LinkedHashSet<>(discoverAllByocHubsLan(context, 1300));
        if (discovered.isEmpty()) {
            discovered.addAll(probeLocalSubnetByocHubs());
        }
        List<String> result = Collections.unmodifiableList(new ArrayList<>(discovered));
        if (!result.isEmpty()) {
            cachedByocHubs = result;
            cachedByocHubsAt = routeTime();
        }
        return result;
    }

    private static Inet4Address firstPrivateIpv4(NsdServiceInfo resolved) {
        if (Build.VERSION.SDK_INT >= 34) {
            for (InetAddress candidate : resolved.getHostAddresses()) {
                if (candidate instanceof Inet4Address && privateIpv4(candidate.getHostAddress())) {
                    return (Inet4Address) candidate;
                }
            }
        }
        InetAddress legacy = resolved.getHost();
        if (legacy instanceof Inet4Address && privateIpv4(legacy.getHostAddress())) {
            return (Inet4Address) legacy;
        }
        return null;
    }

    static List<String> discoverAllByocHubsLan(Context context, long timeoutMs) {
        NsdManager manager = context.getSystemService(NsdManager.class);
        if (manager == null) return Collections.emptyList();
        Set<String> found = Collections.synchronizedSet(new LinkedHashSet<>());
        CountDownLatch firstFound = new CountDownLatch(1);
        NsdManager.DiscoveryListener listener = new NsdManager.DiscoveryListener() {
            @Override public void onDiscoveryStarted(String serviceType) { }
            @Override public void onDiscoveryStopped(String serviceType) { firstFound.countDown(); }
            @Override public void onStartDiscoveryFailed(String serviceType, int error) { firstFound.countDown(); }
            @Override public void onStopDiscoveryFailed(String serviceType, int error) { firstFound.countDown(); }
            @Override public void onServiceLost(NsdServiceInfo service) { }
            @Override public void onServiceFound(NsdServiceInfo service) {
                try {
                    manager.resolveService(service, new NsdManager.ResolveListener() {
                        @Override public void onResolveFailed(NsdServiceInfo ignored, int error) { }
                        @Override public void onServiceResolved(NsdServiceInfo resolved) {
                            Inet4Address ipv4 = firstPrivateIpv4(resolved);
                            if (ipv4 != null && resolved.getPort() > 0) {
                                Map<String, byte[]> attrs = resolved.getAttributes();
                                byte[] rawScheme = attrs == null ? null : attrs.get("scheme");
                                String scheme = rawScheme != null && "http".equalsIgnoreCase(new String(rawScheme, StandardCharsets.UTF_8))
                                    ? "http" : "https";
                                found.add(scheme + "://" + ipv4.getHostAddress() + ":" + resolved.getPort() + "/");
                                firstFound.countDown();
                            }
                        }
                    });
                } catch (RuntimeException ignored) { }
            }
        };
        try {
            manager.discoverServices("_mocon-byoc._tcp.", NsdManager.PROTOCOL_DNS_SD, listener);
        } catch (RuntimeException unavailable) { return Collections.emptyList(); }
        try {
            if (firstFound.await(timeoutMs, TimeUnit.MILLISECONDS)) {
                // Allow a brief 180ms window for any second Hub on the same LAN to resolve too.
                Thread.sleep(180);
            }
            return new ArrayList<>(found);
        } catch (InterruptedException interrupted) {
            Thread.currentThread().interrupt();
            return new ArrayList<>(found);
        } finally {
            try { manager.stopServiceDiscovery(listener); }
            catch (RuntimeException alreadyStopped) { }
        }
    }

    static List<String> probeLocalSubnetByocHubs() {
        List<String> prefixes = new ArrayList<>();
        List<String> localIps = new ArrayList<>();
        try {
            Enumeration<NetworkInterface> ifaces = NetworkInterface.getNetworkInterfaces();
            while (ifaces != null && ifaces.hasMoreElements()) {
                NetworkInterface nif = ifaces.nextElement();
                if (!nif.isUp() || nif.isLoopback()) continue;
                Enumeration<InetAddress> addrs = nif.getInetAddresses();
                while (addrs.hasMoreElements()) {
                    InetAddress addr = addrs.nextElement();
                    if (!(addr instanceof Inet4Address)) continue;
                    String ip = addr.getHostAddress();
                    if (!privateIpv4(ip) || ip.startsWith("169.254.")) continue;
                    localIps.add(ip);
                    int lastDot = ip.lastIndexOf('.');
                    if (lastDot > 0) {
                        String prefix = ip.substring(0, lastDot + 1);
                        if (!prefixes.contains(prefix)) {
                            if (ip.startsWith("192.168.")) prefixes.add(0, prefix);
                            else prefixes.add(prefix);
                        }
                    }
                }
            }
        } catch (Exception ignored) { }
        if (prefixes.isEmpty()) return Collections.emptyList();

        Set<String> hits = Collections.synchronizedSet(new LinkedHashSet<>());
        ExecutorService pool = Executors.newFixedThreadPool(48);
        try {
            List<Future<?>> tasks = new ArrayList<>();
            int scannedPrefixes = Math.min(prefixes.size(), 2);
            for (int p = 0; p < scannedPrefixes; p++) {
                String prefix = prefixes.get(p);
                for (int host = 1; host <= 254; host++) {
                    String candidateIp = prefix + host;
                    if (localIps.contains(candidateIp)) continue;
                    tasks.add(pool.submit(() -> {
                        try (Socket sock = new Socket()) {
                            sock.connect(new InetSocketAddress(candidateIp, 9443), 240);
                        } catch (IOException unreachable) {
                            return;
                        }
                        String url = "https://" + candidateIp + ":9443/";
                        try {
                            if (captureTlsLeafPin(url) != null) {
                                hits.add(url);
                            }
                        } catch (Exception ignored) { }
                    }));
                }
            }
            for (Future<?> f : tasks) {
                try { f.get(2500, TimeUnit.MILLISECONDS); }
                catch (Exception ignored) { }
            }
        } finally {
            pool.shutdownNow();
        }
        return new ArrayList<>(hits);
    }

    static String discoverByocHubLan(Context context) {
        List<String> all = autoLocateByocHubs(context, false);
        return all.isEmpty() ? null : all.get(0);
    }

    static String normalizedHome(String value) throws Exception {
        URI uri = new URI(value.trim()).normalize();
        String scheme = uri.getScheme();
        if (uri.getHost() == null || uri.getUserInfo() != null || uri.getQuery() != null
            || uri.getFragment() != null || (!"https".equalsIgnoreCase(scheme)
            && !("http".equalsIgnoreCase(scheme) && "127.0.0.1".equals(uri.getHost())))) {
            throw new IOException("Enter a valid HTTPS home node address.");
        }
        String home = uri.toASCIIString();
        return home.endsWith("/") ? home : home + "/";
    }

    static String id(JSONObject value) throws JSONException {
        return id(value, "id");
    }

    static String id(JSONObject value, String field) throws JSONException {
        String id = value.getString(field);
        if (!id.matches("[a-fA-F0-9]{32}")) throw new JSONException("Invalid ID.");
        return id;
    }

    String workerToken() { return token; }

    private JSONObject routes() throws JSONException {
        PinnedRoute relay = learnedRelay;
        PinnedRoute local = preferredLan(relay);
        if (relay == null && lan == null && local != null) {
            JSONObject routes = new JSONObject().put("home", local.home).put("pin", local.pin.hex());
            if (localOnly) routes.put("local_only", true);
            return routes;
        }
        JSONObject routes = new JSONObject().put("home", relay == null ? home : relay.home);
        PinnedServer remotePin = relay == null ? pinned : relay.pin;
        if (remotePin != null) routes.put("pin", remotePin.hex());
        if (local != null) routes.put("lan", local.home).put("lan_pin", local.pin.hex());
        if (localOnly) routes.put("local_only", true);
        return routes;
    }

    String workerRoutes() throws JSONException { return routes().toString(); }

    String openProject(String run, int number) throws Exception {
        String pairing = routes().put("device_id", deviceId).put("token", token).toString();
        return webRtc.openProject(pairing, run, number);
    }

    void closeProject(String address) { webRtc.closeProject(address); }

    void close() { webRtc.close(); }

    JSONObject get(String path) throws Exception { return request(path, null, null, 12000); }

    JSONObject tasks(String path, boolean pinnedFirst) throws Exception {
        if (pinnedFirst && supportsPinnedFirst) {
            try {
                return get(path + (path.contains("?") ? "&" : "?") + "pinned_first=true");
            } catch (Failure error) {
                if (error.status != 400) throw error;
                supportsPinnedFirst = false;
            }
        }
        return get(path);
    }

    JSONObject notifications(String before, boolean includeFailed, boolean pendingOnly) throws Exception {
        Uri.Builder path = new Uri.Builder().path("notifications/inbox");
        if (before != null) path.appendQueryParameter("before", before);
        if (includeFailed) path.appendQueryParameter("include_failed", "true");
        if (pendingOnly) path.appendQueryParameter("pending_only", "true");
        return get(path.build().toString());
    }

    JSONObject post(String path, JSONObject data, String key) throws Exception {
        return request(path, data, key, 12000);
    }

    JSONObject sendRecording(String path, JSONObject data, String key) throws Exception {
        return request(path, data, key, 90000);
    }

    JSONObject put(String path, JSONObject data) throws Exception {
        return request(path, data, null, 12000, "PUT", null);
    }

    JSONObject editTask(String id, String field, Object value) throws Exception {
        return request("tasks/" + id, new JSONObject().put(field, value), null, 12000, "PATCH", null);
    }

    JSONObject revokeMemory(long id, long revision) throws Exception {
        return request("memories/" + id + "/" + revision, null, null, 12000, "DELETE", null);
    }

    JSONObject changeSchedule(String method, String path, JSONObject data, String key, String revision) throws Exception {
        if (revision != null && !revision.matches("[a-fA-F0-9]{64}")) throw new IOException("Invalid plan revision.");
        return request(path, data, key, 12000, method, revision);
    }

    JSONObject submit(String task, String prompt, String workflow, String consultation,
                      List<String> files, List<String> documents, boolean branchAttachments, String key) throws Exception {
        JSONObject data = new JSONObject().put("prompt", prompt);
        if (workflow == null) data.put("generic", true);
        else data.put("workflow", workflow);
        if (consultation != null) data.put("consultation_model", consultation).put("consultation_required", true);
        if (task != null) data.put("task_id", task);
        if (branchAttachments) data.put("branch_attachments", true);
        attachments(data, files, documents);
        // The home node may wait up to 12 seconds for each source file before accepting the run.
        return request("runs", data, key, 12000 + files.size() * 12000);
    }

    JSONObject recommend(String task, String prompt, List<String> documents) throws Exception {
        JSONObject data = new JSONObject().put("prompt", prompt);
        if (task != null) data.put("task_id", task);
        attachments(data, java.util.Collections.emptyList(), documents);
        return post("workflow-recommendation", data, null);
    }

    JSONObject createLibrary(String instruction, List<String> documents, String key) throws Exception {
        JSONObject data = new JSONObject().put("prompt", instruction);
        attachments(data, java.util.Collections.emptyList(), documents);
        return post("runs", data, key);
    }

    void downloadLibrarySite(String id, File file) throws Exception {
        if (!id.matches("[a-fA-F0-9]{32}")) throw new IOException("Invalid knowledge base ID.");
        byte[] instruction = "导出当前知识库为网页".getBytes(StandardCharsets.UTF_8);
        Connection route = connect("tasks/" + id + "/library/site", "text/html", 12000,
            instruction.length, "text/plain; charset=utf-8", null, "POST", null);
        HttpURLConnection connection = route.http;
        try {
            try (OutputStream output = connection.getOutputStream()) { output.write(instruction); }
            int status = responseCode(route);
            if (status != 200) throw responseFailure(status, responseText(connection.getErrorStream(), 16 * 1024));
            String type = connection.getContentType();
            if (type == null || !type.split(";", 2)[0].trim().equalsIgnoreCase("text/html")) {
                throw new IOException("The home node did not return an HTML page.");
            }
            long expected = connection.getContentLengthLong();
            if (expected > LIBRARY_SITE_BYTES) throw new IOException("The offline page is too large.");
            // A 2 MiB text snapshot can expand sixfold when JSON escapes its contents.
            int written = 0;
            try (InputStream input = connection.getInputStream(); OutputStream output = new FileOutputStream(file)) {
                byte[] buffer = new byte[8192];
                int read;
                while ((read = input.read(buffer)) != -1) {
                    if (read > LIBRARY_SITE_BYTES - written) throw new IOException("The offline page is too large.");
                    output.write(buffer, 0, read);
                    written += read;
                }
            }
            if (written == 0 || (expected >= 0 && written != expected)) {
                throw new IOException("The home node did not return a complete HTML page.");
            }
        } catch (IOException error) {
            failedRoute(route, error);
            throw error;
        } finally {
            connection.disconnect();
        }
    }

    private static void attachments(JSONObject data, List<String> files, List<String> documents) throws JSONException {
        if (files.isEmpty() && documents.isEmpty()) return;
        JSONArray attachments = new JSONArray();
        for (String file : files) attachments.put(new JSONObject().put("resource_id", file));
        for (String document : documents) attachments.put(new JSONObject().put("upload_id", document));
        data.put("attachments", attachments);
    }

    JSONObject uploadChunk(String path, byte[] bytes, int length) throws Exception {
        return request(path, bytes, length, "application/octet-stream", null, 30000, "PATCH", null);
    }

    JSONObject finishUpload(String path) throws Exception {
        return request(path + "/complete", new JSONObject(), null, 120000);
    }

    void removeUpload(String id) throws Exception {
        request("upload-sessions/" + id, null, null, 12000, "DELETE", null);
    }

    JSONObject source(String run, String reference) throws Exception {
        return get(sourcePath(run, reference));
    }

    static String sourcePath(String run, String reference) {
        return "runs/" + run + "/source?ref=" + Uri.encode(reference);
    }

    Bitmap sourcePage(String path, int number, File cache, BooleanSupplier closed) throws Exception {
        File file = File.createTempFile("source-preview-", ".pdf", cache);
        try {
            downloadPreview(path + "&file=true", "application/pdf", file, closed);
            checkPreviewOpen(closed);
            try (ParcelFileDescriptor descriptor = ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY);
                 PdfRenderer pdf = new PdfRenderer(descriptor)) {
                if (number < 1 || number > pdf.getPageCount()) throw new IOException("The cited page is missing from this copy.");
                try (PdfRenderer.Page page = pdf.openPage(number - 1)) {
                    float scale = Math.min(3f, (float) PREVIEW_PIXELS / Math.max(page.getWidth(), page.getHeight()));
                    Bitmap bitmap = Bitmap.createBitmap(Math.max(1, Math.round(page.getWidth() * scale)),
                        Math.max(1, Math.round(page.getHeight() * scale)), Bitmap.Config.ARGB_8888);
                    bitmap.eraseColor(Color.WHITE);
                    page.render(bitmap, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY);
                    return bitmap;
                }
            }
        } finally {
            file.delete();
        }
    }

    static String documentMime(String format) {
        switch (format) {
            case "pdf": return "application/pdf";
            case "docx": return "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
            case "xlsx": return "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
            case "pptx": return "application/vnd.openxmlformats-officedocument.presentationml.presentation";
            default: return null;
        }
    }

    void downloadPreview(String path, String mime, File file, BooleanSupplier closed) throws Exception {
        int previewLimit = VIDEO_MIME.equals(mime) ? VIDEO_PREVIEW_BYTES : DOCUMENT_PREVIEW_BYTES;
        byte[] buffer = new byte[8192];
        String etag = null;
        long received = 0;
        long total = -1;
        // ponytail: retry twice within the open preview. Keep partial copies only until it closes.
        try (RandomAccessFile output = new RandomAccessFile(file, "rw")) {
            for (int attempt = 0; ; attempt++) {
                checkPreviewOpen(closed);
                long offset = etag != null && (total < 0 || received < total) ? received : 0;
                String validator = etag;
                Connection route = null;
                try {
                    route = connect(path, mime, 12000, -1, null, null, "GET", null, request -> {
                        request.setRequestProperty("Accept-Encoding", "identity");
                        if (offset > 0) {
                            request.setRequestProperty("Range", "bytes=" + offset + "-");
                            request.setRequestProperty("If-Range", validator);
                        }
                    });
                    HttpURLConnection connection = route.http;
                    int status = responseCode(route);
                    if (status != 200 && (status != 206 || offset == 0)) {
                        throw new Failure(status, "Could not open file (HTTP " + status + ").");
                    }
                    String encoding = connection.getContentEncoding();
                    if (!mime.equalsIgnoreCase(connection.getContentType())
                        || (encoding != null && !"identity".equalsIgnoreCase(encoding))) {
                        throw new Failure(status, "File preview unavailable.");
                    }
                    long length = previewByteCount(connection.getHeaderField("Content-Length"), status);
                    String tag = connection.getHeaderField("ETag");
                    if (status == 206) {
                        String range = connection.getHeaderField("Content-Range");
                        Matcher fields = PREVIEW_RANGE.matcher(range == null ? "" : range);
                        if (!validator.equals(tag) || !fields.matches()) {
                            throw new Failure(status, "The home node returned an invalid file range.");
                        }
                        long start = previewByteCount(fields.group(1), status);
                        long end = previewByteCount(fields.group(2), status);
                        long size = previewByteCount(fields.group(3), status);
                        if (start != offset || size <= offset || size > previewLimit || end != size - 1
                            || (total >= 0 && total != size) || (length >= 0 && length != size - offset)) {
                            throw new Failure(status, "The home node returned an invalid file range.");
                        }
                        total = size;
                        output.setLength(received);
                        output.seek(received);
                    } else {
                        if (length > previewLimit) throw new Failure(status, "File exceeds the preview budget.");
                        received = 0;
                        total = length;
                        etag = tag != null && tag.matches("\"[0-9a-fA-F]{64}\"") ? tag : null;
                        if (etag == null && !"application/pdf".equals(mime)) {
                            throw new Failure(status, "The home node did not provide a file checksum.");
                        }
                        output.setLength(0);
                        output.seek(0);
                    }
                    try (InputStream input = connection.getInputStream()) {
                        int read;
                        while ((read = input.read(buffer)) != -1) {
                            checkPreviewOpen(closed);
                            if (received + read > previewLimit || (total >= 0 && received + read > total)) {
                                throw new Failure(status, "The home node returned an unexpected file size.");
                            }
                            output.write(buffer, 0, read);
                            received += read;
                        }
                    }
                    if (total >= 0 && received != total) throw new EOFException("The file download was interrupted.");
                    if (received == 0) throw new Failure(status, "The file is empty.");
                    if (etag != null && !etag.equalsIgnoreCase(previewTag(output, buffer, closed))) {
                        if (total < 0) throw new EOFException("The file download was interrupted.");
                        throw new Failure(status, "The file could not be verified.");
                    }
                    return;
                } catch (IOException error) {
                    if (route != null) failedRoute(route, error);
                    if (error instanceof Failure && ((Failure) error).status != 502
                        && ((Failure) error).status != 503 && ((Failure) error).status != 504) throw error;
                    if (attempt == 2) throw error;
                } finally {
                    if (route != null) route.http.disconnect();
                }
            }
        }
    }

    private static long previewByteCount(String value, int status) throws Failure {
        if (value == null) return -1;
        try {
            long count = Long.parseLong(value);
            if (count >= 0) return count;
        } catch (NumberFormatException invalid) { }
        throw new Failure(status, "The home node returned an invalid file size.");
    }

    private static String previewTag(RandomAccessFile file, byte[] buffer, BooleanSupplier closed) throws Exception {
        MessageDigest digest = MessageDigest.getInstance("SHA-256");
        file.seek(0);
        int read;
        while ((read = file.read(buffer)) != -1) {
            checkPreviewOpen(closed);
            digest.update(buffer, 0, read);
        }
        return "\"" + hex(digest.digest()) + "\"";
    }

    private static void checkPreviewOpen(BooleanSupplier closed) throws InterruptedException {
        if (closed.getAsBoolean() || Thread.currentThread().isInterrupted()) throw new InterruptedException("Preview closed.");
    }

    Bitmap preview(String run, int artifact, int length) throws Exception {
        if (length <= 0 || length > 16 * 1024 * 1024) throw new IOException("Invalid image size.");
        return imagePreview("runs/" + run + "/artifacts/" + artifact, length, 16 * 1024 * 1024);
    }

    Bitmap attachmentImage(String run, int number) throws Exception {
        return imagePreview(sourcePath(run, "mocon-attachment:" + number + "/1") + "&file=true", -1, 1024 * 1024);
    }

    private Bitmap imagePreview(String path, int length, int limit) throws Exception {
        Connection route = connect(path, "image/png, image/jpeg", 12000);
        HttpURLConnection connection = route.http;
        byte[] bytes;
        try {
            int status = responseCode(route);
            if (status != 200) throw new Failure(status, "Could not open image (HTTP " + status + ").");
            if (length < 0) length = connection.getContentLength();
            if (length == 0 || length > limit) throw new IOException("Invalid image size.");
            try (DataInputStream input = new DataInputStream(connection.getInputStream())) {
                if (length > 0) {
                    bytes = new byte[length];
                    input.readFully(bytes);
                    if (input.read() != -1) throw new IOException("Unexpected image size.");
                } else {
                    // ponytail: keep previews in memory up to the existing byte limit when the route has no length header.
                    ByteArrayOutputStream body = new ByteArrayOutputStream();
                    byte[] buffer = new byte[8192];
                    int read;
                    while ((read = input.read(buffer)) != -1) {
                        if (read > limit - body.size()) throw new IOException("Image exceeds the preview budget.");
                        body.write(buffer, 0, read);
                    }
                    bytes = body.toByteArray();
                }
            }
        } catch (IOException error) {
            failedRoute(route, error);
            throw error;
        } finally {
            connection.disconnect();
        }
        BitmapFactory.Options options = new BitmapFactory.Options();
        options.inJustDecodeBounds = true;
        BitmapFactory.decodeByteArray(bytes, 0, bytes.length, options);
        if (options.outWidth <= 0 || options.outHeight <= 0) throw new IOException("Invalid image.");
        options.inJustDecodeBounds = false;
        options.inSampleSize = 1;
        // ponytail: bound decode memory for the on-screen preview. Use tiled decoding if zoom is added.
        int largest = Math.max(options.outWidth, options.outHeight);
        while (largest / options.inSampleSize > PREVIEW_PIXELS) options.inSampleSize *= 2;
        Bitmap image = BitmapFactory.decodeByteArray(bytes, 0, bytes.length, options);
        if (image == null) throw new IOException("Could not decode image.");
        return image;
    }

    private Connection connect(String path, String accept, int readTimeout) throws Exception {
        return connect(path, accept, readTimeout, -1, null, null, "GET", null);
    }

    private Connection connect(String path, String accept, int readTimeout, int length, String contentType,
                                      String key, String method, String revision) throws Exception {
        return connect(path, accept, readTimeout, length, contentType, key, method, revision, null);
    }

    private Connection connect(String path, String accept, int readTimeout, int length, String contentType,
                                      String key, String method, String revision, Consumer<HttpURLConnection> headers) throws Exception {
        try {
            return connectKnown(path, accept, readTimeout, length, contentType, key, method, revision, headers);
        } catch (IOException unavailable) {
            if (!canRetryConnection(method, unavailable)) throw unavailable;
            PinnedRoute recovered = discoverLan();
            if (recovered == null) throw unavailable;
            return open(recovered.home, recovered.pin, null, path, accept, 900, readTimeout,
                        length, contentType, key, method, revision, headers);
        }
    }

    private Connection connectKnown(String path, String accept, int readTimeout, int length, String contentType,
                                      String key, String method, String revision, Consumer<HttpURLConnection> headers) throws Exception {
        PinnedRoute relay = learnedRelay;
        String home = relay == null ? this.home : relay.home;
        PinnedServer pinned = relay == null ? this.pinned : relay.pin;
        PinnedRoute lan = preferredLan(relay);
        // ponytail: prefer one pinned LAN route and retry it periodically while relaying.
        if (lan != null && routeTime() >= retryLan) {
            try { return open(lan.home, lan.pin, null, path, accept, 900, readTimeout, length, contentType, key, method, revision, headers); }
            catch (IOException unavailable) {
                retryLan = routeTime() + LAN_RETRY_DELAY;
                if (!canRetryConnection(method, unavailable)) throw unavailable;
                return openRemote(home, pinned, path, accept, readTimeout, length, contentType, key, method, revision, headers);
            }
        }
        try { return openRemote(home, pinned, path, accept, readTimeout, length, contentType, key, method, revision, headers); }
        catch (IOException unavailable) {
            PinnedRoute local = preferredLan(learnedRelay);
            if (local == null || !canRetryConnection(method, unavailable)) throw unavailable;
            Connection recovered = open(local.home, local.pin, null, path, accept, 900, readTimeout, length, contentType, key, method, revision, headers);
            retryLan = 0;
            return recovered;
        }
    }

    private PinnedRoute preferredLan(PinnedRoute relay) {
        PinnedRoute updated = learnedLan;
        if (updated != null) return updated;
        if (relay != null) return new PinnedRoute(home, pinned);
        return lan == null ? null : new PinnedRoute(lan, lanPinned);
    }

    private static boolean canRetryConnection(String method, IOException failure) {
        return "GET".equals(method) || failure instanceof java.net.ConnectException
            || failure instanceof java.net.UnknownHostException || failure instanceof javax.net.ssl.SSLHandshakeException;
    }

    private Connection openRemote(String home, PinnedServer pinned, String path, String accept, int readTimeout,
                                  int length, String contentType, String key, String method, String revision,
                                  Consumer<HttpURLConnection> headers) throws Exception {
        if (!localOnly && pinned != null && !token.isEmpty()) {
            WebRtcRoute.Path via = webRtc.select(home, pinned.hex(), deviceId, token);
            if (via != null) {
                try { return open(home, pinned, via, path, accept, 4000, readTimeout, length, contentType, key, method, revision, headers); }
                catch (IOException unavailable) {
                    webRtc.failed(via);
                    if (!canRetryConnection(method, unavailable)) throw unavailable;
                }
            }
        }
        return open(home, pinned, null, path, accept, 5000, readTimeout, length, contentType, key, method, revision, headers);
    }

    private Connection open(String address, PinnedServer peer, WebRtcRoute.Path proxy, String path, String accept,
                                   int connectTimeout, int readTimeout, int length, String contentType, String key,
                                   String method, String revision, Consumer<HttpURLConnection> headers) throws Exception {
        HttpURLConnection connection = (HttpURLConnection) new URI(address + "v1/" + path)
            .toURL().openConnection(proxy == null ? java.net.Proxy.NO_PROXY : proxy.proxy);
        connection.setInstanceFollowRedirects(false);
        if (connection instanceof HttpsURLConnection && peer != null) {
            HttpsURLConnection https = (HttpsURLConnection) connection;
            https.setSSLSocketFactory(peer.sockets());
            String addressHost = new URI(address).getHost();
            if (privateIpv4(addressHost)) {
                // The pinned certificate is the LAN identity across private-address changes.
                https.setHostnameVerifier((hostname, session) -> {
                    try {
                        Certificate[] chain = session.getPeerCertificates();
                        if (!addressHost.equals(hostname) || chain.length == 0 || !(chain[0] instanceof X509Certificate)) return false;
                        peer.checkServerTrusted(new X509Certificate[]{(X509Certificate) chain[0]}, "X.509");
                        return true;
                    } catch (javax.net.ssl.SSLPeerUnverifiedException | CertificateException failure) { return false; }
                });
            }
        }
        connection.setConnectTimeout(connectTimeout);
        connection.setReadTimeout(readTimeout);
        connection.setRequestProperty("Accept", accept);
        if (!token.isEmpty()) connection.setRequestProperty("Authorization", "Bearer " + token);
        if (key != null) connection.setRequestProperty("Idempotency-Key", key);
        if (revision != null) connection.setRequestProperty("If-Match", "\"" + revision + "\"");
        if (headers != null) headers.accept(connection);
        connection.setRequestMethod(method);
        if (length >= 0) {
            connection.setDoOutput(true);
            connection.setRequestProperty("Content-Type", contentType);
            connection.setFixedLengthStreamingMode(length);
        }
        long started = routeTime();
        try {
            connection.connect();
            return new Connection(connection, proxy, started);
        } catch (IOException error) {
            connection.disconnect();
            throw error;
        }
    }

    private JSONObject request(String path, JSONObject data, String key, int readTimeout) throws Exception {
        return request(path, data, key, readTimeout, data == null ? "GET" : "POST", null);
    }

    private JSONObject request(String path, JSONObject data, String key, int readTimeout,
                               String method, String revision) throws Exception {
        byte[] body = data == null ? null : data.toString().getBytes(StandardCharsets.UTF_8);
        return request(path, body, body == null ? -1 : body.length, "application/json", key, readTimeout, method, revision);
    }

    private JSONObject request(String path, byte[] body, int length, String contentType, String key, int readTimeout,
                               String method, String revision) throws Exception {
        // ponytail: give interrupted reads one attempt over another route.
        for (boolean retry = "GET".equals(method); ; retry = false) {
            Connection route = connect(path, "application/json", readTimeout, length, contentType, key, method, revision);
            try {
                return exchange(route, body, length);
            } catch (IOException error) {
                boolean alternate = failedRoute(route, error);
                if (!retry || !alternate) throw error;
            } finally {
                route.http.disconnect();
            }
        }
    }

    private JSONObject exchange(Connection route, byte[] body, int length) throws Exception {
        HttpURLConnection connection = route.http;
        if (body != null) {
            try (OutputStream output = connection.getOutputStream()) { output.write(body, 0, length); }
        }
        int status = responseCode(route);
        boolean ok = status >= 200 && status < 300;
        InputStream stream = ok ? connection.getInputStream() : connection.getErrorStream();
        String text = responseText(stream, ok ? 8 * 1024 * 1024 : 16 * 1024);
        if (ok) return new JSONObject(text);
        throw responseFailure(status, text);
    }

    private static String responseText(InputStream stream, int limit) throws IOException {
        if (stream == null) return "{}";
        try (InputStream input = stream; ByteArrayOutputStream output = new ByteArrayOutputStream()) {
            byte[] bytes = new byte[8192];
            int read;
            while ((read = input.read(bytes)) != -1) {
                if (output.size() + read > limit) throw new IOException("Response is too large.");
                output.write(bytes, 0, read);
            }
            return new String(output.toByteArray(), StandardCharsets.UTF_8);
        }
    }

    private static Failure responseFailure(int status, String text) {
        String reason = "Home node returned HTTP " + status;
        try { reason = new JSONObject(text).optString("error", reason); }
        catch (JSONException ignored) { }
        return new Failure(status, reason);
    }

    private boolean failedRoute(Connection connection, IOException error) {
        if (error instanceof Failure) return false;
        if (connection.proxy != null) {
            webRtc.failed(connection.proxy);
            return true;
        }
        PinnedRoute local = preferredLan(learnedRelay);
        if (local == null) return false;
        if (connection.http.getURL().toExternalForm().startsWith(local.home)) {
            retryLan = routeTime() + LAN_RETRY_DELAY;
            return !localOnly;
        }
        retryLan = 0;
        return true;
    }

    private int responseCode(Connection route) throws IOException {
        HttpURLConnection connection = route.http;
        int status = connection.getResponseCode();
        if (status < 200 || status >= 300 || pinned == null || localOnly || token.isEmpty()) return status;
        observeLan(route);
        if (lan != null || learnedRelay != null) return status;
        String advertised = connection.getHeaderField("Mocon-Relay");
        String fingerprint = connection.getHeaderField("Mocon-Relay-Pin");
        if (advertised == null || advertised.length() > 1024 || fingerprint == null) return status;
        try {
            String endpoint = normalizedHome(advertised);
            if (endpoint.equals(home) || !"/".equals(new URI(endpoint).getRawPath())) return status;
            PinnedServer relayPin = readPin(endpoint, fingerprint);
            synchronized (PAIRING_LOCK) {
                if (learnedRelay == null) {
                    learnedRelay = new PinnedRoute(endpoint, relayPin);
                    saveRouteHints();
                }
            }
        } catch (Exception error) {
            android.util.Log.w("Mocon", "Could not store the optional relay route.");
        }
        return status;
    }

    private void observeLan(Connection route) {
        PinnedRoute relay = learnedRelay;
        if (relay == null && lan == null) return;
        String remote = relay == null ? home : relay.home;
        if (!route.http.getURL().toExternalForm().startsWith(remote)) return;
        String advertised = route.http.getHeaderField("Mocon-Lan");
        String fingerprint = route.http.getHeaderField("Mocon-Lan-Pin");
        if (advertised == null || advertised.length() > 1024 || fingerprint == null) return;
        try {
            String address = normalizedHome(advertised);
            URI uri = new URI(address);
            if (address.equals(remote) || !"/".equals(uri.getRawPath()) || uri.getPort() == 0
                || !privateIpv4(uri.getHost())) return;
            PinnedServer pin = readPin(address, fingerprint);
            if (pin == null) return;
            synchronized (PAIRING_LOCK) {
                if (route.started < lastLanResponse) return;
                lastLanResponse = route.started;
                PinnedRoute local = preferredLan(learnedRelay);
                if (local != null && local.home.equals(address) && local.pin.hex().equals(pin.hex())) return;
                learnedLan = new PinnedRoute(address, pin);
                retryLan = 0;
                saveRouteHints();
            }
        } catch (Exception error) {
            android.util.Log.w("Mocon", "Could not store the optional local route.");
        }
    }

    private void saveRouteHints() throws Exception {
        if (pairingContext != null && savedPairing.equals(settings(pairingContext).getString("pairing", null))) {
            save(pairingContext, false);
        }
    }

    private PinnedRoute discoverLan() throws InterruptedException {
        PinnedRoute local = preferredLan(learnedRelay);
        if (local == null && pinned != null && privateIpv4(URI.create(home).getHost())) {
            local = new PinnedRoute(home, pinned);
        }
        PinnedServer identity = local == null ? null : local.pin;
        Context context;
        long started = routeTime();
        synchronized (PAIRING_LOCK) {
            context = pairingContext;
            if (context == null || identity == null || started < nextLanSearch) return null;
            nextLanSearch = started + LAN_RETRY_DELAY;
        }
        String address = resolveLan(context, "mocon-" + identity.hex().substring(0, 32));
        if (address == null) return null;
        try {
            Connection probe = open(address, identity, null, "capabilities", "application/json",
                                    900, 1500, -1, null, null, "GET", null, null);
            try {
                if (probe.http.getResponseCode() != 200) return null;
            } finally { probe.http.disconnect(); }
        } catch (Exception error) { return null; }
        PinnedRoute recovered = new PinnedRoute(address, identity);
        synchronized (PAIRING_LOCK) {
            if (started < lastLanResponse) return preferredLan(learnedRelay);
            learnedLan = recovered;
            lastLanResponse = started;
            retryLan = 0;
            try { saveRouteHints(); }
            catch (Exception error) { android.util.Log.w("Mocon", "Could not store the discovered local route."); }
        }
        return recovered;
    }

    private static String resolveLan(Context context, String instance) throws InterruptedException {
        NsdManager manager = context.getSystemService(NsdManager.class);
        if (manager == null) return null;
        CountDownLatch completed = new CountDownLatch(1);
        AtomicBoolean resolving = new AtomicBoolean();
        AtomicReference<String> address = new AtomicReference<>();
        NsdManager.DiscoveryListener listener = new NsdManager.DiscoveryListener() {
            @Override public void onDiscoveryStarted(String serviceType) { }
            @Override public void onDiscoveryStopped(String serviceType) { completed.countDown(); }
            @Override public void onStartDiscoveryFailed(String serviceType, int error) { completed.countDown(); }
            @Override public void onStopDiscoveryFailed(String serviceType, int error) { completed.countDown(); }
            @Override public void onServiceLost(NsdServiceInfo service) { }
            @Override public void onServiceFound(NsdServiceInfo service) {
                if (!instance.equalsIgnoreCase(service.getServiceName()) || !resolving.compareAndSet(false, true)) return;
                try {
                    manager.resolveService(service, new NsdManager.ResolveListener() {
                        @Override public void onResolveFailed(NsdServiceInfo ignored, int error) { completed.countDown(); }
                        @Override public void onServiceResolved(NsdServiceInfo resolved) {
                            Inet4Address ipv4 = firstPrivateIpv4(resolved);
                            if (ipv4 != null && resolved.getPort() > 0) {
                                address.set("https://" + ipv4.getHostAddress() + ":" + resolved.getPort() + "/");
                            }
                            completed.countDown();
                        }
                    });
                } catch (RuntimeException unavailable) { completed.countDown(); }
            }
        };
        try {
            manager.discoverServices("_mocon._tcp.", NsdManager.PROTOCOL_DNS_SD, listener);
        } catch (RuntimeException unavailable) { return null; }
        try {
            completed.await(3, TimeUnit.SECONDS);
            return address.get();
        } finally {
            try { manager.stopServiceDiscovery(listener); }
            catch (RuntimeException alreadyStopped) { }
        }
    }

    private static boolean privateIpv4(String host) {
        if (host == null) return false;
        String[] octets = host.split("\\.", -1);
        if (octets.length != 4) return false;
        int[] address = new int[4];
        for (int i = 0; i < address.length; i++) {
            if (!octets[i].matches("[0-9]{1,3}")) return false;
            address[i] = Integer.parseInt(octets[i]);
            if (address[i] > 255) return false;
        }
        return address[0] == 10
            || (address[0] == 172 && address[1] >= 16 && address[1] <= 31)
            || (address[0] == 192 && address[1] == 168)
            || (address[0] == 169 && address[1] == 254);
    }

    static final class Failure extends IOException {
        final int status;
        Failure(int status, String message) { super(message); this.status = status; }
    }

    private static String hex(byte[] bytes) {
        StringBuilder value = new StringBuilder(bytes.length * 2);
        for (byte octet : bytes) {
            value.append(Character.forDigit((octet & 0xff) >>> 4, 16));
            value.append(Character.forDigit(octet & 0xf, 16));
        }
        return value.toString();
    }

    private static final class PinnedServer implements X509TrustManager {
        private final byte[] fingerprint;
        private SSLSocketFactory socketFactory;
        volatile byte[] certificate;
        PinnedServer(byte[] fingerprint) { this.fingerprint = fingerprint; }

        synchronized SSLSocketFactory sockets() throws GeneralSecurityException {
            if (socketFactory == null) {
                // A stable factory lets Android reuse TLS connections to this pinned endpoint.
                SSLContext tls = SSLContext.getInstance("TLS");
                tls.init(null, new TrustManager[]{this}, null);
                socketFactory = tls.getSocketFactory();
            }
            return socketFactory;
        }

        String hex() {
            return EdgeClient.hex(fingerprint);
        }

        @Override public void checkServerTrusted(X509Certificate[] chain, String authType)
            throws CertificateException {
            if (chain == null || chain.length == 0) throw new CertificateException("No home-node certificate.");
            chain[0].checkValidity();
            byte[] encoded = chain[0].getEncoded();
            try {
                if (!MessageDigest.isEqual(fingerprint, MessageDigest.getInstance("SHA-256").digest(encoded))) {
                    throw new CertificateException("The home node does not match this invitation.");
                }
            } catch (java.security.NoSuchAlgorithmException error) { throw new CertificateException(error); }
            certificate = encoded;
        }
        @Override public void checkClientTrusted(X509Certificate[] chain, String authType) throws CertificateException {
            throw new CertificateException("Client certificates are not expected.");
        }
        @Override public X509Certificate[] getAcceptedIssuers() { return new X509Certificate[0]; }
    }

    private static final String KEY_ALIAS = "mocon-pairing";
    private static final Object PAIRING_LOCK = new Object();

    private static android.content.SharedPreferences settings(Context context) {
        return context.getSharedPreferences("mocon", Context.MODE_PRIVATE);
    }

    static boolean hasSavedPairing(Context context) {
        android.content.SharedPreferences prefs = settings(context);
        return prefs.contains("pairing") && prefs.contains("iv");
    }

    static boolean personalSelected(Context context, boolean legacySelection) {
        return settings(context).getBoolean("personal_selected", legacySelection);
    }

    static void selectWorkspace(Context context, boolean personal) {
        settings(context).edit().putBoolean("personal_selected", personal).apply();
    }

    private static SecretKey storageKey() throws Exception {
        KeyStore store = KeyStore.getInstance("AndroidKeyStore");
        store.load(null);
        SecretKey key = (SecretKey) store.getKey(KEY_ALIAS, null);
        if (key != null) return key;
        KeyGenerator generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
        generator.init(new KeyGenParameterSpec.Builder(KEY_ALIAS,
            KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build());
        return generator.generateKey();
    }

    void save(Context context, boolean selectPairing) throws Exception {
        synchronized (PAIRING_LOCK) {
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.ENCRYPT_MODE, storageKey());
            JSONObject fields = routes().put("device", deviceId).put("token", token);
            if (learnedRelay == null && pinned != null && pinned.certificate != null) {
                fields.put("certificate", Base64.encodeToString(pinned.certificate, Base64.NO_WRAP));
            }
            byte[] data = fields.toString().getBytes(StandardCharsets.UTF_8);
            String encrypted = Base64.encodeToString(cipher.doFinal(data), Base64.NO_WRAP);
            android.content.SharedPreferences.Editor editor = settings(context).edit()
                .putString("pairing", encrypted)
                .putString("iv", Base64.encodeToString(cipher.getIV(), Base64.NO_WRAP));
            if (selectPairing) editor.putBoolean("personal_selected", false);
            if (!editor.commit()) throw new IOException("Could not save the device pairing.");
            pairingContext = context.getApplicationContext();
            savedPairing = encrypted;
        }
    }

    static EdgeClient restore(Context context) throws Exception {
        String pairing;
        String iv;
        synchronized (PAIRING_LOCK) {
            android.content.SharedPreferences settings = settings(context);
            pairing = settings.getString("pairing", null);
            iv = settings.getString("iv", null);
        }
        if (pairing == null || iv == null) return null;
        Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
        cipher.init(Cipher.DECRYPT_MODE, storageKey(), new GCMParameterSpec(128, Base64.decode(iv, Base64.NO_WRAP)));
        JSONObject saved = new JSONObject(new String(cipher.doFinal(Base64.decode(pairing, Base64.NO_WRAP)), StandardCharsets.UTF_8));
        String home = normalizedHome(saved.getString("home"));
        PinnedServer pinned = readPin(home, saved.optString("pin", null));
        if (pinned == null && saved.has("certificate")) {
            byte[] certificate = Base64.decode(saved.getString("certificate"), Base64.NO_WRAP);
            pinned = new PinnedServer(MessageDigest.getInstance("SHA-256").digest(certificate));
            pinned.certificate = certificate;
        }
        String lan = saved.has("lan") ? normalizedHome(saved.getString("lan")) : null;
        PinnedServer lanPinned = readPin(lan, saved.optString("lan_pin", null));
        if ((lan == null) != (lanPinned == null) || (lan != null && (pinned == null || lan.equals(home)))) {
            throw new IOException("Saved connection paths are incomplete.");
        }
        EdgeClient edge = new EdgeClient(home, saved.getString("device"), saved.getString("token"),
            pinned, lan, lanPinned, saved.optBoolean("local_only"));
        edge.pairingContext = context.getApplicationContext();
        edge.savedPairing = pairing;
        return edge;
    }

    static void forget(Context context) {
        synchronized (PAIRING_LOCK) {
            settings(context).edit().remove("pairing").remove("iv").apply();
        }
    }
}
