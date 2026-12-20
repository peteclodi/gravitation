import { describe, expect, it } from 'vitest';
import {
  DetectedDevice,
  detectUserDevice,
  DownloadPlatform,
  formatBuildDate,
  formatBytes,
  parseDownloadsManifest,
  recommendedPlatformForDevice,
} from './downloads.model';

const VALID_SHA = 'a'.repeat(64);

const VALID_MANIFEST = {
  schemaVersion: 1,
  appVersion: '2.0.0',
  commitSha: '0275f4b123456789',
  shortSha: '0275f4b',
  builtAt: '2026-12-20T14:30:00.000Z',
  runId: '50635571320',
  runUrl: 'https://github.com/peteclodi/gravitation-releases/releases/tag/latest',
  artifacts: [
    {
      id: 'windows-msi',
      platform: 'windows',
      format: 'msi',
      label: 'Windows Installer (.msi)',
      filename: 'Gravitation-Windows-x86_64.msi',
      url: 'https://github.com/peteclodi/gravitation-releases/releases/download/latest/Gravitation-Windows-x86_64.msi',
      arch: 'x86_64',
      contentType: 'application/x-msi',
      sizeBytes: 18_874_368,
      sha256: VALID_SHA,
      recommended: true,
    },
    {
      id: 'fire-android-apk',
      platform: 'fire-android',
      format: 'apk',
      label: 'Native Android / Fire HD 10 APK',
      filename: 'gravitation-fire-hd10-chromebook-native.apk',
      url: '/downloads/files/gravitation-fire-hd10-chromebook-native.apk',
      arch: 'arm64-v8a / armeabi-v7a / x86_64',
      contentType: 'application/vnd.android.package-archive',
      sizeBytes: 35_144_891,
      sha256: VALID_SHA,
      recommended: true,
    },
  ],
};

describe('downloads.model', () => {
  it('detects target devices accurately from user agents', () => {
    expect(detectUserDevice('Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36')).toBe(
      DetectedDevice.Windows,
    );
    expect(
      detectUserDevice('Mozilla/5.0 (Linux; Android 11; KFRAPWI) AppleWebKit/537.36 Silk/120.2'),
    ).toBe(DetectedDevice.FireTablet);
    expect(detectUserDevice('Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36')).toBe(
      DetectedDevice.Android,
    );
    expect(detectUserDevice('Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) AppleWebKit/537.36')).toBe(
      DetectedDevice.ChromeOs,
    );
    expect(detectUserDevice('Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36')).toBe(
      DetectedDevice.Linux,
    );
    expect(detectUserDevice('Mozilla/5.0 (iPad; CPU OS 17_4 like Mac OS X)')).toBe(
      DetectedDevice.Apple,
    );

    expect(recommendedPlatformForDevice(DetectedDevice.Windows)).toBe(DownloadPlatform.Windows);
    expect(recommendedPlatformForDevice(DetectedDevice.FireTablet)).toBe(
      DownloadPlatform.FireAndroid,
    );
    expect(recommendedPlatformForDevice(DetectedDevice.Android)).toBe(DownloadPlatform.FireAndroid);
    expect(recommendedPlatformForDevice(DetectedDevice.ChromeOs)).toBe(
      DownloadPlatform.ChromebookLinux,
    );
    expect(recommendedPlatformForDevice(DetectedDevice.Apple)).toBe(DownloadPlatform.WebPwa);
  });

  it('formats byte sizes cleanly', () => {
    expect(formatBytes(0)).toBe('—');
    expect(formatBytes(512)).toBe('512 B');
    expect(formatBytes(2048)).toBe('2 KB');
    expect(formatBytes(18 * 1024 * 1024)).toBe('18.0 MB');
  });

  it('formats build timestamps with date and time', () => {
    const formatted = formatBuildDate('2026-12-20T15:36:44.397Z');
    expect(formatted).toContain('2026');
    expect(formatted).toContain(':');
    expect(formatBuildDate('not-a-date')).toBe('Latest build');
  });

  it('parses valid manifests and rejects untrusted URLs or path traversal', () => {
    const parsed = parseDownloadsManifest(VALID_MANIFEST);
    expect(parsed).not.toBeNull();
    expect(parsed?.artifacts).toHaveLength(2);
    expect(parsed?.runUrl).toBe(
      'https://github.com/peteclodi/gravitation-releases/releases/tag/latest',
    );

    const maliciousUrl = {
      ...VALID_MANIFEST,
      artifacts: [
        {
          ...VALID_MANIFEST.artifacts[0],
          url: 'javascript:alert(1)',
        },
      ],
    };
    expect(parseDownloadsManifest(maliciousUrl)).toBeNull();

    const traversal = {
      ...VALID_MANIFEST,
      artifacts: [
        {
          ...VALID_MANIFEST.artifacts[0],
          filename: '../evil.exe',
        },
      ],
    };
    expect(parseDownloadsManifest(traversal)).toBeNull();

    const badRunUrl = {
      ...VALID_MANIFEST,
      runUrl: 'https://evil.example/actions/runs/1',
    };
    expect(parseDownloadsManifest(badRunUrl)?.runUrl).toBeNull();

    expect(parseDownloadsManifest({ schemaVersion: 2 })).toBeNull();
  });
});
