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

const wasmBytes = fs.readFileSync(srcWasm);
const computedHash = createHash('sha256').update(wasmBytes).digest('hex').slice(0, 12);
const wasmBuildHash = readEnvOrDefault(['WASM_BUILD_HASH'], computedHash);
const appVersion = readEnvOrDefault(
  ['BUG_SMASHER_APP_VERSION', 'GRAVITATION_APP_VERSION'],
  '0.1.0',
);
const wasmVersion = readEnvOrDefault(
  ['GRAVITATION_WASM_VERSION'],
  readWasmPkgVersion(),
);

fs.mkdirSync(destDir, { recursive: true });
fs.writeFileSync(destWasm, wasmBytes);

const content = [
  `export const WASM_BUILD_HASH = ${JSON.stringify(wasmBuildHash).replace(/"/g, "'")};`,
  `export const GRAVITATION_APP_VERSION = ${JSON.stringify(appVersion).replace(/"/g, "'")};`,
  `export const GRAVITATION_WASM_VERSION = ${JSON.stringify(wasmVersion).replace(/"/g, "'")};`,
  '',
].join('\n');
fs.writeFileSync(versionFile, content, 'utf8');
