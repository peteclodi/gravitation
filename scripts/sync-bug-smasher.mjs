import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(SCRIPT_DIR, '..');
const VENDOR_ROOT = path.join(REPO_ROOT, 'vendor', 'bug-smasher');

const WEB_PACKAGES = ['shared', 'web-sdk'];
const RUST_CRATES = ['bug-smasher-wasm', 'bug-smasher-rust'];

function parseArgs(argv) {
  let sourceDir = process.env.BUG_SMASHER_REPO_DIR ?? '';
  let watch = false;
  let optional = false;

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--watch') {
      watch = true;
    } else if (arg === '--optional') {
      optional = true;
    } else if (arg === '--source' && i + 1 < argv.length) {
      sourceDir = argv[i + 1] ?? '';
      i += 1;
    }
  }
  return { sourceDir: sourceDir.trim(), watch, optional };
}

function getSourceCommit(sourceDir) {
  try {
    return execFileSync('git', ['-C', sourceDir, 'rev-parse', '--short', 'HEAD'], {
      encoding: 'utf8',
    }).trim();
  } catch {
    return 'unknown';
  }
}

function clearAndCopyDist(srcDist, dstDist) {
  fs.rmSync(dstDist, { recursive: true, force: true });
  fs.mkdirSync(dstDist, { recursive: true });
  for (const entry of fs.readdirSync(srcDist, { withFileTypes: true })) {
    if (!entry.isFile()) {
      continue;
    }
    const name = entry.name;
    if (name.includes('.spec.') || name.endsWith('.map')) {
      continue;
    }
    if (!name.endsWith('.js') && !name.endsWith('.d.ts')) {
      continue;
    }
    const raw = fs.readFileSync(path.join(srcDist, name), 'utf8');
    const cleaned = raw.replace(/\/\/# sourceMappingURL=.*$/gm, '');
    fs.writeFileSync(path.join(dstDist, name), cleaned, 'utf8');
  }
}

function clearAndCopyDir(srcDir, dstDir) {
  fs.rmSync(dstDir, { recursive: true, force: true });
  fs.mkdirSync(dstDir, { recursive: true });
  fs.cpSync(srcDir, dstDir, { recursive: true });
}

function writeVendorReadme(commitHash) {
  const content = `# Vendored Bug Smasher SDKs

This directory vendors the Bug Smasher SDK packages and Rust crates required by Gravitation so the repository is completely self-contained and CI-reproducible without accessing the private \`peteclodi/bug-smasher\` repository or relying on machine-local paths.

- **Source commit:** \`${commitHash}\` (\`peteclodi/bug-smasher\`, \`main\`)
- **Sync script:** \`BUG_SMASHER_REPO_DIR=<path-to-bug-smasher> npm run sync:bug-smasher\`
- **Dev hot reload:** \`BUG_SMASHER_REPO_DIR=<path-to-bug-smasher> npm run sync:bug-smasher:watch\`

## Included Packages & Crates

- \`packages/shared\` (\`@bug-smasher/shared\`): compiled JS & \`.d.ts\` runtime files (excluding \`*.spec.*\`, \`*.map\`, and \`bundle/\`).
- \`packages/web-sdk\` (\`@bug-smasher/web-sdk\`): compiled JS & \`.d.ts\` runtime files (excluding \`*.spec.*\`, \`*.map\`, and \`bundle/\`).
- \`crates/bug-smasher-wasm\`: Rust WASM collector crate source (\`edition = "2024"\`, standalone \`Cargo.toml\`).
- \`crates/bug-smasher-rust\`: Cross-platform native Rust SDK crate source (\`edition = "2024"\`, standalone \`Cargo.toml\`).

Note: Both Rust crates are intentionally excluded from the root Cargo workspace because they target \`edition = "2024"\` while Gravitation targets \`edition = "2021"\`.
`;
  fs.writeFileSync(path.join(VENDOR_ROOT, 'README.md'), content, 'utf8');
}

function syncPackageExports(pkgDir, dstPkgDir) {
  const srcPkgPath = path.join(pkgDir, 'package.json');
  const dstPkgPath = path.join(dstPkgDir, 'package.json');
  if (!fs.existsSync(srcPkgPath) || !fs.existsSync(dstPkgPath)) {
    return;
  }
  const srcPkg = JSON.parse(fs.readFileSync(srcPkgPath, 'utf8'));
  const dstPkg = JSON.parse(fs.readFileSync(dstPkgPath, 'utf8'));
  if (srcPkg.exports !== undefined) {
    dstPkg.exports = srcPkg.exports;
    fs.writeFileSync(dstPkgPath, `${JSON.stringify(dstPkg, null, 2)}\n`, 'utf8');
  }
}

function syncAll(sourceDir) {
  const absSource = path.resolve(sourceDir);
  if (!fs.existsSync(absSource)) {
    throw new Error(`Bug Smasher source directory does not exist: ${absSource}`);
  }

  for (const pkg of WEB_PACKAGES) {
    const pkgDir = path.join(absSource, 'packages', pkg);
    if (!fs.existsSync(path.join(pkgDir, 'package.json'))) {
      throw new Error(`Missing package.json in ${pkgDir}`);
    }
    execFileSync('npm', ['run', 'build', `--workspace=@bug-smasher/${pkg}`], {
      cwd: absSource,
      stdio: 'inherit',
    });
    const srcDist = path.join(pkgDir, 'dist');
    const dstPkgDir = path.join(VENDOR_ROOT, 'packages', pkg);
    const dstDist = path.join(dstPkgDir, 'dist');
    clearAndCopyDist(srcDist, dstDist);
    syncPackageExports(pkgDir, dstPkgDir);
  }

  for (const crate of RUST_CRATES) {
    const srcCrateDir = path.join(absSource, 'crates', crate, 'src');
    const dstCrateDir = path.join(VENDOR_ROOT, 'crates', crate, 'src');
    if (!fs.existsSync(srcCrateDir)) {
      throw new Error(`Missing Rust src directory: ${srcCrateDir}`);
    }
    clearAndCopyDir(srcCrateDir, dstCrateDir);
  }

  const commitHash = getSourceCommit(absSource);
  writeVendorReadme(commitHash);
  console.log(`Synced Bug Smasher SDKs (commit ${commitHash}) into vendor/bug-smasher/.`);
}

function startWatch(sourceDir) {
  const absSource = path.resolve(sourceDir);
  let timer = null;
  let syncing = false;
  let queued = false;

  const triggerSync = () => {
    if (syncing) {
      queued = true;
      return;
    }
    syncing = true;
    try {
      syncAll(absSource);
    } catch (err) {
      console.error('Bug Smasher watch sync failed:', err);
    } finally {
      syncing = false;
      if (queued) {
        queued = false;
        triggerSync();
      }
    }
  };

  const watchDirs = [
    ...WEB_PACKAGES.map((pkg) => path.join(absSource, 'packages', pkg, 'src')),
    ...RUST_CRATES.map((crate) => path.join(absSource, 'crates', crate, 'src')),
  ];

  for (const dir of watchDirs) {
    if (!fs.existsSync(dir)) {
      continue;
    }
    fs.watch(dir, { recursive: true }, (_event, filename) => {
      if (typeof filename === 'string' && filename.includes('.spec.')) {
        return;
      }
      if (timer !== null) {
        clearTimeout(timer);
      }
      timer = setTimeout(() => {
        timer = null;
        triggerSync();
      }, 300);
    });
  }

  console.log(`Watching ${watchDirs.length} Bug Smasher SDK directories for hot reload…`);
}

const args = parseArgs(process.argv.slice(2));
if (args.sourceDir.length === 0) {
  if (args.optional) {
    console.log('BUG_SMASHER_REPO_DIR not set; keeping vendored Bug Smasher SDKs.');
    process.exit(0);
  }
  console.error(
    'Usage: node scripts/sync-bug-smasher.mjs --source <bug-smasher-repo> [--watch] [--optional]\n' +
      '   or: BUG_SMASHER_REPO_DIR=<bug-smasher-repo> npm run sync:bug-smasher',
  );
  process.exit(1);
}

syncAll(args.sourceDir);
if (args.watch) {
  startWatch(args.sourceDir);
}
