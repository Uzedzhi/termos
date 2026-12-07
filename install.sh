#!/bin/sh
set -eu

REPO="wolferd-wolf/termos"
INSTALL_DIR="${TERMOS_INSTALL_DIR:-$HOME/.local/bin}"

fetch() {
  if command -v curl >/dev/null 2>&1; then
    if [ "$#" -eq 2 ]; then
      curl --proto '=https' --tlsv1.2 -fL "$1" -o "$2"
    else
      curl --proto '=https' --tlsv1.2 -fsSL "$1"
    fi
  elif command -v wget >/dev/null 2>&1; then
    if [ "$#" -eq 2 ]; then
      wget -qO "$2" "$1"
    else
      wget -qO- "$1"
    fi
  else
    echo "Error: curl or wget is required to install termos." >&2
    exit 1
  fi
}

os=$(uname -s)
arch=$(uname -m)

case "$os" in
  Linux)
    case "$arch" in
      x86_64|amd64) asset="linux-x86_64" ;;
      *)
        echo "No prebuilt Linux binary for $arch yet. Install with: cargo install --git https://github.com/$REPO" >&2
        exit 1
        ;;
    esac
    ;;
  Darwin)
    case "$arch" in
      arm64|aarch64) asset="macos-aarch64" ;;
      x86_64) asset="macos-x86_64" ;;
      *)
        echo "Unsupported macOS architecture: $arch" >&2
        exit 1
        ;;
    esac
    ;;
  *)
    echo "Unsupported OS: $os" >&2
    exit 1
    ;;
esac

echo "Fetching latest TermOS release..."
meta=$(fetch "https://api.github.com/repos/$REPO/releases/latest")
tag=$(printf '%s' "$meta" | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n1)
if [ -z "$tag" ]; then
  echo "Error: could not determine latest release tag from GitHub." >&2
  exit 1
fi

url="https://github.com/$REPO/releases/download/${tag}/termos-${tag}-${asset}.tar.gz"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

echo "Downloading TermOS ${tag} (${asset})..."
fetch "$url" "$tmp/termos.tar.gz"

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d ' ' -f1
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | cut -d ' ' -f1
  else
    return 1
  fi
}

if [ "${TERMOS_SKIP_VERIFY:-0}" = "1" ]; then
  echo "Warning: skipping checksum verification (TERMOS_SKIP_VERIFY=1)." >&2
else
  echo "Verifying checksum..."
  fetch "${url}.sha256" "$tmp/termos.tar.gz.sha256"
  expected=$(cut -d ' ' -f1 < "$tmp/termos.tar.gz.sha256" | head -n1)
  if ! actual=$(sha256_of "$tmp/termos.tar.gz"); then
    echo "Error: sha256sum or shasum is required to verify the download (set TERMOS_SKIP_VERIFY=1 to bypass)." >&2
    exit 1
  fi
  if [ -z "$expected" ] || [ "$expected" != "$actual" ]; then
    echo "Error: checksum mismatch for termos-${tag}-${asset}.tar.gz; refusing to install." >&2
    echo "  expected: ${expected:-<missing>}" >&2
    echo "  actual:   $actual" >&2
    exit 1
  fi
fi

mkdir -p "$INSTALL_DIR"
tar -xzf "$tmp/termos.tar.gz" -C "$tmp"
mv "$tmp/termos" "$INSTALL_DIR/termos"
chmod +x "$INSTALL_DIR/termos"

if [ "$os" = "Darwin" ] && command -v xattr >/dev/null 2>&1; then
  xattr -d com.apple.quarantine "$INSTALL_DIR/termos" 2>/dev/null || true
fi

echo "Installed $("$INSTALL_DIR/termos" --version) to $INSTALL_DIR/termos"
case ":${PATH:-}:" in
  *":$INSTALL_DIR:"*) ;;
  *)
    echo ""
    echo "Add $INSTALL_DIR to your PATH to run 'termos' from anywhere:"
    echo "  export PATH=\"$INSTALL_DIR:\$PATH\""
    ;;
esac
