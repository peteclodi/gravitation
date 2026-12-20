export enum DownloadPlatform {
  Windows = 'windows',
  FireAndroid = 'fire-android',
  ChromebookLinux = 'chromebook-linux',
  WebPwa = 'web-pwa',
}

export enum ArtifactFormat {
  Msi = 'msi',
  Exe = 'exe',
  Apk = 'apk',
  Deb = 'deb',
}

export enum DetectedDevice {
  Windows = 'windows',
  FireTablet = 'fire-tablet',
  Android = 'android',
  ChromeOs = 'chrome-os',
  Linux = 'linux',
  Apple = 'apple',
  Unknown = 'unknown',
}

export interface DownloadArtifact {
  readonly id: string;
  readonly platform: DownloadPlatform;
  readonly format: ArtifactFormat;
  readonly label: string;
  readonly filename: string;
  readonly url: string;
  readonly arch: string;
  readonly contentType: string;
  readonly sizeBytes: number;
  readonly sha256: string;
  readonly recommended: boolean;
}

export interface DownloadsManifest {
  readonly schemaVersion: number;
  readonly appVersion: string;
  readonly commitSha: string;
  readonly shortSha: string;
  readonly builtAt: string;
  readonly runId: string | null;
  readonly runUrl: string | null;
  readonly artifacts: readonly DownloadArtifact[];
}

export const ALLOWED_DOWNLOAD_URL_PREFIXES: readonly string[] = [
  'https://github.com/peteclodi/gravitation-releases/releases/download/',
  '/downloads/files/',
];

const ALLOWED_RUN_URL_PREFIX = 'https://github.com/peteclodi/gravitation-releases/releases/';

const PLATFORM_VALUES = new Set<string>(Object.values(DownloadPlatform));
const FORMAT_VALUES = new Set<string>(Object.values(ArtifactFormat));

export function isSafeDownloadUrl(url: string): boolean {
  return ALLOWED_DOWNLOAD_URL_PREFIXES.some((prefix) => url.startsWith(prefix));
}

export function detectUserDevice(userAgent: string, platform = ''): DetectedDevice {
  const ua = userAgent.toLowerCase();
  const plat = platform.toLowerCase();

  if (ua.includes('cros') || plat.includes('cros')) {
    return DetectedDevice.ChromeOs;
  }
  if (ua.includes('silk/') || /\bkf[a-z0-9]{2,}\b/.test(ua)) {
    return DetectedDevice.FireTablet;
  }
  if (ua.includes('android')) {
    return DetectedDevice.Android;
  }
  if (ua.includes('win') || plat.includes('win')) {
    return DetectedDevice.Windows;
  }
  if (
    ua.includes('ipad') ||
    ua.includes('iphone') ||
    ua.includes('ipod') ||
    ua.includes('macintosh') ||
    plat.includes('mac')
  ) {
    return DetectedDevice.Apple;
  }
  if (ua.includes('linux') || plat.includes('linux')) {
    return DetectedDevice.Linux;
  }
  return DetectedDevice.Unknown;
}

export function recommendedPlatformForDevice(device: DetectedDevice): DownloadPlatform {
  switch (device) {
    case DetectedDevice.Windows:
      return DownloadPlatform.Windows;
    case DetectedDevice.FireTablet:
    case DetectedDevice.Android:
      return DownloadPlatform.FireAndroid;
    case DetectedDevice.ChromeOs:
    case DetectedDevice.Linux:
      return DownloadPlatform.ChromebookLinux;
    case DetectedDevice.Apple:
    case DetectedDevice.Unknown:
      return DownloadPlatform.WebPwa;
  }
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) {
    return '—';
  }
  const units = ['B', 'KB', 'MB', 'GB'];
  let value = bytes;
  let unitIdx = 0;
  while (value >= 1024 && unitIdx < units.length - 1) {
    value /= 1024;
    unitIdx += 1;
  }
  const decimals = unitIdx >= 2 ? 1 : 0;
  return `${value.toFixed(decimals)} ${units[unitIdx]}`;
}

