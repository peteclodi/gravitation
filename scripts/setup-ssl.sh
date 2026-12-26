#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
CERT_DIR="${REPO_ROOT}/.certs"
CERT_FILE="${CERT_DIR}/localhost.pem"
KEY_FILE="${CERT_DIR}/localhost-key.pem"
FORCE=0

if [[ "${1:-}" == "--force" ]]; then
  FORCE=1
fi

if ! command -v mkcert >/dev/null 2>&1; then
  echo "Error: mkcert is not installed." >&2
  echo "Install mkcert (e.g. https://github.com/FiloSottile/mkcert) and re-run ./scripts/setup-ssl.sh." >&2
  exit 1
fi

if [[ "${FORCE}" -eq 0 && -f "${CERT_FILE}" && -f "${KEY_FILE}" ]]; then
  echo "Local TLS certificates already exist:"
  echo "  cert: ${CERT_FILE}"
  echo "  key:  ${KEY_FILE}"
  exit 0
fi

mkcert -install || true
mkdir -p "${CERT_DIR}"
mkcert -cert-file "${CERT_FILE}" -key-file "${KEY_FILE}" localhost 127.0.0.1 ::1
chmod 600 "${KEY_FILE}"

echo "Generated local TLS certificates:"
echo "  cert: ${CERT_FILE}"
echo "  key:  ${KEY_FILE}"
