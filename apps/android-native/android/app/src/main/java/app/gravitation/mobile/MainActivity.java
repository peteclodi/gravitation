package app.gravitation.mobile;

import android.app.NativeActivity;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.Settings;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.Locale;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicLong;

/**
 * Thin zero-WebView NativeActivity host for the pure-Rust wgpu/egui Gravitation engine.
 * Includes a pure Android-SDK SHA-256-verified sideload auto-updater communicating
 * with Rust via private app-internal files (update_cmd.txt / update_status.json).
 */
public class MainActivity extends NativeActivity {
    private static final String CLOUD_MANIFEST_URL =
        "https://gravitation-8f550-downloads.web.app/manifest.json";
    private static final String ALLOWED_DOWNLOAD_PREFIX =
        "https://github.com/peteclodi/gravitation-releases/releases/download/";
    private static final long MAX_UPDATE_BYTES = 150L * 1024L * 1024L;
    private static final String CMD_FILE_NAME = "update_cmd.txt";
    private static final String STATUS_FILE_NAME = "update_status.json";

    static {
        System.loadLibrary("gravitation_android");
    }

    private ScheduledExecutorService poller;
    private ExecutorService worker;
    private final AtomicBoolean busy = new AtomicBoolean(false);
    private final AtomicLong statusSeq = new AtomicLong(0L);
    private volatile boolean launchedAutoCheck = false;
    private volatile String availableVersion = "";
    private volatile String availableUrl = "";
    private volatile String availableSha256 = "";
    private volatile long availableSizeBytes = 0L;
    private volatile String localVersion = "2.0.0";
    private volatile String localSha = "";
    private volatile String localRunId = "";

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        applyImmersiveFullscreen();
        worker = Executors.newSingleThreadExecutor();
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (poller == null || poller.isShutdown()) {
            poller = Executors.newSingleThreadScheduledExecutor();
            poller.scheduleWithFixedDelay(this::pollCommandFile, 250L, 300L, TimeUnit.MILLISECONDS);
            if (!launchedAutoCheck) {
                launchedAutoCheck = true;
                poller.schedule(() -> triggerCheckAsync(localVersion, localSha, localRunId), 2000L, TimeUnit.MILLISECONDS);
            }
        }
    }

    @Override
    protected void onPause() {
        if (poller != null) {
            poller.shutdownNow();
            poller = null;
        }
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        if (poller != null) {
            poller.shutdownNow();
            poller = null;
        }
        if (worker != null) {
            worker.shutdownNow();
            worker = null;
        }
        super.onDestroy();
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) {
            applyImmersiveFullscreen();
        }
    }

    private void pollCommandFile() {
        File cmdFile = new File(getFilesDir(), CMD_FILE_NAME);
        if (!cmdFile.isFile()) {
            return;
        }
        String content = readFileUtf8(cmdFile);
        // Consume immediately so we execute each command once.
        //noinspection ResultOfMethodCallIgnored
        cmdFile.delete();
        if (content == null || content.trim().isEmpty()) {
            return;
        }
        String[] parts = content.trim().split("\\|", -1);
        String action = parts.length > 0 ? parts[0] : "";
        if (parts.length > 1 && !parts[1].isEmpty()) {
            localVersion = parts[1];
        }
        if (parts.length > 2) {
            localSha = parts[2];
        }
        if (parts.length > 3) {
            localRunId = parts[3];
        }
        if ("check".equals(action)) {
            triggerCheckAsync(localVersion, localSha, localRunId);
        } else if ("install".equals(action)) {
            triggerInstallAsync();
        }
    }

    private void triggerCheckAsync(String curVer, String curSha, String curRunId) {
        if (worker == null || worker.isShutdown() || !busy.compareAndSet(false, true)) {
            return;
        }
        worker.submit(() -> {
            try {
                writeStatus("checking", "", "", "", 0.0, "");
                String url = CLOUD_MANIFEST_URL + "?t=" + (System.currentTimeMillis() / 1000L);
                String body = httpGetString(url);
                JSONObject manifest = new JSONObject(body);
                if (manifest.optInt("schemaVersion", 0) != 1) {
                    writeStatus("error", "", "", "", 0.0, "Unsupported manifest schema");
                    return;
                }
                String remoteVer = manifest.optString("appVersion", "");
                String remoteSha = manifest.optString("commitSha", "");
                String shortSha = manifest.optString("shortSha", "");
                String remoteRunId = manifest.optString("runId", "");
                if (!isNewerRelease(curVer, curSha, curRunId, remoteVer, remoteSha, remoteRunId)) {
                    writeStatus("upToDate", "", "", "", 0.0, "App is up to date");
                    return;
                }
                JSONArray artifacts = manifest.optJSONArray("artifacts");
                JSONObject apk = null;
                if (artifacts != null) {
                    for (int i = 0; i < artifacts.length(); i++) {
                        JSONObject item = artifacts.optJSONObject(i);
                        if (item != null && "fire-android-apk".equals(item.optString("id"))) {
                            apk = item;
                            break;
                        }
                    }
                }
                if (apk == null) {
                    writeStatus("error", "", "", "", 0.0, "No Android APK listed in manifest");
                    return;
                }
                String dlUrl = apk.optString("url", "");
                String sha256 = apk.optString("sha256", "").toLowerCase(Locale.US);
                long sizeBytes = apk.optLong("sizeBytes", 0L);
                if (!dlUrl.startsWith(ALLOWED_DOWNLOAD_PREFIX)
                    || !isValidSha256Hex(sha256)
                    || sizeBytes <= 0L
                    || sizeBytes > MAX_UPDATE_BYTES) {
                    writeStatus("error", "", "", "", 0.0, "APK metadata failed security checks");
                    return;
                }
                availableVersion = remoteVer;
                availableUrl = dlUrl;
                availableSha256 = sha256;
                availableSizeBytes = sizeBytes;
                String sizeLabel = formatBytes(sizeBytes);
                writeStatus(
                    "available",
                    remoteVer,
                    shortSha,
                    sizeLabel,
                    0.0,
                    "Update v" + remoteVer + " (" + shortSha + ") ready"
                );
            } catch (Exception err) {
                writeStatus("error", "", "", "", 0.0, "Update check failed: " + err.getMessage());
            } finally {
                busy.set(false);
            }
        });
    }

    private void triggerInstallAsync() {
        if (availableUrl.isEmpty() || !isValidSha256Hex(availableSha256)) {
            return;
        }
        if (worker == null || worker.isShutdown() || !busy.compareAndSet(false, true)) {
            return;
        }
        worker.submit(() -> {
            File tmpFile = null;
            try {
                File updatesDir = new File(getFilesDir(), "updates");
                if (!updatesDir.exists() && !updatesDir.mkdirs()) {
                    writeStatus("error", availableVersion, "", "", 0.0, "Failed to create updates directory");
                    return;
                }
                tmpFile = new File(updatesDir, ApkUpdateProvider.UPDATE_APK_NAME + ".tmp");
                File finalFile = new File(updatesDir, ApkUpdateProvider.UPDATE_APK_NAME);
                String dirCanonical = updatesDir.getCanonicalPath() + File.separator;
                if (!tmpFile.getCanonicalPath().startsWith(dirCanonical)
                    || !finalFile.getCanonicalPath().startsWith(dirCanonical)) {
                    writeStatus("error", availableVersion, "", "", 0.0, "Unsafe update path rejected");
                    return;
                }

                writeStatus("downloading", availableVersion, "", "", 0.0, "");
                HttpURLConnection conn = openValidatedDownloadConnection(availableUrl);
                try {
                    int code = conn.getResponseCode();
                    if (code < 200 || code >= 300) {
                        writeStatus("error", availableVersion, "", "", 0.0, "Download HTTP " + code);
                        return;
                    }
                    MessageDigest digest = MessageDigest.getInstance("SHA-256");
                    long downloaded = 0L;
                    int lastPct = 0;
                    byte[] buf = new byte[64 * 1024];
                    try (InputStream in = conn.getInputStream();
                         FileOutputStream out = new FileOutputStream(tmpFile)) {
                        int n;
                        while ((n = in.read(buf)) != -1) {
                            downloaded += n;
                            if (downloaded > MAX_UPDATE_BYTES) {
                                throw new SecurityException("APK exceeded maximum size limit");
                            }
                            digest.update(buf, 0, n);
                            out.write(buf, 0, n);
                            double frac = Math.min(1.0, (double) downloaded / Math.max(1L, availableSizeBytes));
                            int pct = (int) Math.round(frac * 100.0);
                            if (pct >= lastPct + 3 || pct == 100) {
                                lastPct = pct;
                                writeStatus("downloading", availableVersion, "", "", frac, "");
                            }
                        }
                        out.flush();
                    }

                    String computedSha = bytesToHex(digest.digest());
                    if (!computedSha.equalsIgnoreCase(availableSha256)) {
                        //noinspection ResultOfMethodCallIgnored
                        tmpFile.delete();
                        writeStatus("error", availableVersion, "", "", 0.0, "SHA-256 mismatch — update deleted");
                        return;
                    }
                } finally {
                    conn.disconnect();
                }
                if (finalFile.exists()) {
                    //noinspection ResultOfMethodCallIgnored
                    finalFile.delete();
                }
                if (!tmpFile.renameTo(finalFile)) {
                    writeStatus("error", availableVersion, "", "", 0.0, "Failed to finalize APK");
                    return;
                }

                writeStatus("installing", availableVersion, "", "", 1.0, "Opening installer…");
                runOnUiThread(this::launchApkInstaller);
            } catch (Exception err) {
                if (tmpFile != null && tmpFile.exists()) {
                    //noinspection ResultOfMethodCallIgnored
                    tmpFile.delete();
                }
                writeStatus("error", availableVersion, "", "", 0.0, "Update failed: " + err.getMessage());
            } finally {
                busy.set(false);
            }
        });
    }

    private void launchApkInstaller() {
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O
                && !getPackageManager().canRequestPackageInstalls()) {
                Intent permIntent = new Intent(
                    Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                    Uri.parse("package:" + getPackageName())
                );
                permIntent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                startActivity(permIntent);
                writeStatus(
                    "available",
                    availableVersion,
                    "",
                    formatBytes(availableSizeBytes),
                    0.0,
                    "Allow 'Install unknown apps', then tap Update again"
                );
                return;
            }
            Uri apkUri = Uri.parse(
                "content://" + ApkUpdateProvider.AUTHORITY + "/" + ApkUpdateProvider.UPDATE_APK_NAME
            );
            Intent installIntent = new Intent(Intent.ACTION_VIEW);
            installIntent.setDataAndType(apkUri, ApkUpdateProvider.APK_MIME_TYPE);
            installIntent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_ACTIVITY_NEW_TASK);
            startActivity(installIntent);
        } catch (Exception err) {
            writeStatus("error", availableVersion, "", "", 0.0, "Installer error: " + err.getMessage());
        }
    }

    private void writeStatus(
        String phase,
        String version,
        String shortSha,
        String sizeLabel,
        double progress,
        String message
    ) {
        try {
            JSONObject obj = new JSONObject();
            obj.put("seq", statusSeq.incrementAndGet());
            obj.put("phase", phase);
            obj.put("version", version);
            obj.put("shortSha", shortSha);
            obj.put("sizeLabel", sizeLabel);
            obj.put("progress", progress);
            obj.put("message", message);
            File tmp = new File(getFilesDir(), STATUS_FILE_NAME + ".tmp");
            File dst = new File(getFilesDir(), STATUS_FILE_NAME);
            try (FileOutputStream out = new FileOutputStream(tmp)) {
                out.write(obj.toString().getBytes(StandardCharsets.UTF_8));
                out.flush();
            }
            if (dst.exists()) {
                //noinspection ResultOfMethodCallIgnored
                dst.delete();
            }
            //noinspection ResultOfMethodCallIgnored
            tmp.renameTo(dst);
        } catch (Exception ignored) {
            // Best-effort status reporting inside app sandbox.
        }
    }

    private static HttpURLConnection openValidatedDownloadConnection(String initialUrl) throws Exception {
        URL currentUrl = new URL(initialUrl);
        UpdateHttpPolicy.validateAllowedHttpsUrl(currentUrl);
        for (int hop = 0; hop <= UpdateHttpPolicy.MAX_REDIRECT_HOPS; hop++) {
            HttpURLConnection conn = (HttpURLConnection) currentUrl.openConnection();
            conn.setConnectTimeout(15_000);
            conn.setReadTimeout(60_000);
            conn.setInstanceFollowRedirects(false);
            int code = conn.getResponseCode();
            if (!UpdateHttpPolicy.isRedirectStatus(code)) {
                return conn;
            }
            String location = conn.getHeaderField("Location");
            conn.disconnect();
            currentUrl = UpdateHttpPolicy.resolveAndValidateRedirect(currentUrl, location, hop);
        }
        throw new SecurityException("Too many redirects (max " + UpdateHttpPolicy.MAX_REDIRECT_HOPS + ")");
    }

    private static String httpGetString(String urlString) throws Exception {
        HttpURLConnection conn = (HttpURLConnection) new URL(urlString).openConnection();
        conn.setConnectTimeout(10_000);
        conn.setReadTimeout(20_000);
        conn.setInstanceFollowRedirects(false);
        try {
            int code = conn.getResponseCode();
            if (code < 200 || code >= 300) {
                throw new IllegalStateException("HTTP " + code);
            }
            long contentLength = conn.getContentLengthLong();
            if (contentLength > UpdateHttpPolicy.MAX_MANIFEST_BYTES) {
                throw new SecurityException(
                    "Manifest content-length exceeded " + UpdateHttpPolicy.MAX_MANIFEST_BYTES + " bytes"
                );
            }
            try (InputStream in = conn.getInputStream()) {
                return UpdateHttpPolicy.readUtf8WithLimit(in, UpdateHttpPolicy.MAX_MANIFEST_BYTES);
            }
        } finally {
            conn.disconnect();
        }
    }

    private static String readFileUtf8(File file) {
        try (FileInputStream in = new FileInputStream(file);
             ByteArrayOutputStream out = new ByteArrayOutputStream()) {
            byte[] buf = new byte[4096];
            int n;
            while ((n = in.read(buf)) != -1) {
                out.write(buf, 0, n);
            }
            return out.toString("UTF-8");
        } catch (Exception err) {
            return null;
        }
    }

    private static boolean isNewerRelease(
        String localVer,
        String localCommit,
        String localRun,
        String remoteVer,
        String remoteCommit,
        String remoteRun
    ) {
        int[] lv = parseSemver(localVer);
        int[] rv = parseSemver(remoteVer);
        if (lv != null && rv != null) {
            for (int i = 0; i < 3; i++) {
                if (rv[i] > lv[i]) return true;
                if (rv[i] < lv[i]) return false;
            }
        }
        try {
            long lr = Long.parseLong(localRun.trim());
            long rr = Long.parseLong(remoteRun.trim());
            if (rr > lr) return true;
            if (rr < lr) return false;
        } catch (NumberFormatException ignored) {
            // Fall through to commit comparison.
        }
        if (localCommit != null && !localCommit.isEmpty()
            && !"dev".equalsIgnoreCase(localCommit)
            && !"unknown".equalsIgnoreCase(localCommit)
            && remoteCommit != null && !remoteCommit.isEmpty()) {
            return !remoteCommit.equalsIgnoreCase(localCommit);
        }
        return false;
    }

    private static int[] parseSemver(String raw) {
        if (raw == null) return null;
        String clean = raw.trim();
        if (clean.startsWith("v")) clean = clean.substring(1);
        String[] parts = clean.split("\\.");
        if (parts.length < 3) return null;
        try {
            return new int[] {
                Integer.parseInt(parts[0]),
                Integer.parseInt(parts[1]),
                Integer.parseInt(parts[2].split("-")[0])
            };
        } catch (NumberFormatException err) {
            return null;
        }
    }

    private static boolean isValidSha256Hex(String hash) {
        if (hash == null || hash.length() != 64) return false;
        for (int i = 0; i < hash.length(); i++) {
            char c = hash.charAt(i);
            boolean ok = (c >= '0' && c <= '9') || (c >= 'a' && c <= 'f') || (c >= 'A' && c <= 'F');
            if (!ok) return false;
        }
        return true;
    }

    private static String bytesToHex(byte[] bytes) {
        char[] hex = "0123456789abcdef".toCharArray();
        char[] out = new char[bytes.length * 2];
        for (int i = 0; i < bytes.length; i++) {
            int v = bytes[i] & 0xFF;
            out[i * 2] = hex[v >>> 4];
            out[i * 2 + 1] = hex[v & 0x0F];
        }
        return new String(out);
    }

    private static String formatBytes(long bytes) {
        if (bytes >= 1024L * 1024L) {
            return String.format(Locale.US, "%.1f MB", bytes / (1024.0 * 1024.0));
        }
        if (bytes >= 1024L) {
            return String.format(Locale.US, "%.0f KB", bytes / 1024.0);
        }
        return bytes + " B";
    }

    @SuppressWarnings("deprecation")
    private void applyImmersiveFullscreen() {
        View decor = getWindow().getDecorView();
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            WindowInsetsController controller = decor.getWindowInsetsController();
            if (controller != null) {
                controller.hide(WindowInsets.Type.statusBars() | WindowInsets.Type.navigationBars());
                controller.setSystemBarsBehavior(
                    WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                );
            }
        } else {
            decor.setSystemUiVisibility(
                View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                    | View.SYSTEM_UI_FLAG_FULLSCREEN
                    | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                    | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                    | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                    | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
            );
        }
    }
}
