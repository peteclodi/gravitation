import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';

const DOWNLOADS_BASE_URL_DEFAULT =
  'https://github.com/peteclodi/gravitation-releases/releases/download/latest';
const WEB_DOWNLOADS_PAGE_URL = 'https://gravitation-8f550.web.app/downloads';
const PUBLIC_RELEASE_URL = 'https://github.com/peteclodi/gravitation-releases/releases/tag/latest';

function resolveDebFilename(appVersion) {
  const safeVersion = String(appVersion || '2.0.0').trim();
  if (!/^[0-9A-Za-z][0-9A-Za-z.+_-]*$/.test(safeVersion)) {
    throw new Error(`Invalid app version for .deb filename: ${safeVersion}`);
  }
  return `gravitation_${safeVersion}_amd64.deb`;
}

/**
 * Builds the hardcoded allow-list of end-user native installer artifacts.
 * Debug symbols (.pdb) and smoke logs (.log) are intentionally excluded.
 */
function buildArtifactAllowList(debFilename) {
  return [
    {
      id: 'windows-msi',
      platform: 'windows',
      format: 'msi',
      label: 'Windows Installer (.msi)',
      sourceName: 'Gravitation-Windows-x86_64.msi',
      targetName: 'Gravitation-Windows-x86_64.msi',
      arch: 'x86_64',
      contentType: 'application/x-msi',
      recommended: true,
      required: false,
    },
    {
      id: 'windows-exe',
      platform: 'windows',
      format: 'exe',
      label: 'Windows Portable (.exe)',
      sourceName: 'gravitation.exe',
      targetName: 'Gravitation-Windows-x86_64.exe',
      arch: 'x86_64',
      contentType: 'application/vnd.microsoft.portable-executable',
      recommended: false,
      required: false,
    },
    {
      id: 'fire-android-apk',
      platform: 'fire-android',
      format: 'apk',
      label: 'Native Android / Fire HD 10 APK',
      sourceName: 'gravitation-fire-hd10-chromebook-native.apk',
      targetName: 'gravitation-fire-hd10-chromebook-native.apk',
      arch: 'arm64-v8a / armeabi-v7a / x86_64',
      contentType: 'application/vnd.android.package-archive',
      recommended: true,
      required: false,
    },
    {
      id: 'chromebook-linux-deb',
      platform: 'chromebook-linux',
      format: 'deb',
      label: 'Chromebook Linux (.deb)',
      sourceName: debFilename,
      targetName: debFilename,
      arch: 'amd64 (Crostini)',
      contentType: 'application/vnd.debian.binary-package',
      recommended: true,
      required: false,
    },
  ];
}

function parseArgs(argv) {
  const args = new Map();
  for (let i = 0; i < argv.length; i += 1) {
    const key = argv[i];
    if (typeof key === 'string' && key.startsWith('--')) {
      const value = argv[i + 1];
      if (typeof value === 'string' && !value.startsWith('--')) {
        args.set(key, value);
        i += 1;
      } else {
        args.set(key, '');
      }
    }
  }
  return args;
}

function findFileRecursive(rootDir, wantedBaseName) {
  const resolvedRoot = path.resolve(rootDir);
  const stack = [resolvedRoot];
  while (stack.length > 0) {
    const current = stack.pop();
    const entries = fs.readdirSync(current, { withFileTypes: true });
    for (const entry of entries) {
      const fullPath = path.resolve(current, entry.name);
      if (!fullPath.startsWith(resolvedRoot + path.sep)) {
        continue;
      }
      if (entry.isDirectory()) {
        stack.push(fullPath);
      } else if (entry.isFile() && path.basename(fullPath) === wantedBaseName) {
        return fullPath;
      }
    }
  }
  return null;
}

function sha256File(filePath) {
  return new Promise((resolve, reject) => {
    const hash = crypto.createHash('sha256');
    const stream = fs.createReadStream(filePath);
    stream.on('data', (chunk) => hash.update(chunk));
    stream.on('error', reject);
    stream.on('end', () => resolve(hash.digest('hex')));
  });
}

