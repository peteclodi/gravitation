package app.gravitation.mobile;

import com.sun.net.httpserver.HttpExchange;
import com.sun.net.httpserver.HttpServer;

import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.IOException;
import java.io.OutputStream;
import java.net.InetSocketAddress;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.security.MessageDigest;
import java.util.Collections;
import java.util.HashSet;
import java.util.Set;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * Standalone zero-dependency unit and loopback HTTP integration test runner for {@link UpdateHttpPolicy}.
 * Compile and run with javac/java alongside UpdateHttpPolicy.java.
 */
public final class UpdateHttpPolicyTest {
    private static int passed = 0;

    public static void main(String[] args) throws Exception {
        testAllowsTrustedHttpsRedirects();
        testRejectsHttpDowngrade();
        testRejectsUntrustedHosts();
        testRejectsUserInfo();
        testRejectsTooManyHops();
        testRejectsMissingLocation();
        testReadsWithinByteLimit();
        testRejectsOversizedStream();
        testIsNewerReleaseMatrix();
        testLoopbackDownloadFollowsRedirectAndVerifiesSha256();
        testLoopbackDownloadDeletesTamperedFile();
        testLoopbackDownloadBlocksUntrustedRedirect();
        System.out.println("UpdateHttpPolicyTest: ALL " + passed + " tests passed.");
    }

    private static void testAllowsTrustedHttpsRedirects() throws Exception {
        URL origin = new URL("https://github.com/peteclodi/gravitation-releases/releases/download/latest/app.apk");
        URL target = UpdateHttpPolicy.resolveAndValidateRedirect(
            origin,
            "https://objects.githubusercontent.com/github-production-release-asset/app.apk",
            0
        );
        assertEquals("objects.githubusercontent.com", target.getHost(), "expected allowed githubusercontent host");

        URL releaseAssets = UpdateHttpPolicy.resolveAndValidateRedirect(
            origin,
            "https://release-assets.githubusercontent.com/github-production-release-asset/123/app.apk",
            0
        );
        assertEquals(
            "release-assets.githubusercontent.com",
            releaseAssets.getHost(),
            "expected allowed release-assets host"
        );

        URL ghReleases = UpdateHttpPolicy.resolveAndValidateRedirect(
            origin,
            "https://github-releases.githubusercontent.com/123/app.apk",
            0
        );
        assertEquals(
            "github-releases.githubusercontent.com",
            ghReleases.getHost(),
            "expected allowed github-releases host"
        );

        URL relTarget = UpdateHttpPolicy.resolveAndValidateRedirect(origin, "/other/path.apk", 4);
        assertEquals("github.com", relTarget.getHost(), "expected relative redirect on github.com");
        assertEquals("https", relTarget.getProtocol(), "expected https protocol");
        passed++;
    }

    private static void testRejectsHttpDowngrade() throws Exception {
        URL origin = new URL("https://github.com/peteclodi/gravitation-releases/releases/download/latest/app.apk");
        expectSecurityException(
            () -> UpdateHttpPolicy.resolveAndValidateRedirect(origin, "http://github.com/downgrade.apk", 0),
            "http downgrade"
        );
        expectSecurityException(
            () -> UpdateHttpPolicy.resolveAndValidateRedirect(
                origin,
                "http://release-assets.githubusercontent.com/downgrade.apk",
                0
            ),
            "release-assets http downgrade"
        );
        passed++;
    }

    private static void testRejectsUntrustedHosts() throws Exception {
        URL origin = new URL("https://github.com/peteclodi/gravitation-releases/releases/download/latest/app.apk");
        expectSecurityException(
            () -> UpdateHttpPolicy.resolveAndValidateRedirect(origin, "https://evil.example/app.apk", 0),
            "untrusted host"
        );
        expectSecurityException(
            () -> UpdateHttpPolicy.resolveAndValidateRedirect(origin, "https://github.com.evil.example/app.apk", 0),
            "subdomain spoof"
        );
        passed++;
    }

    private static void testRejectsUserInfo() throws Exception {
        URL origin = new URL("https://github.com/peteclodi/gravitation-releases/releases/download/latest/app.apk");
        expectSecurityException(
            () -> UpdateHttpPolicy.resolveAndValidateRedirect(origin, "https://github.com@evil.example/app.apk", 0),
            "userInfo host confusion"
        );
        passed++;
    }

