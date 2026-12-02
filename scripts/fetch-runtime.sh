#!/usr/bin/env bash
# Fetches official MetaCubeX mihomo sidecar binary and Geo databases
# into src-tauri/binaries/ and src-tauri/runtime/ for local builds or CI.
#
# Usage:
#   ./scripts/fetch-runtime.sh              # Native arch (macOS/Linux)
#   ./scripts/fetch-runtime.sh --universal  # macOS universal binary (arm64 + x86_64 via lipo)
#   MIHOMO_VERSION=v1.19.10 ./scripts/fetch-runtime.sh
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="${ROOT_DIR}/src-tauri/binaries"
RUNTIME_DIR="${ROOT_DIR}/src-tauri/runtime"
UNIVERSAL=0

for arg in "$@"; do
  case "$arg" in
    --universal) UNIVERSAL=1 ;;
    *) echo "Unknown argument: $arg" >&2; exit 1 ;;
  esac
done

mkdir -p "$BIN_DIR" "$RUNTIME_DIR"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

resolve_mihomo_tag() {
  if [[ -n "${MIHOMO_VERSION:-}" ]]; then
    echo "$MIHOMO_VERSION"
    return
  fi
  local auth_header=()
  if [[ -n "${GITHUB_TOKEN:-}" ]]; then
    auth_header=(-H "Authorization: Bearer ${GITHUB_TOKEN}")
  fi
  local tag
  tag="$(curl -fsSL "${auth_header[@]}" "https://api.github.com/repos/MetaCubeX/mihomo/releases/latest" \
    | sed -n 's/.*"tag_name":[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)"
  if [[ -z "$tag" ]]; then
    echo "Failed to resolve latest MetaCubeX/mihomo release tag." >&2
    exit 1
  fi
  echo "$tag"
}

download_mihomo_gz() {
  local tag="$1" os="$2" arch="$3" out="$4"
  local url="https://github.com/MetaCubeX/mihomo/releases/download/${tag}/mihomo-${os}-${arch}-${tag}.gz"
  echo "[fetch-runtime] Downloading ${url} ..."
  curl -fSL "$url" -o "${out}.gz"
  gzip -dc "${out}.gz" > "$out"
  chmod +x "$out"
}

TAG="$(resolve_mihomo_tag)"
echo "[fetch-runtime] Using MetaCubeX/mihomo ${TAG}"

OS_NAME="$(uname -s)"
ARCH_NAME="$(uname -m)"

if [[ "$OS_NAME" == "Darwin" ]]; then
  if [[ "$UNIVERSAL" -eq 1 ]]; then
    download_mihomo_gz "$TAG" "darwin" "arm64" "${TMP_DIR}/mihomo-arm64"
    download_mihomo_gz "$TAG" "darwin" "amd64" "${TMP_DIR}/mihomo-amd64"
    echo "[fetch-runtime] Combining arm64 + x86_64 via lipo..."
    lipo -create -output "${BIN_DIR}/mihomo" "${TMP_DIR}/mihomo-arm64" "${TMP_DIR}/mihomo-amd64"
    chmod +x "${BIN_DIR}/mihomo"
  else
    case "$ARCH_NAME" in
      arm64)  MIHOMO_ARCH="arm64" ;;
      x86_64) MIHOMO_ARCH="amd64" ;;
      *) echo "Unsupported macOS architecture: ${ARCH_NAME}" >&2; exit 1 ;;
    esac
    download_mihomo_gz "$TAG" "darwin" "$MIHOMO_ARCH" "${BIN_DIR}/mihomo"
  fi
elif [[ "$OS_NAME" == "Linux" ]]; then
  case "$ARCH_NAME" in
    x86_64)  MIHOMO_ARCH="amd64" ;;
    aarch64) MIHOMO_ARCH="arm64" ;;
    *) echo "Unsupported Linux architecture: ${ARCH_NAME}" >&2; exit 1 ;;
  esac
  download_mihomo_gz "$TAG" "linux" "$MIHOMO_ARCH" "${BIN_DIR}/mihomo"
else
  echo "Unsupported OS: ${OS_NAME}. On Windows, run scripts/fetch-runtime.ps1 instead." >&2
  exit 1
fi

GEO_BASE="https://github.com/MetaCubeX/meta-rules-dat/releases/download/latest"
for asset in geoip.dat geosite.dat country.mmdb; do
  echo "[fetch-runtime] Downloading ${asset} ..."
  curl -fSL "${GEO_BASE}/${asset}" -o "${RUNTIME_DIR}/${asset}"
done

echo "[fetch-runtime] Done! Binaries and Geo databases are ready."
ls -lh "${BIN_DIR}/mihomo" "${RUNTIME_DIR}/geoip.dat" "${RUNTIME_DIR}/geosite.dat" "${RUNTIME_DIR}/country.mmdb"