export function formatBuildDate(isoString: string): string {
  const parsed = new Date(isoString);
  if (Number.isNaN(parsed.getTime())) {
    return 'Latest build';
  }
  return parsed.toLocaleString('en-US', {
    month: 'short',
    day: 'numeric',
    year: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
  });
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isNonEmptyString(value: unknown): value is string {
  return typeof value === 'string' && value.trim().length > 0;
}

function parseArtifact(raw: unknown): DownloadArtifact | null {
  if (!isRecord(raw)) {
    return null;
  }
  const {
    id,
    platform,
    format,
    label,
    filename,
    url,
    arch,
    contentType,
    sizeBytes,
    sha256,
    recommended,
  } = raw;

  if (
    !isNonEmptyString(id) ||
    !isNonEmptyString(platform) ||
    !PLATFORM_VALUES.has(platform) ||
    !isNonEmptyString(format) ||
    !FORMAT_VALUES.has(format) ||
    !isNonEmptyString(label) ||
    !isNonEmptyString(filename) ||
    filename.includes('/') ||
    filename.includes('\\') ||
    filename.includes('..') ||
    !isNonEmptyString(url) ||
    !isSafeDownloadUrl(url) ||
    !isNonEmptyString(arch) ||
    !isNonEmptyString(contentType) ||
    typeof sizeBytes !== 'number' ||
    !Number.isFinite(sizeBytes) ||
    sizeBytes <= 0 ||
    !isNonEmptyString(sha256) ||
    !/^[a-f0-9]{64}$/i.test(sha256) ||
    typeof recommended !== 'boolean'
  ) {
    return null;
  }

  return {
    id,
    platform: platform as DownloadPlatform,
    format: format as ArtifactFormat,
    label,
    filename,
    url,
    arch,
    contentType,
    sizeBytes,
    sha256: sha256.toLowerCase(),
    recommended,
  };
}

export function parseDownloadsManifest(raw: unknown): DownloadsManifest | null {
  if (!isRecord(raw)) {
    return null;
  }
  const { schemaVersion, appVersion, commitSha, shortSha, builtAt, runId, runUrl, artifacts } = raw;
  if (
    schemaVersion !== 1 ||
    !isNonEmptyString(appVersion) ||
    !isNonEmptyString(commitSha) ||
    !isNonEmptyString(shortSha) ||
    !isNonEmptyString(builtAt) ||
    !Array.isArray(artifacts)
  ) {
    return null;
  }

  const parsedArtifacts: DownloadArtifact[] = [];
  for (const item of artifacts) {
    const valid = parseArtifact(item);
    if (valid !== null) {
      parsedArtifacts.push(valid);
    }
  }
  if (parsedArtifacts.length === 0) {
    return null;
  }

  const safeRunId = typeof runId === 'string' && /^[0-9]+$/.test(runId) ? runId : null;
  const safeRunUrl =
    typeof runUrl === 'string' && runUrl.startsWith(ALLOWED_RUN_URL_PREFIX) ? runUrl : null;

  return {
    schemaVersion,
    appVersion,
    commitSha,
    shortSha,
    builtAt,
    runId: safeRunId,
    runUrl: safeRunUrl,
    artifacts: parsedArtifacts,
  };
}

/**
 * Safe fallback artifact links shown only if manifest.json cannot be fetched (e.g., offline dev).
 */
export const FALLBACK_DOWNLOAD_URLS: Readonly<Record<ArtifactFormat, string>> = {
  [ArtifactFormat.Msi]: '/downloads/files/Gravitation-Windows-x86_64.msi',
  [ArtifactFormat.Exe]: '/downloads/files/Gravitation-Windows-x86_64.exe',
  [ArtifactFormat.Apk]: '/downloads/files/gravitation-fire-hd10-chromebook-native.apk',
  [ArtifactFormat.Deb]: '/downloads/files/gravitation_2.0.0_amd64.deb',
};
