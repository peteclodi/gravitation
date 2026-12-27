import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(SCRIPT_DIR, '..');
const ENV_LOCAL_PATH = path.join(REPO_ROOT, '.env.local');
const CONFIG_OUTPUT_PATH = path.join(REPO_ROOT, 'apps', 'web', 'public', 'bug-smasher-config.json');

function loadDotEnvFile(filePath) {
  const vars = {};
  if (!fs.existsSync(filePath)) {
    return vars;
  }
  const content = fs.readFileSync(filePath, 'utf8');
  for (const rawLine of content.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line || line.startsWith('#')) {
      continue;
    }
    const eqIdx = line.indexOf('=');
    if (eqIdx <= 0) {
      continue;
    }
    const key = line.slice(0, eqIdx).trim();
    let value = line.slice(eqIdx + 1).trim();
    if (
      (value.startsWith('"') && value.endsWith('"')) ||
      (value.startsWith("'") && value.endsWith("'"))
    ) {
      value = value.slice(1, -1);
    }
    vars[key] = value;
  }
  return vars;
}

const fileEnv = loadDotEnvFile(ENV_LOCAL_PATH);

function readEnv(key) {
  const processValue = process.env[key];
  if (typeof processValue === 'string' && processValue.trim().length > 0) {
    return processValue.trim();
  }
  const fileValue = fileEnv[key];
  if (typeof fileValue === 'string' && fileValue.trim().length > 0) {
    return fileValue.trim();
  }
  return undefined;
}

const enabledRaw = readEnv('BUG_SMASHER_ENABLED');
if (enabledRaw === 'false') {
  if (fs.existsSync(CONFIG_OUTPUT_PATH)) {
    fs.unlinkSync(CONFIG_OUTPUT_PATH);
    console.log('Removed apps/web/public/bug-smasher-config.json (BUG_SMASHER_ENABLED=false).');
  } else {
    console.log('Bug Smasher config disabled (BUG_SMASHER_ENABLED=false).');
  }
  process.exit(0);
}

const endpoint = readEnv('BUG_SMASHER_ENDPOINT');
const ingestKey = readEnv('BUG_SMASHER_INGEST_KEY');

if (!endpoint || !ingestKey) {
  if (fs.existsSync(CONFIG_OUTPUT_PATH)) {
    console.log('Using existing apps/web/public/bug-smasher-config.json.');
  } else {
    console.log('Bug Smasher env vars not set and no config file present; leaving widget dormant.');
  }
  process.exit(0);
}

if (!endpoint.startsWith('http://') && !endpoint.startsWith('https://')) {
  console.error(
    `Invalid BUG_SMASHER_ENDPOINT scheme (must start with http:// or https://): ${endpoint}`,
  );
  process.exit(1);
}

const ALLOWED_REMOTE_SDK_ORIGIN = 'https://bug-smasher-ce9fb.web.app';
const ALLOWED_REMOTE_SDK_PATH_PREFIX = '/sdk/';
const SAME_ORIGIN_SENTINEL = 'https://same-origin.invalid';

function validateSdkBundleUrl(raw) {
  const trimmed = raw.trim();
  if (trimmed.length === 0) {
    return null;
  }
  for (let i = 0; i < trimmed.length; i += 1) {
    const code = trimmed.charCodeAt(i);
    if (code <= 0x1f || code === 0x7f) {
      return null;
    }
  }
  if (trimmed.startsWith('/')) {
    if (trimmed.startsWith('//') || trimmed.startsWith('/\\')) {
      return null;
    }
    try {
      const parsed = new URL(trimmed, SAME_ORIGIN_SENTINEL);
      if (
        parsed.origin !== SAME_ORIGIN_SENTINEL ||
        parsed.username.length > 0 ||
        parsed.password.length > 0 ||
        !parsed.pathname.startsWith('/')
      ) {
        return null;
      }
      return `${parsed.pathname}${parsed.search}${parsed.hash}`;
    } catch {
      return null;
    }
  }
  try {
    const parsed = new URL(trimmed);
    if (
      parsed.protocol !== 'https:' ||
      parsed.origin !== ALLOWED_REMOTE_SDK_ORIGIN ||
      parsed.username.length > 0 ||
      parsed.password.length > 0 ||
      !parsed.pathname.startsWith(ALLOWED_REMOTE_SDK_PATH_PREFIX)
    ) {
      return null;
    }
    return parsed.toString();
  } catch {
    return null;
  }
}

const rawSdkBundleUrl = readEnv('BUG_SMASHER_SDK_URL');
let sdkBundleUrl;
if (rawSdkBundleUrl) {
  const validated = validateSdkBundleUrl(rawSdkBundleUrl);
  if (!validated) {
    console.error(
      `Invalid BUG_SMASHER_SDK_URL (must be a same-origin path starting with / or HTTPS under ${ALLOWED_REMOTE_SDK_ORIGIN}${ALLOWED_REMOTE_SDK_PATH_PREFIX}): ${rawSdkBundleUrl}`,
    );
    process.exit(1);
  }
  sdkBundleUrl = validated;
}

const config = {
  enabled: true,
  endpoint: endpoint.replace(/\/+$/, ''),
  ingestKey,
  environment: readEnv('BUG_SMASHER_ENVIRONMENT') ?? 'production',
  appVersion: readEnv('BUG_SMASHER_APP_VERSION') ?? '0.1.0',
  corner: readEnv('BUG_SMASHER_CORNER') ?? 'bottom_right',
  theme: readEnv('BUG_SMASHER_THEME') ?? 'dark',
  hotkey: readEnv('BUG_SMASHER_HOTKEY') ?? 'Alt+Shift+B',
  label: readEnv('BUG_SMASHER_LABEL') ?? 'Report Bug',
  ...(sdkBundleUrl ? { sdkBundleUrl } : {}),
};

fs.mkdirSync(path.dirname(CONFIG_OUTPUT_PATH), { recursive: true });
fs.writeFileSync(CONFIG_OUTPUT_PATH, `${JSON.stringify(config, null, 2)}\n`, {
  encoding: 'utf8',
  mode: 0o600,
});
fs.chmodSync(CONFIG_OUTPUT_PATH, 0o600);

console.log(
  `Wrote apps/web/public/bug-smasher-config.json (endpoint=${config.endpoint}, environment=${config.environment}).`,
);
