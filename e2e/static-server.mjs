import { readFileSync, existsSync, statSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, join, normalize, resolve } from 'node:path';

const REPO_ROOT = resolve(import.meta.dirname, '..');
const DIST_DIR = join(REPO_ROOT, 'apps/web/dist/gravitation/browser');
const PORTS_CONFIG = JSON.parse(readFileSync(join(REPO_ROOT, 'ports.json'), 'utf8'));
const FE_PORT_CFG = PORTS_CONFIG.apps.frontend;
const USE_AI_PORT =
  process.env.AI_PORT_MODE === '1' ||
  process.env.AI_PORT_MODE === 'true' ||
  process.env.AGENT === '1' ||
  process.env.AGENT === 'true';
const PORT = Number(process.env.PORT || (USE_AI_PORT ? FE_PORT_CFG.aiPort : FE_PORT_CFG.port));
const HOST = FE_PORT_CFG.host || '127.0.0.1';

const FIREBASE_CONFIG = JSON.parse(readFileSync(join(REPO_ROOT, 'firebase.json'), 'utf8'));
const WEB_HOSTING = FIREBASE_CONFIG.hosting.find((h) => h.target === 'web');
const GLOBAL_HEADERS = Object.fromEntries(
  (WEB_HOSTING?.headers?.find((r) => r.source === '**')?.headers ?? []).map((h) => [
    h.key,
    h.value,
  ]),
);

const MIME_TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'application/javascript; charset=utf-8',
  '.mjs': 'application/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.webmanifest': 'application/manifest+json; charset=utf-8',
  '.wasm': 'application/wasm',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg',
  '.webp': 'image/webp',
  '.woff2': 'font/woff2',
};

const server = createServer((req, res) => {
  const rawPath = (req.url || '/').split('?')[0];
  let safeRel = normalize(decodeURIComponent(rawPath)).replace(/^(\.\.[/\\])+/, '');
  if (safeRel === '/' || safeRel === '\\') {
    safeRel = 'index.html';
  }
  let filePath = join(DIST_DIR, safeRel);
  if (!filePath.startsWith(DIST_DIR)) {
    res.writeHead(403, { 'Content-Type': 'text/plain; charset=utf-8' });
    res.end('Forbidden');
    return;
  }
  if (!existsSync(filePath) || statSync(filePath).isDirectory()) {
    filePath = join(DIST_DIR, 'index.html');
  }

  const ext = extname(filePath).toLowerCase();
  const isHtml = ext === '.html';
  const cacheControl = isHtml
    ? 'no-cache, no-store, must-revalidate'
    : /^\/(main|chunk|styles|polyfills)-[^/]+\.(js|mjs|css)$/.test(rawPath)
      ? 'public, max-age=31536000, immutable'
      : 'public, max-age=86400, must-revalidate';

  const body = readFileSync(filePath);
  res.writeHead(200, {
    ...GLOBAL_HEADERS,
    'Content-Type': MIME_TYPES[ext] || 'application/octet-stream',
    'Cache-Control': cacheControl,
  });
  res.end(body);
});

server.listen(PORT, HOST, () => {
  console.log(`Gravitation E2E static server listening on http://${HOST}:${PORT}`);
});
