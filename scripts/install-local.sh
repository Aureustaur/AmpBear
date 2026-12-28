#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

SKIP_BUILD=0
for arg in "$@"; do
  case "$arg" in
    --skip-build)
      SKIP_BUILD=1
      ;;
    -h|--help)
      echo "Usage: scripts/install-local.sh [--skip-build]"
      echo "Builds AmpBear in release mode and installs the binary, icon, and .desktop launcher locally."
      exit 0
      ;;
    *)
      echo "Unknown option: $arg" >&2
      exit 1
      ;;
  esac
done

if [ "$SKIP_BUILD" -eq 0 ]; then
  cargo build --release --locked
fi

BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
ICON_DIR="$DATA_DIR/icons/hicolor/256x256/apps"
APPS_DIR="$DATA_DIR/applications"

mkdir -p "$BIN_DIR" "$ICON_DIR" "$APPS_DIR"

# Install binary atomically so replacing a running instance never hits ETXTBSY.
BIN_DEST="$BIN_DIR/ampbear"
BIN_TMP="$BIN_DEST.tmp.$$"
install -m 0755 "$REPO_ROOT/target/release/ampbear" "$BIN_TMP"
mv -f "$BIN_TMP" "$BIN_DEST"

# Install 256x256 application icon atomically.
ICON_DEST="$ICON_DIR/ampbear.png"
ICON_TMP="$ICON_DEST.tmp.$$"
install -m 0644 "$REPO_ROOT/assets/ampbear-icon.png" "$ICON_TMP"
mv -f "$ICON_TMP" "$ICON_DEST"

# Install desktop launcher atomically.
DESKTOP_DEST="$APPS_DIR/ampbear.desktop"
DESKTOP_TMP="$DESKTOP_DEST.tmp.$$"
cat > "$DESKTOP_TMP" <<EOF
[Desktop Entry]
Type=Application
Name=AmpBear
GenericName=Audio Player
Comment=Native Rust audio player combining Winamp 5.6 Modern Classic UI with Spotify Connect and local playback
Exec=$BIN_DEST
Icon=ampbear
Terminal=false
Categories=AudioVideo;Audio;Player;
StartupWMClass=ampbear
EOF
chmod 0644 "$DESKTOP_TMP"
mv -f "$DESKTOP_TMP" "$DESKTOP_DEST"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$DATA_DIR/icons/hicolor" >/dev/null 2>&1 || true
fi

COMMIT_SHA="unknown"
if command -v git >/dev/null 2>&1 && git rev-parse --short HEAD >/dev/null 2>&1; then
  COMMIT_SHA="$(git rev-parse --short HEAD)"
fi

echo "Installed AmpBear ($("$BIN_DEST" --version)) at commit $COMMIT_SHA"
echo "  Binary:  $BIN_DEST"
echo "  Icon:    $ICON_DEST"
echo "  Desktop: $DESKTOP_DEST"
