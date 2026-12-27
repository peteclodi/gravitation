import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(scriptDir, '..');
const srcWasm = path.join(repoRoot, 'crates/gravitation-wasm/pkg/gravitation_wasm_bg.wasm');
const srcPkgJson = path.join(repoRoot, 'crates/gravitation-wasm/pkg/package.json');
const destDir = path.join(repoRoot, 'apps/web/public/wasm');
const destWasm = path.join(destDir, 'gravitation_wasm_bg.wasm');
const versionFile = path.join(repoRoot, 'apps/web/src/app/state/wasm-version.ts');
const versionJsonFile = path.join(repoRoot, 'apps/web/public/version.json');

function readWasmPkgVersion() {
  try {
    const raw = fs.readFileSync(srcPkgJson, 'utf8');
    const parsed = JSON.parse(raw);
    if (typeof parsed.version === 'string' && parsed.version.trim().length > 0) {
      return parsed.version.trim();
    }
  } catch {
    // Fall back to default version when pkg/package.json is absent.
  }
  return '0.1.0';
}

function readEnvOrDefault(keys, fallback) {
  for (const key of keys) {
    const raw = process.env[key];
    if (typeof raw === 'string' && raw.trim().length > 0) {
      return raw.trim();
    }
  }
  return fallback;
}

function readGitShortSha() {
  try {
    const out = execFileSync('git', ['rev-parse', '--short=7', 'HEAD'], {
      cwd: repoRoot,
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'ignore'],
    }).trim();
    if (out.length > 0) {
      return out;
    }
  } catch {
    // Fall back when git metadata is unavailable.
  }
  return 'dev';
}

function resolveBuiltAt() {
  const raw = readEnvOrDefault(['GRAVITATION_BUILT_AT'], '');
  if (raw.length > 0 && !Number.isNaN(Date.parse(raw))) {
    return raw;
  }
  return new Date().toISOString();
}

const wasmBytes = fs.readFileSync(srcWasm);
const computedHash = createHash('sha256').update(wasmBytes).digest('hex').slice(0, 12);
const wasmBuildHash = readEnvOrDefault(['WASM_BUILD_HASH'], computedHash);
const appVersion = readEnvOrDefault(
  ['BUG_SMASHER_APP_VERSION', 'GRAVITATION_APP_VERSION'],
  '0.1.0',
);
const wasmVersion = readEnvOrDefault(['GRAVITATION_WASM_VERSION'], readWasmPkgVersion());
const commitSha = readEnvOrDefault(['GRAVITATION_COMMIT_SHA', 'GITHUB_SHA'], readGitShortSha());
const shortSha = commitSha.slice(0, 7) || 'dev';
const builtAt = resolveBuiltAt();

fs.mkdirSync(destDir, { recursive: true });
fs.writeFileSync(destWasm, wasmBytes);

const content = [
  `export const WASM_BUILD_HASH = ${JSON.stringify(wasmBuildHash).replace(/"/g, "'")};`,
  `export const GRAVITATION_APP_VERSION = ${JSON.stringify(appVersion).replace(/"/g, "'")};`,
  `export const GRAVITATION_WASM_VERSION = ${JSON.stringify(wasmVersion).replace(/"/g, "'")};`,
  `export const GRAVITATION_COMMIT_SHA = ${JSON.stringify(commitSha).replace(/"/g, "'")};`,
  `export const GRAVITATION_BUILT_AT = ${JSON.stringify(builtAt).replace(/"/g, "'")};`,
  '',
].join('\n');
fs.writeFileSync(versionFile, content, 'utf8');

const versionJson =
  JSON.stringify(
    {
      schemaVersion: 1,
      appVersion,
      buildHash: wasmBuildHash,
      commitSha,
      shortSha,
      builtAt,
    },
    null,
    2,
  ) + '\n';
fs.writeFileSync(versionJsonFile, versionJson, 'utf8');
