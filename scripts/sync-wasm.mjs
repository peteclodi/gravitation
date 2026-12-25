import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(scriptDir, '..');
const srcWasm = path.join(repoRoot, 'crates/gravitation-wasm/pkg/gravitation_wasm_bg.wasm');
const destDir = path.join(repoRoot, 'apps/web/public/wasm');
const destWasm = path.join(destDir, 'gravitation_wasm_bg.wasm');
const versionFile = path.join(repoRoot, 'apps/web/src/app/state/wasm-version.ts');

const wasmBytes = fs.readFileSync(srcWasm);
const hash = createHash('sha256').update(wasmBytes).digest('hex').slice(0, 12);

fs.mkdirSync(destDir, { recursive: true });
fs.writeFileSync(destWasm, wasmBytes);

const content = `export const WASM_BUILD_HASH = '${hash}';\n`;
fs.writeFileSync(versionFile, content, 'utf8');
