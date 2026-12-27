package app.gravitation.mobile;

import java.io.ByteArrayInputStream;
import java.net.URL;
import java.nio.charset.StandardCharsets;

/**
 * Standalone zero-dependency unit test runner for {@link UpdateHttpPolicy}.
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
                "http://objects.githubusercontent.com/downgrade.apk",
                0
            ),
            "githubusercontent http downgrade"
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
}
