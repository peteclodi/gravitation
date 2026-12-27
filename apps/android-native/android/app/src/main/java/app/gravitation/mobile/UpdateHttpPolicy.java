package app.gravitation.mobile;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.MalformedURLException;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashSet;
import java.util.Locale;
import java.util.Set;

/**
 * Pure-Java HTTP security policy helpers for the Android sideload updater.
 * Enforces HTTPS-only redirect allowlists, hop caps, and bounded manifest reads.
 */
final class UpdateHttpPolicy {
    static final int MAX_REDIRECT_HOPS = 5;
    static final int MAX_MANIFEST_BYTES = 256 * 1024;
    static final Set<String> ALLOWED_REDIRECT_HOSTS = Collections.unmodifiableSet(
        new HashSet<>(Arrays.asList("github.com", "objects.githubusercontent.com"))
    );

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
        if (hopIndex >= MAX_REDIRECT_HOPS) {
            throw new SecurityException("Too many redirects (max " + MAX_REDIRECT_HOPS + ")");
        }
        if (locationHeader == null || locationHeader.trim().isEmpty()) {
            throw new SecurityException("Redirect response missing Location header");
        }
        URL target = new URL(currentUrl, locationHeader.trim());
        validateAllowedHttpsUrl(target);
        return target;
    }

    static void validateAllowedHttpsUrl(URL url) throws SecurityException {
        String protocol = url.getProtocol();
        if (protocol == null || !"https".equalsIgnoreCase(protocol)) {
            throw new SecurityException("Blocked non-HTTPS redirect protocol: " + protocol);
        }
        if (url.getUserInfo() != null) {
            throw new SecurityException("Blocked URL containing userInfo");
        }
        String host = url.getHost();
        if (host == null || host.isEmpty()) {
            throw new SecurityException("Blocked redirect URL with empty host");
        }
        String normalizedHost = host.toLowerCase(Locale.US);
        if (!ALLOWED_REDIRECT_HOSTS.contains(normalizedHost)) {
            throw new SecurityException("Blocked redirect to untrusted host: " + normalizedHost);
        }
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
