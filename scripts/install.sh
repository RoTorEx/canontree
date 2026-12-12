#!/bin/sh
# Install CanonTree (`canontree`) into a self-contained home directory.
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/RoTorEx/canontree/main/scripts/install.sh | sh
#   sh scripts/install.sh [--dir <path>] [--source <dir>] [--archive <tar.gz>] [--repo <owner/repo>] [--ref <tag>] [--no-profile]

set -eu

REPO="${CANONTREE_REPO:-RoTorEx/canontree}"
INSTALL_DIR="${CANONTREE_INSTALL_DIR:-}"
SOURCE_DIR=""
ARCHIVE_PATH=""
REF=""
NO_PROFILE=0

usage() {
  cat <<'EOF'
Install CanonTree into a self-contained home directory (<dir>/bin/canontree).

Options:
  --dir <path>       Target home directory (overrides CANONTREE_INSTALL_DIR; default: ~/.canontree)
  --source <dir>     Build from a local CanonTree source checkout using cargo
  --archive <file>   Install from a pre-downloaded release .tar.gz archive
  --repo <slug>      GitHub owner/repo for release downloads (default: RoTorEx/canontree)
  --ref <tag>        Release tag to install (e.g. v0.1.0; default: latest stable release)
  --no-profile       Do not append <dir>/bin to shell profile files
  --help             Show this help and exit
EOF
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --dir)
      [ "$#" -ge 2 ] || { echo "install.sh: --dir requires a value" >&2; exit 2; }
      INSTALL_DIR="$2"
      shift 2
      ;;
    --source)
      [ "$#" -ge 2 ] || { echo "install.sh: --source requires a value" >&2; exit 2; }
      SOURCE_DIR="$2"
      shift 2
      ;;
    --archive)
      [ "$#" -ge 2 ] || { echo "install.sh: --archive requires a value" >&2; exit 2; }
      ARCHIVE_PATH="$2"
      shift 2
      ;;
    --repo)
      [ "$#" -ge 2 ] || { echo "install.sh: --repo requires a value" >&2; exit 2; }
      REPO="$2"
      shift 2
      ;;
    --ref)
      [ "$#" -ge 2 ] || { echo "install.sh: --ref requires a value" >&2; exit 2; }
      REF="$2"
      shift 2
      ;;
    --no-profile)
      NO_PROFILE=1
      shift
      ;;
    --help)
      usage
      exit 0
      ;;
    *)
      echo "install.sh: unknown argument '$1'" >&2
      usage >&2
      exit 2
      ;;
  esac
done

if [ -z "$INSTALL_DIR" ]; then
  INSTALL_DIR="$HOME/.canontree"
fi

detect_asset() {
  os="$(uname -s)"
  arch="$(uname -m)"
  case "$os:$arch" in
    Darwin:arm64|Darwin:aarch64) echo "canontree-macos-aarch64.tar.gz" ;;
    Darwin:x86_64)               echo "canontree-macos-x86_64.tar.gz" ;;
    Linux:x86_64|Linux:amd64)    echo "canontree-linux-x86_64.tar.gz" ;;
    Linux:arm64|Linux:aarch64)   echo "canontree-linux-aarch64.tar.gz" ;;
    *)
      echo "install.sh: unsupported platform ${os}/${arch}" >&2
      exit 1
      ;;
  esac
}

verify_sha256_file() {
  target_file="$1"
  asset_name="$2"
  sums_file="$3"

  expected="$(awk -v name="$asset_name" '
    {
      f = $2
      sub(/^\*/, "", f)
      n = split(f, parts, "/")
      if (parts[n] == name) { print tolower($1); exit }
    }
  ' "$sums_file")"

  if [ -z "$expected" ]; then
    echo "install.sh: missing checksum entry for $asset_name in SHA256SUMS" >&2
    exit 1
  fi

  if command -v sha256sum >/dev/null 2>&1; then
    actual="$(sha256sum "$target_file" | awk '{print tolower($1)}')"
  elif command -v shasum >/dev/null 2>&1; then
    actual="$(shasum -a 256 "$target_file" | awk '{print tolower($1)}')"
  else
    echo "install.sh: neither sha256sum nor shasum found to verify download" >&2
    exit 1
  fi

  if [ "$actual" != "$expected" ]; then
    echo "install.sh: SHA-256 mismatch for $asset_name (expected $expected, got $actual)" >&2
    exit 1
  fi
}