    private static void testRejectsTooManyHops() throws Exception {
        URL origin = new URL("https://github.com/peteclodi/gravitation-releases/releases/download/latest/app.apk");
        expectSecurityException(
            () -> UpdateHttpPolicy.resolveAndValidateRedirect(
                origin,
                "https://objects.githubusercontent.com/app.apk",
                UpdateHttpPolicy.MAX_REDIRECT_HOPS
            ),
            "max redirect hops"
        );
        passed++;
    }

    private static void testRejectsMissingLocation() throws Exception {
        URL origin = new URL("https://github.com/peteclodi/gravitation-releases/releases/download/latest/app.apk");
        expectSecurityException(
            () -> UpdateHttpPolicy.resolveAndValidateRedirect(origin, "   ", 0),
            "blank location"
        );
        passed++;
    }

    private static void testReadsWithinByteLimit() throws Exception {
        String payload = "{\"schemaVersion\":1}";
        ByteArrayInputStream in = new ByteArrayInputStream(payload.getBytes(StandardCharsets.UTF_8));
        String out = UpdateHttpPolicy.readUtf8WithLimit(in, UpdateHttpPolicy.MAX_MANIFEST_BYTES);
        assertEquals(payload, out, "payload round-trip");
        passed++;
    }

    private static void testRejectsOversizedStream() throws Exception {
        byte[] oversized = new byte[UpdateHttpPolicy.MAX_MANIFEST_BYTES + 1];
        expectSecurityException(
            () -> UpdateHttpPolicy.readUtf8WithLimit(
                new ByteArrayInputStream(oversized),
                UpdateHttpPolicy.MAX_MANIFEST_BYTES
            ),
            "oversized manifest"
        );
        passed++;
    }

    private static void testIsNewerReleaseMatrix() {
        assertTrue(
            UpdateHttpPolicy.isNewerRelease(
                "2.0.41", "aaa", "10", "2026-12-27T17:00:00Z",
                "2.0.48", "bbb", "11", "2026-12-27T18:00:00Z"
            ),
            "newer semver"
        );
        assertTrue(
            !UpdateHttpPolicy.isNewerRelease(
                "2.0.48", "bbb", "11", "2026-12-27T18:00:00Z",
                "2.0.41", "aaa", "99", "2026-12-27T19:00:00Z"
            ),
            "older semver must not downgrade"
        );
        assertTrue(
            UpdateHttpPolicy.isNewerRelease(
                "2.0.48", "aaa", "10", "2026-12-27T17:00:00Z",
                "2.0.48", "aaa", "10", "2026-12-27T18:00:00Z"
            ),
            "newer builtAt wins tie"
        );
        assertTrue(
            !UpdateHttpPolicy.isNewerRelease(
                "2.0.48", "aaa", "10", "2026-12-27T18:00:00Z",
                "2.0.48", "bbb", "10", "2026-12-27T17:00:00Z"
            ),
            "older builtAt rejected"
        );
        assertTrue(
            !UpdateHttpPolicy.isNewerRelease(
                "2.0.48", "aaa", "10", "2026-12-27T18:00:00Z",
                "2.0.48", "aaa", "10", "2026-12-27T18:00:00Z"
            ),
            "identical build is up to date"
        );
        passed++;
    }

    private static void testLoopbackDownloadFollowsRedirectAndVerifiesSha256() throws Exception {
        byte[] payload = "gravitation-android-apk-test-bytes-".repeat(2048).getBytes(StandardCharsets.UTF_8);
        String expectedSha = sha256Hex(payload);
        HttpServer server = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
        int port = server.getAddress().getPort();
        server.createContext("/latest/app.apk", exchange -> {
            exchange.getResponseHeaders().add("Location", "/release-assets/app.apk");
            exchange.sendResponseHeaders(302, -1);
            exchange.close();
        });
        server.createContext("/release-assets/app.apk", exchange -> {
            exchange.getResponseHeaders().add("Content-Type", "application/vnd.android.package-archive");
            exchange.sendResponseHeaders(200, payload.length);
            try (OutputStream out = exchange.getResponseBody()) {
                out.write(payload);
            }
        });
        server.start();
        File tmp = File.createTempFile("gravitation-apk-ok-", ".tmp");
        AtomicInteger progressCalls = new AtomicInteger(0);
        try {
            Set<String> hosts = new HashSet<>(Collections.singletonList("127.0.0.1"));
            long bytes = UpdateHttpPolicy.downloadAndVerifyFile(
                "http://127.0.0.1:" + port + "/latest/app.apk",
                tmp,
                expectedSha,
                payload.length,
                10L * 1024L * 1024L,
                hosts,
                true,
                frac -> progressCalls.incrementAndGet()
            );
            assertEquals((long) payload.length, bytes, "downloaded byte count");
            assertTrue(progressCalls.get() > 0, "expected progress callback");
            assertEquals(expectedSha, sha256Hex(Files.readAllBytes(tmp.toPath())), "written file sha256");
            passed++;
        } finally {
            server.stop(0);
            //noinspection ResultOfMethodCallIgnored
            tmp.delete();
        }
    }

