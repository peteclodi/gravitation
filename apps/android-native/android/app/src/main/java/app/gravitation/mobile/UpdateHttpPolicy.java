package app.gravitation.mobile;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.MalformedURLException;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashSet;
import java.util.Locale;
import java.util.Set;

/**
 * Pure-Java HTTP security policy, download verification, and release comparison helpers
 * for the Android sideload updater.
 * Enforces HTTPS-only redirect allowlists, hop caps, bounded manifest reads, and fail-closed SHA-256 checks.
 */
final class UpdateHttpPolicy {
    static final int MAX_REDIRECT_HOPS = 5;
    static final int MAX_MANIFEST_BYTES = 256 * 1024;
    static final Set<String> ALLOWED_REDIRECT_HOSTS = Collections.unmodifiableSet(
        new HashSet<>(Arrays.asList(
            "github.com",
            "objects.githubusercontent.com",
            "release-assets.githubusercontent.com",
            "github-releases.githubusercontent.com"
        ))
    );

    @FunctionalInterface
    interface ProgressListener {
        void onProgress(double fraction);
    }

    private UpdateHttpPolicy() {}

    static boolean isRedirectStatus(int statusCode) {
        return statusCode == 301
            || statusCode == 302
            || statusCode == 303
            || statusCode == 307
            || statusCode == 308;
    }

    static URL resolveAndValidateRedirect(URL currentUrl, String locationHeader, int hopIndex)
        throws SecurityException, MalformedURLException {
        return resolveAndValidateRedirect(currentUrl, locationHeader, hopIndex, ALLOWED_REDIRECT_HOSTS, false);
    }

    static URL resolveAndValidateRedirect(
        URL currentUrl,
        String locationHeader,
        int hopIndex,
        Set<String> allowedHosts,
        boolean allowHttpLoopback
    ) throws SecurityException, MalformedURLException {
        if (hopIndex >= MAX_REDIRECT_HOPS) {
            throw new SecurityException("Too many redirects (max " + MAX_REDIRECT_HOPS + ")");
        }
        if (locationHeader == null || locationHeader.trim().isEmpty()) {
            throw new SecurityException("Redirect response missing Location header");
        }
        URL target = new URL(currentUrl, locationHeader.trim());
        validateAllowedHttpsUrl(target, allowedHosts, allowHttpLoopback);
        return target;
    }

    static void validateAllowedHttpsUrl(URL url) throws SecurityException {
        validateAllowedHttpsUrl(url, ALLOWED_REDIRECT_HOSTS, false);
    }

    static void validateAllowedHttpsUrl(URL url, Set<String> allowedHosts, boolean allowHttpLoopback)
        throws SecurityException {
        if (url.getUserInfo() != null) {
            throw new SecurityException("Blocked URL containing userInfo");
        }
        String host = url.getHost();
        if (host == null || host.isEmpty()) {
            throw new SecurityException("Blocked redirect URL with empty host");
        }
        String normalizedHost = host.toLowerCase(Locale.US);
        String protocol = url.getProtocol();
        if (allowHttpLoopback
            && "http".equalsIgnoreCase(protocol)
            && ("127.0.0.1".equals(normalizedHost) || "localhost".equals(normalizedHost))) {
            return;
        }
        if (protocol == null || !"https".equalsIgnoreCase(protocol)) {
            throw new SecurityException("Blocked non-HTTPS redirect protocol: " + protocol);
        }
        if (!allowedHosts.contains(normalizedHost)) {
            throw new SecurityException("Blocked redirect to untrusted host: " + normalizedHost);
        }
    }

    static HttpURLConnection openValidatedConnection(
        String initialUrl,
        Set<String> allowedHosts,
        boolean allowHttpLoopback
    ) throws Exception {
        URL currentUrl = new URL(initialUrl);
        validateAllowedHttpsUrl(currentUrl, allowedHosts, allowHttpLoopback);
        for (int hop = 0; hop <= MAX_REDIRECT_HOPS; hop++) {
            HttpURLConnection conn = (HttpURLConnection) currentUrl.openConnection();
            conn.setConnectTimeout(15_000);
            conn.setReadTimeout(60_000);
            conn.setInstanceFollowRedirects(false);
            int code = conn.getResponseCode();
            if (!isRedirectStatus(code)) {
                return conn;
            }
            String location = conn.getHeaderField("Location");
            conn.disconnect();
            currentUrl = resolveAndValidateRedirect(currentUrl, location, hop, allowedHosts, allowHttpLoopback);
        }
        throw new SecurityException("Too many redirects (max " + MAX_REDIRECT_HOPS + ")");
    }

