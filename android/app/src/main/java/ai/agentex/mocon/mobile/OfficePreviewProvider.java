package ai.agentex.mocon.mobile;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;

import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

public final class OfficePreviewProvider extends ContentProvider {
    private static final Pattern FILE = Pattern.compile("office-preview-[0-9-]+\\.(pdf|docx|xlsx|pptx)");

    static File create(Context context, String format) throws IOException {
        if (EdgeClient.documentMime(format) == null) throw new IOException("Unknown document type.");
        File directory = directory(context);
        if (!directory.isDirectory() && !directory.mkdir() && !directory.isDirectory()) {
            throw new IOException("Could not prepare the document preview.");
        }
        // ponytail: the viewer may keep reading after Mocon closes. Expire old copies on the next open.
        long expired = System.currentTimeMillis() - 24 * 60 * 60 * 1000L;
        File[] old = directory.listFiles((dir, name) -> FILE.matcher(name).matches());
        if (old != null) for (File file : old) if (file.lastModified() < expired) file.delete();
        return File.createTempFile("office-preview-", "." + format, directory);
    }

    static Uri uri(Context context, File file, String title) {
        return new Uri.Builder().scheme("content").authority(context.getPackageName() + ".office-preview")
            .appendPath(file.getName()).appendPath(title.replace('/', '_').replace('\\', '_').replaceAll("\\p{Cntrl}", "_")).build();
    }

    private static File directory(Context context) {
        return new File(context.getCacheDir(), "office-previews");
    }

    @Override public boolean onCreate() { return true; }

    private static Matcher ownFile(Uri uri) {
        List<String> parts = uri.getPathSegments();
        Matcher name = FILE.matcher(parts.size() == 2 ? parts.get(0) : "");
        if (!name.matches()) throw new IllegalArgumentException("Unknown preview file.");
        return name;
    }

    @Override public String getType(Uri uri) { return EdgeClient.documentMime(ownFile(uri).group(1)); }

    @Override public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        if (!"r".equals(mode)) throw new FileNotFoundException("Preview files are read-only.");
        return ParcelFileDescriptor.open(new File(directory(getContext()), ownFile(uri).group()),
            ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override public Cursor query(Uri uri, String[] projection, String selection, String[] args, String order) {
        File file = new File(directory(getContext()), ownFile(uri).group());
        if (projection == null) projection = new String[]{OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE};
        MatrixCursor cursor = new MatrixCursor(projection, 1);
        if (!file.isFile()) return cursor;
        MatrixCursor.RowBuilder row = cursor.newRow();
        for (String column : projection) {
            if (OpenableColumns.DISPLAY_NAME.equals(column)) row.add(uri.getLastPathSegment());
            else if (OpenableColumns.SIZE.equals(column)) row.add(file.length());
            else row.add(null);
        }
        return cursor;
    }

    @Override public Uri insert(Uri uri, ContentValues values) { throw new UnsupportedOperationException(); }
    @Override public int update(Uri uri, ContentValues values, String selection, String[] args) { throw new UnsupportedOperationException(); }
    @Override public int delete(Uri uri, String selection, String[] args) { throw new UnsupportedOperationException(); }
}
