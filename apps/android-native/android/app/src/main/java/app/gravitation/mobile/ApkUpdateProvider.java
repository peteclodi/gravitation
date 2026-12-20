package app.gravitation.mobile;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;

import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;

/**
 * Minimal zero-dependency ContentProvider serving only the SHA-256-verified
 * in-app update APK from app-internal files/updates/ with strict canonical path checks.
 */
public class ApkUpdateProvider extends ContentProvider {
    public static final String AUTHORITY = "app.gravitation.mobile.apkprovider";
    public static final String UPDATE_APK_NAME = "gravitation-update.apk";
    public static final String APK_MIME_TYPE = "application/vnd.android.package-archive";

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        Context context = getContext();
        if (context == null || uri == null) {
            throw new FileNotFoundException("Provider context unavailable");
        }
        String lastSegment = uri.getLastPathSegment();
        if (!UPDATE_APK_NAME.equals(lastSegment)) {
            throw new FileNotFoundException("Disallowed APK path");
        }
        File updatesDir = new File(context.getFilesDir(), "updates");
        File apkFile = new File(updatesDir, UPDATE_APK_NAME);
        try {
            String dirCanonical = updatesDir.getCanonicalPath() + File.separator;
            String fileCanonical = apkFile.getCanonicalPath();
            if (!fileCanonical.startsWith(dirCanonical) || !apkFile.isFile()) {
                throw new FileNotFoundException("Update APK missing or outside updates directory");
            }
        } catch (IOException err) {
            throw new FileNotFoundException("Failed to verify APK path: " + err.getMessage());
        }
        return ParcelFileDescriptor.open(apkFile, ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override
    public String getType(Uri uri) {
        return APK_MIME_TYPE;
    }

    @Override
    public Cursor query(Uri uri, String[] projection, String selection, String[] selectionArgs, String sortOrder) {
        return null;
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        return null;
    }

    @Override
    public int delete(Uri uri, String selection, String[] selectionArgs) {
        return 0;
    }

    @Override
    public int update(Uri uri, ContentValues values, String selection, String[] selectionArgs) {
        return 0;
    }
}