    static long downloadAndVerifyFile(
        String initialUrl,
        File tmpFile,
        String expectedSha256,
        long expectedSizeBytes,
        long maxBytes,
        Set<String> allowedHosts,
        boolean allowHttpLoopback,
        ProgressListener listener
    ) throws Exception {
        if (!isValidSha256Hex(expectedSha256)) {
            throw new SecurityException("Expected SHA-256 hash is invalid");
        }
        if (expectedSizeBytes <= 0L || expectedSizeBytes > maxBytes) {
            throw new SecurityException("Expected update size is invalid");
        }
        HttpURLConnection conn = openValidatedConnection(initialUrl, allowedHosts, allowHttpLoopback);
        try {
            int code = conn.getResponseCode();
            if (code < 200 || code >= 300) {
                throw new IOException("Download HTTP " + code);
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
                    if (downloaded > maxBytes) {
                        throw new SecurityException("Download exceeded maximum size limit");
                    }
                    digest.update(buf, 0, n);
                    out.write(buf, 0, n);
                    double frac = Math.min(1.0, (double) downloaded / Math.max(1L, expectedSizeBytes));
                    int pct = (int) Math.round(frac * 100.0);
                    if (listener != null && (pct >= lastPct + 3 || pct == 100)) {
                        lastPct = pct;
                        listener.onProgress(frac);
                    }
                }
                out.flush();
            }

            String computedSha = bytesToHex(digest.digest());
            if (!computedSha.equalsIgnoreCase(expectedSha256)) {
                //noinspection ResultOfMethodCallIgnored
                tmpFile.delete();
                throw new SecurityException("SHA-256 mismatch — update deleted");
            }
            return downloaded;
        } catch (Exception err) {
            if (tmpFile.exists()) {
                //noinspection ResultOfMethodCallIgnored
                tmpFile.delete();
            }
            throw err;
        } finally {
            conn.disconnect();
        }
    }

    static boolean isNewerRelease(
        String localVer,
        String localCommit,
        String localRun,
        String localBuiltAt,
        String remoteVer,
        String remoteCommit,
        String remoteRun,
        String remoteBuiltAt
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
            long lr = Long.parseLong(localRun == null ? "" : localRun.trim());
            long rr = Long.parseLong(remoteRun == null ? "" : remoteRun.trim());
            if (rr > lr) return true;
            if (rr < lr) return false;
        } catch (NumberFormatException ignored) {
            // Fall through to builtAt comparison.
        }
        Integer builtOrd = compareIsoBuiltAt(localBuiltAt, remoteBuiltAt);
        if (builtOrd != null) {
            if (builtOrd > 0) return true;
            if (builtOrd < 0) return false;
        }
        if (localCommit != null && !localCommit.isEmpty()
            && !"dev".equalsIgnoreCase(localCommit)
            && !"unknown".equalsIgnoreCase(localCommit)
            && remoteCommit != null && !remoteCommit.isEmpty()
            && !"unknown".equalsIgnoreCase(remoteCommit)) {
            return !remoteCommit.equalsIgnoreCase(localCommit);
        }
        return false;
    }

    static Integer compareIsoBuiltAt(String localIso, String remoteIso) {
        String l = normalizeIsoPrefix(localIso);
        String r = normalizeIsoPrefix(remoteIso);
        if (l == null || r == null) {
            return null;
        }
        return r.compareTo(l);
    }

    private static String normalizeIsoPrefix(String iso) {
        if (iso == null) return null;
        String trimmed = iso.trim();
        if (trimmed.length() >= 19 && trimmed.charAt(10) == 'T') {
            return trimmed.substring(0, 19);
        }
        return null;
    }

    static int[] parseSemver(String raw) {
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

    static boolean isValidSha256Hex(String hash) {
        if (hash == null || hash.length() != 64) return false;
        for (int i = 0; i < hash.length(); i++) {
            char c = hash.charAt(i);
            boolean ok = (c >= '0' && c <= '9') || (c >= 'a' && c <= 'f') || (c >= 'A' && c <= 'F');
            if (!ok) return false;
        }
        return true;
    }

    static String bytesToHex(byte[] bytes) {
        char[] hex = "0123456789abcdef".toCharArray();
        char[] out = new char[bytes.length * 2];
        for (int i = 0; i < bytes.length; i++) {
            int v = bytes[i] & 0xFF;
            out[i * 2] = hex[v >>> 4];
            out[i * 2 + 1] = hex[v & 0x0F];
        }
        return new String(out);
    }

    static String readUtf8WithLimit(InputStream in, int maxBytes) throws IOException {
        if (maxBytes <= 0) {
            throw new IllegalArgumentException("maxBytes must be positive");
        }
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] buf = new byte[16 * 1024];
        int total = 0;
        int n;
        while ((n = in.read(buf)) != -1) {
            total += n;
            if (total > maxBytes) {
                throw new SecurityException("Response exceeded maximum byte limit of " + maxBytes);
            }
            out.write(buf, 0, n);
        }
        return new String(out.toByteArray(), StandardCharsets.UTF_8);
    }
}
