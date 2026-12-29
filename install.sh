#!/usr/bin/env sh
set -eu

REPO="12errh/key"
BIN="key"

usage() {
  cat <<'EOF'
Install key (terminal typing trainer).

Usage:
  curl -fsSL https://raw.githubusercontent.com/12errh/key/main/install.sh | sh

Options:
  KEY_VERSION=vX.Y.Z   Install a specific version (default: latest)
  KEY_INSTALL_DIR=...  Install directory (default: ~/.local/bin or /usr/local/bin)
  KEY_LIBC=glibc|musl  Override Linux libc detection
EOF
}

for arg in "$@"; do
  case "$arg" in
    -h|--help) usage; exit 0 ;;
  esac
done

say() { printf '%s\n' "$*"; }
err() { printf 'error: %s\n' "$*" >&2; exit 1; }

need() {
  command -v "$1" >/dev/null 2>&1 || err "missing required command: $1"
}

need curl
need tar
need uname
need mktemp

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS" in
  Linux)
    LIBC="${KEY_LIBC:-}"
    if [ -z "$LIBC" ]; then
      if [ -f /etc/alpine-release ] || ls /lib/ld-musl-*.so.1 >/dev/null 2>&1; then
        LIBC="musl"
      elif command -v ldd >/dev/null 2>&1 && ldd --version 2>&1 | grep -qi musl; then
        LIBC="musl"
      else
        LIBC="glibc"
      fi
    fi
    case "$LIBC" in
      glibc|gnu) os="unknown-linux-gnu" ;;
      musl) os="unknown-linux-musl" ;;
      *) err "unsupported KEY_LIBC: $LIBC (supported: glibc, musl)" ;;
    esac
    ;;
  Darwin) os="apple-darwin" ;;
  *) err "unsupported OS: $OS (supported: Linux, macOS)" ;;
esac

case "$ARCH" in
  x86_64|amd64) arch="x86_64" ;;
  arm64|aarch64) arch="aarch64" ;;
  *) err "unsupported architecture: $ARCH (supported: x86_64, arm64/aarch64)" ;;
esac

TARGET="${arch}-${os}"
ASSET="${BIN}-${TARGET}.tar.gz"

VERSION="${KEY_VERSION:-latest}"
if [ "$VERSION" = "latest" ]; then
  URL="https://github.com/${REPO}/releases/latest/download/${ASSET}"
else
  case "$VERSION" in
    v*) ;;
    *) VERSION="v$VERSION" ;;
  esac
  URL="https://github.com/${REPO}/releases/download/${VERSION}/${ASSET}"
fi
SUM_URL="${URL}.sha256"

if [ -n "${KEY_INSTALL_DIR:-}" ]; then
  INSTALL_DIR="$KEY_INSTALL_DIR"
elif [ -w "/usr/local/bin" ]; then
  INSTALL_DIR="/usr/local/bin"
else
  INSTALL_DIR="${HOME}/.local/bin"
fi

TMP="$(mktemp -d 2>/dev/null || mktemp -d -t key-install)"
cleanup() { rm -rf "$TMP"; }
trap cleanup EXIT INT TERM

say "Installing ${BIN} (${TARGET})..."
say "Downloading: ${URL}"
curl -fL --proto '=https' --tlsv1.2 --retry 3 --retry-delay 1 -o "${TMP}/${ASSET}" "$URL" \
  || err "download failed (check release exists for ${TARGET})"
curl -fL --proto '=https' --tlsv1.2 --retry 3 --retry-delay 1 -o "${TMP}/${ASSET}.sha256" "$SUM_URL" \
  || err "checksum download failed (${SUM_URL})"

verify_checksum() {
  archive="$1"
  sums="$2"
  IFS=' ' read -r expected _ < "$sums" || true
  expected="$(printf '%s' "$expected" | tr 'A-F' 'a-f')"
  case "$expected" in
    *[!0-9a-f]*|"") err "invalid checksum file: ${sums}" ;;
  esac
  if [ "${#expected}" -ne 64 ]; then
    err "invalid checksum file: ${sums}"
  fi
  if command -v sha256sum >/dev/null 2>&1; then
    actual="$(sha256sum "$archive")"
    actual="${actual%% *}"
  elif command -v shasum >/dev/null 2>&1; then
    actual="$(shasum -a 256 "$archive")"
    actual="${actual%% *}"
  elif command -v openssl >/dev/null 2>&1; then
    actual="$(openssl dgst -sha256 "$archive")"
    actual="${actual##* }"
  else
    err "missing SHA-256 tool (need sha256sum, shasum or openssl)"
  fi
  actual="$(printf '%s' "$actual" | tr 'A-F' 'a-f')"
  [ "$actual" = "$expected" ] \
    || err "checksum mismatch for ${ASSET} (expected ${expected}, got ${actual})"
}

verify_checksum "${TMP}/${ASSET}" "${TMP}/${ASSET}.sha256"
say "Checksum verified (SHA-256)"

tar -xzf "${TMP}/${ASSET}" -C "$TMP"
[ -f "${TMP}/${BIN}" ] || err "archive did not contain '${BIN}'"

mkdir -p "$INSTALL_DIR"
install -m 0755 "${TMP}/${BIN}" "${INSTALL_DIR}/${BIN}" 2>/dev/null \
  || cp "${TMP}/${BIN}" "${INSTALL_DIR}/${BIN}"

chmod 0755 "${INSTALL_DIR}/${BIN}" 2>/dev/null || true

say "Installed: ${INSTALL_DIR}/${BIN}"
say ""

if command -v "$BIN" >/dev/null 2>&1; then
  say "Run: ${BIN}"
else
  case ":$PATH:" in
    *":${INSTALL_DIR}:"*) ;;
    *)
      say "Add this to your shell profile if needed:"
      say "  export PATH=\"${INSTALL_DIR}:\$PATH\""
      ;;
  esac
  say "Then run: ${BIN}"
fi