    private static void testLoopbackDownloadDeletesTamperedFile() throws Exception {
        byte[] payload = "tampered-apk-data".getBytes(StandardCharsets.UTF_8);
        String wrongSha = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        HttpServer server = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
        int port = server.getAddress().getPort();
        server.createContext("/bad.apk", exchange -> sendBytes(exchange, 200, payload));
        server.start();
        File tmp = File.createTempFile("gravitation-apk-bad-", ".tmp");
        try {
            expectSecurityException(
                () -> UpdateHttpPolicy.downloadAndVerifyFile(
                    "http://127.0.0.1:" + port + "/bad.apk",
                    tmp,
                    wrongSha,
                    payload.length,
                    10L * 1024L * 1024L,
                    Collections.singleton("127.0.0.1"),
                    true,
                    null
                ),
                "tampered apk sha256"
            );
            assertTrue(!tmp.exists(), "tampered temp apk must be deleted");
            passed++;
        } finally {
            server.stop(0);
            //noinspection ResultOfMethodCallIgnored
            tmp.delete();
        }
    }

    private static void testLoopbackDownloadBlocksUntrustedRedirect() throws Exception {
        HttpServer server = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
        int port = server.getAddress().getPort();
        server.createContext("/evil.apk", exchange -> {
            exchange.getResponseHeaders().add("Location", "https://evil.example/evil.apk");
            exchange.sendResponseHeaders(302, -1);
            exchange.close();
        });
        server.start();
        File tmp = new File(System.getProperty("java.io.tmpdir"), "gravitation-apk-evil-" + System.nanoTime() + ".tmp");
        String dummySha = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        try {
            expectSecurityException(
                () -> UpdateHttpPolicy.downloadAndVerifyFile(
                    "http://127.0.0.1:" + port + "/evil.apk",
                    tmp,
                    dummySha,
                    100L,
                    10L * 1024L * 1024L,
                    UpdateHttpPolicy.ALLOWED_REDIRECT_HOSTS,
                    true,
                    null
                ),
                "untrusted redirect host"
            );
            assertTrue(!tmp.exists(), "temp file must not remain after blocked redirect");
            passed++;
        } finally {
            server.stop(0);
            //noinspection ResultOfMethodCallIgnored
            tmp.delete();
        }
    }

    private static void sendBytes(HttpExchange exchange, int status, byte[] bytes) throws IOException {
        exchange.sendResponseHeaders(status, bytes.length);
        try (OutputStream out = exchange.getResponseBody()) {
            out.write(bytes);
        }
    }

    private static String sha256Hex(byte[] bytes) throws Exception {
        return UpdateHttpPolicy.bytesToHex(MessageDigest.getInstance("SHA-256").digest(bytes));
    }

    @FunctionalInterface
    private interface ThrowingRunnable {
        void run() throws Exception;
    }

    private static void expectSecurityException(ThrowingRunnable fn, String label) throws Exception {
        try {
            fn.run();
        } catch (SecurityException expected) {
            return;
        }
        throw new AssertionError("Expected SecurityException for " + label);
    }

    private static void assertEquals(Object expected, Object actual, String message) {
        if (expected == null ? actual != null : !expected.equals(actual)) {
            throw new AssertionError(message + ": expected=" + expected + " actual=" + actual);
        }
    }

    private static void assertTrue(boolean condition, String message) {
        if (!condition) {
            throw new AssertionError("Expected true: " + message);
        }
    }
}