TMP_DIR="$(mktemp -d 2>/dev/null || mktemp -d -t canontree-install)"
cleanup() {
  rm -rf "$TMP_DIR"
}
trap cleanup EXIT INT TERM

BIN_SOURCE=""

if [ -n "$SOURCE_DIR" ]; then
  if [ ! -f "$SOURCE_DIR/Cargo.toml" ]; then
    echo "install.sh: Cargo.toml not found in --source '$SOURCE_DIR'" >&2
    exit 1
  fi
  TARGET_DIR="${CARGO_TARGET_DIR:-$TMP_DIR/target}"
  CARGO_TARGET_DIR="$TARGET_DIR" cargo build --release --locked --manifest-path "$SOURCE_DIR/Cargo.toml"
  BIN_SOURCE="$TARGET_DIR/release/canontree"
elif [ -n "$ARCHIVE_PATH" ]; then
  if [ ! -f "$ARCHIVE_PATH" ]; then
    echo "install.sh: archive not found at '$ARCHIVE_PATH'" >&2
    exit 1
  fi
  tar -xzf "$ARCHIVE_PATH" -C "$TMP_DIR"
  if [ -f "$TMP_DIR/canontree" ]; then
    BIN_SOURCE="$TMP_DIR/canontree"
  elif [ -f "$TMP_DIR/bin/canontree" ]; then
    BIN_SOURCE="$TMP_DIR/bin/canontree"
  else
    echo "install.sh: 'canontree' executable not found inside archive" >&2
    exit 1
  fi
else
  ASSET="$(detect_asset)"
  if [ -n "$REF" ]; then
    BASE_URL="https://github.com/${REPO}/releases/download/${REF}"
  else
    BASE_URL="https://github.com/${REPO}/releases/latest/download"
  fi

  ARCHIVE_DL="$TMP_DIR/$ASSET"
  SUMS_DL="$TMP_DIR/SHA256SUMS"
  curl --fail --silent --show-error --location --proto '=https' -o "$ARCHIVE_DL" "${BASE_URL}/${ASSET}"
  if curl --fail --silent --show-error --location --proto '=https' -o "$SUMS_DL" "${BASE_URL}/SHA256SUMS" 2>/dev/null; then
    verify_sha256_file "$ARCHIVE_DL" "$ASSET" "$SUMS_DL"
  fi
  tar -xzf "$ARCHIVE_DL" -C "$TMP_DIR"
  if [ -f "$TMP_DIR/canontree" ]; then
    BIN_SOURCE="$TMP_DIR/canontree"
  elif [ -f "$TMP_DIR/bin/canontree" ]; then
    BIN_SOURCE="$TMP_DIR/bin/canontree"
  else
    echo "install.sh: 'canontree' executable not found inside downloaded release" >&2
    exit 1
  fi
fi

mkdir -p "$INSTALL_DIR/bin"
STAGED_BIN="$INSTALL_DIR/bin/.canontree.new"
cp "$BIN_SOURCE" "$STAGED_BIN"
chmod 755 "$STAGED_BIN"
mv "$STAGED_BIN" "$INSTALL_DIR/bin/canontree"

# Write regular install marker file so custom home discovery works cleanly
MARKER="$INSTALL_DIR/.canontree-install"
if [ -L "$MARKER" ]; then
  rm -f "$MARKER"
fi
printf 'canontree-home=1\n' > "$MARKER"

if [ "$NO_PROFILE" -eq 0 ]; then
  EXPORT_LINE="export PATH=\"$INSTALL_DIR/bin:\$PATH\""
  case ":${PATH}:" in
    *":$INSTALL_DIR/bin:"*) ;;
    *)
      for rc in "$HOME/.zshrc" "$HOME/.bashrc" "$HOME/.profile"; do
        if [ -f "$rc" ]; then
          if ! grep -F "$INSTALL_DIR/bin" "$rc" >/dev/null 2>&1; then
            printf '\n# CanonTree\n%s\n' "$EXPORT_LINE" >> "$rc"
          fi
          break
        fi
      done
      ;;
  esac
fi

echo "Installed canontree to $INSTALL_DIR/bin/canontree"
