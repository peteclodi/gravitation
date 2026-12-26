# Vendored Bug Smasher SDKs

This directory vendors the Bug Smasher SDK packages and Rust crates required by Gravitation so the repository is completely self-contained and CI-reproducible without accessing the private `peteclodi/bug-smasher` repository or relying on machine-local paths.

- **Source commit:** `7d6d04d` (`peteclodi/bug-smasher`, `main`)
- **Sync script:** `BUG_SMASHER_REPO_DIR=<path-to-bug-smasher> npm run sync:bug-smasher`
- **Dev hot reload:** `BUG_SMASHER_REPO_DIR=<path-to-bug-smasher> npm run sync:bug-smasher:watch`

## Included Packages & Crates

- `packages/shared` (`@bug-smasher/shared`): compiled JS & `.d.ts` runtime files (excluding `*.spec.*`, `*.map`, and `bundle/`).
- `packages/web-sdk` (`@bug-smasher/web-sdk`): compiled JS & `.d.ts` runtime files (excluding `*.spec.*`, `*.map`, and `bundle/`).
- `crates/bug-smasher-wasm`: Rust WASM collector crate source (`edition = "2024"`, standalone `Cargo.toml`).
- `crates/bug-smasher-rust`: Cross-platform native Rust SDK crate source (`edition = "2024"`, standalone `Cargo.toml`).

Note: Both Rust crates are intentionally excluded from the root Cargo workspace because they target `edition = "2024"` while Gravitation targets `edition = "2021"`.