function assertSafeUrl(rawUrl) {
  const parsed = new URL(rawUrl);
  if (parsed.protocol !== 'https:' && parsed.protocol !== 'http:') {
    throw new Error(`Unsupported base URL protocol: ${parsed.protocol}`);
  }
  return parsed.toString().replace(/\/+$/, '');
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const inputDir = args.get('--input-dir');
  const outputDir = args.get('--output-dir') || 'dist-downloads';
  const firebaseDir = args.get('--firebase-dir') || 'dist-downloads-firebase';
  const commitSha = (args.get('--commit-sha') || 'unknown').trim();
  const runId = (args.get('--run-id') || '').trim();
  const runNumberRaw = (args.get('--run-number') || '').trim();
  const appVersion = (args.get('--version') || '2.0.0').trim();
  const builtAtArg = (args.get('--built-at') || '').trim();
  const builtAt =
    builtAtArg && !Number.isNaN(Date.parse(builtAtArg))
      ? new Date(Date.parse(builtAtArg)).toISOString()
      : new Date().toISOString();
  const androidSigningRaw = (args.get('--android-signing') || '').trim().toLowerCase();
  const androidSigningMode =
    androidSigningRaw === 'release' || androidSigningRaw === 'debug' ? androidSigningRaw : null;
  const baseUrl = assertSafeUrl(args.get('--base-url') || DOWNLOADS_BASE_URL_DEFAULT);

  if (!inputDir) {
    throw new Error('Missing required argument: --input-dir <dir>');
  }

  const resolvedInput = path.resolve(inputDir);
  const resolvedOutput = path.resolve(outputDir);
  const resolvedFirebase = path.resolve(firebaseDir);
  if (!fs.existsSync(resolvedInput) || !fs.statSync(resolvedInput).isDirectory()) {
    throw new Error(`Input directory does not exist: ${resolvedInput}`);
  }

  fs.rmSync(resolvedOutput, { recursive: true, force: true });
  fs.mkdirSync(resolvedOutput, { recursive: true });
  fs.rmSync(resolvedFirebase, { recursive: true, force: true });
  fs.mkdirSync(resolvedFirebase, { recursive: true });

  const stagedArtifacts = [];
  const debFilename = resolveDebFilename(appVersion);
  const artifactAllowList = buildArtifactAllowList(debFilename);

  for (const spec of artifactAllowList) {
    const safeSourceName = path.basename(spec.sourceName);
    const safeTargetName = path.basename(spec.targetName);
    const sourcePath = findFileRecursive(resolvedInput, safeSourceName);
    if (sourcePath === null) {
      if (spec.required) {
        throw new Error(`Required artifact missing: ${safeSourceName}`);
      }
      console.warn(`Skipping missing optional artifact: ${safeSourceName}`);
      continue;
    }

    const targetPath = path.resolve(resolvedOutput, safeTargetName);
    if (!targetPath.startsWith(resolvedOutput + path.sep)) {
      throw new Error(`Refusing to write outside output dir: ${targetPath}`);
    }

    fs.copyFileSync(sourcePath, targetPath);
    const stat = fs.statSync(targetPath);
    const sha256 = await sha256File(targetPath);

    stagedArtifacts.push({
      id: spec.id,
      platform: spec.platform,
      format: spec.format,
      label: spec.label,
      filename: safeTargetName,
      url: `${baseUrl}/${encodeURIComponent(safeTargetName)}`,
      arch: spec.arch,
      contentType: spec.contentType,
      sizeBytes: stat.size,
      sha256,
      recommended: spec.recommended,
    });
  }

  if (stagedArtifacts.length === 0) {
    throw new Error(`Zero allow-listed artifacts found under ${resolvedInput}`);
  }

  const safeRunId = /^[0-9]+$/.test(runId) ? runId : '';
  const safeRunNumber = /^[0-9]+$/.test(runNumberRaw) ? Number.parseInt(runNumberRaw, 10) : null;
  const manifest = {
    schemaVersion: 1,
    appVersion,
    commitSha,
    shortSha: commitSha.slice(0, 7),
    builtAt,
    runId: safeRunId || null,
    runNumber: safeRunNumber,
    androidSigningMode,
    runUrl: PUBLIC_RELEASE_URL,
    artifacts: stagedArtifacts,
  };

  const manifestJson = JSON.stringify(manifest, null, 2) + '\n';
  fs.writeFileSync(path.resolve(resolvedOutput, 'manifest.json'), manifestJson, 'utf8');
  fs.writeFileSync(path.resolve(resolvedFirebase, 'manifest.json'), manifestJson, 'utf8');

  const redirectHtml = `<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <meta http-equiv="refresh" content="0; url=${WEB_DOWNLOADS_PAGE_URL}" />
    <title>Gravitation Downloads</title>
  </head>
  <body style="background:#03050c;color:#eef4ff;font-family:system-ui,sans-serif;display:grid;place-items:center;min-height:100vh;margin:0">
    <p>Redirecting to <a href="${WEB_DOWNLOADS_PAGE_URL}" style="color:#56d4ff">Gravitation Downloads</a>…</p>
  </body>
</html>
`;
  fs.writeFileSync(path.resolve(resolvedFirebase, 'index.html'), redirectHtml, 'utf8');

  console.log(
    `Staged ${stagedArtifacts.length} artifact(s) into ${resolvedOutput} and metadata into ${resolvedFirebase} (commit ${manifest.shortSha})`,
  );
  for (const item of stagedArtifacts) {
    console.log(`  - ${item.filename} (${item.sizeBytes} bytes, sha256=${item.sha256.slice(0, 12)}…)`);
  }
}

main().catch((err) => {
  console.error('stage-downloads failed:', err instanceof Error ? err.message : String(err));
  process.exit(1);
});
