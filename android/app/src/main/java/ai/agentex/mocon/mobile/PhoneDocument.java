package ai.agentex.mocon.mobile;

import android.content.ContentResolver;
import android.database.Cursor;
import android.net.Uri;
import android.provider.OpenableColumns;

import org.json.JSONObject;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.RandomAccessFile;
import java.security.MessageDigest;
import java.util.Locale;
import java.util.Set;
import java.util.UUID;
import java.util.function.Consumer;

final class PhoneDocument {
    private static final long FILENS_LIMIT = 256L * 1024 * 1024;
    private static final int CHUNK_LIMIT = 4 * 1024 * 1024;

    private final Uri uri;
    private final File cache;
    private final Set<String> formats;
    private final boolean library;
    private String name;
    private String digest;
    private long size;
    private volatile boolean cancelled;
    private volatile String sessionId;

    PhoneDocument(Uri uri, File cacheDir, Set<String> formats) {
        this(uri, cacheDir, formats, false);
    }

    PhoneDocument(Uri uri, File cacheDir, Set<String> formats, boolean library) {
        this.uri = uri;
        this.cache = new File(cacheDir, "document-upload-" + UUID.randomUUID() + ".tmp");
        this.formats = formats;
        this.library = library;
    }

    String cancel() {
        cancelled = true;
        cache.delete();
        return sessionId;
    }

    JSONObject send(ContentResolver resolver, EdgeClient edge, Consumer<String> progress) throws Exception {
        try {
            if (digest == null) prepare(resolver, progress);
            checkActive();
            JSONObject request = new JSONObject().put("name", name).put("size", size).put("sha256", digest);
            if (library) request.put("library", true);
            JSONObject session = edge.post("upload-sessions", request, null);
            sessionId = uploadId(session, "session_id");
            long offset = offset(session);
            int chunk = Math.min(CHUNK_LIMIT, session.getInt("chunk_limit"));
            if (chunk < 1) throw new IOException("Invalid upload chunk size.");
            String path = "upload-sessions/" + sessionId;
            if (offset < size) {
                byte[] bytes = new byte[(int) Math.min(chunk, size - offset)];
                try (RandomAccessFile input = new RandomAccessFile(cache, "r")) {
                    while (offset < size) {
                        checkActive();
                        progress.accept("Uploading " + name + " · " + (100 * offset / size) + "%");
                        int length = (int) Math.min(bytes.length, size - offset);
                        input.seek(offset);
                        input.readFully(bytes, 0, length);
                        long next;
                        try {
                            next = offset(edge.uploadChunk(path + "?offset=" + offset, bytes, length));
                        } catch (IOException interrupted) {
                            if (interrupted instanceof EdgeClient.Failure) {
                                int status = ((EdgeClient.Failure) interrupted).status;
                                if (status != 409 && status < 500) throw interrupted;
                            }
                            // ponytail: recover an accepted chunk once. Leave longer outages to the draft's Retry action.
                            checkActive();
                            next = offset(edge.get(path));
                            if (next <= offset) throw interrupted;
                        }
                        if (next <= offset) throw new IOException("Upload did not advance.");
                        offset = next;
                    }
                }
            }
            checkActive();
            progress.accept("Reading " + name + " on the home node…");
            JSONObject result = edge.finishUpload(path);
            if (!sessionId.equals(uploadId(result, "upload_id"))) throw new IOException("Unexpected upload ID.");
            cache.delete();
            return result;
        } finally {
            if (cancelled) cache.delete();
        }
    }

    private long offset(JSONObject session) throws Exception {
        long offset = session.getLong("offset");
        if (session.getLong("size") != size || !sessionId.equals(uploadId(session, "session_id"))
            || offset < 0 || offset > size) throw new IOException("Invalid document upload progress.");
        return offset;
    }

    private static String uploadId(JSONObject value, String field) throws Exception {
        String id = value.getString(field);
        if (!id.matches("[0-9a-f]{64}")) throw new IOException("Invalid document upload ID.");
        return id;
    }

    private void prepare(ContentResolver resolver, Consumer<String> progress) throws Exception {
        try (Cursor metadata = resolver.query(uri, new String[]{OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (metadata == null || !metadata.moveToFirst() || metadata.isNull(0)) throw new IOException("The selected file has no name.");
            name = metadata.getString(0);
        }
        int dot = name.lastIndexOf('.');
        if (dot < 1 || !formats.contains(name.substring(dot + 1).toLowerCase(Locale.ROOT))) {
            throw new IOException("The home node cannot read this document format.");
        }
        if (name.codePointCount(0, name.length()) > 256 || name.contains("/") || name.contains("\\")
            || name.codePoints().anyMatch(Character::isISOControl)) throw new IOException("Invalid document name.");
        progress.accept("Preparing " + name + "…");
        MessageDigest hash = MessageDigest.getInstance("SHA-256");
        size = 0;
        // ponytail: providers can stream without seeking. Keep one private copy until this upload is complete.
        try (InputStream input = resolver.openInputStream(uri); FileOutputStream output = new FileOutputStream(cache)) {
            if (input == null) throw new IOException("Could not open the selected document.");
            byte[] bytes = new byte[65536];
            int count;
            while ((count = input.read(bytes)) != -1) {
                checkActive();
                size += count;
                if (size > FILENS_LIMIT) throw new IOException("This document exceeds the filens limit of 256 MiB.");
                hash.update(bytes, 0, count);
                output.write(bytes, 0, count);
            }
            if (size == 0) throw new IOException("The selected document is empty.");
        } catch (Exception error) {
            cache.delete();
            throw error;
        }
        StringBuilder hex = new StringBuilder();
        for (byte value : hash.digest()) hex.append(String.format(Locale.ROOT, "%02x", value & 255));
        digest = hex.toString();
    }

    private void checkActive() throws IOException {
        if (cancelled || Thread.currentThread().isInterrupted()) throw new IOException("Upload cancelled.");
    }
}
