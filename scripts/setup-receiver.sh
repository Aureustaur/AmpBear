#!/usr/bin/env bash
set -euo pipefail

if ! command -v librespot >/dev/null 2>&1; then
  echo "librespot is not installed. On Arch/CachyOS run:" >&2
  echo "  sudo pacman -S librespot" >&2
  exit 1
fi

LIBRESPOT_BIN="$(command -v librespot)"
CACHE_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/ampbear/receiver"
UNIT_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"
UNIT_PATH="$UNIT_DIR/ampbear-receiver.service"

mkdir -p "$CACHE_DIR" "$UNIT_DIR"
chmod 0700 "$CACHE_DIR"

cat > "$UNIT_PATH" <<EOF
[Unit]
Description=AmpBear Headless Spotify Connect Receiver (librespot)
After=network-online.target sound.target
Wants=network-online.target

[Service]
Environment=XDG_RUNTIME_DIR=/run/user/%U
ExecStart=$LIBRESPOT_BIN --name AmpBear --device-type computer --bitrate 320 --backend pulseaudio --initial-volume 85 --volume-ctrl cubic --cache $CACHE_DIR --disable-audio-cache --enable-oauth --oauth-port 5588
Restart=on-failure
RestartSec=3

[Install]
WantedBy=default.target
EOF

echo "Installed systemd user unit: $UNIT_PATH"
echo "Run once in a terminal to complete initial OAuth login:"
echo "  $LIBRESPOT_BIN --name AmpBear --device-type computer --bitrate 320 --backend pulseaudio --initial-volume 85 --volume-ctrl cubic --cache $CACHE_DIR --disable-audio-cache --enable-oauth --oauth-port 5588"
echo "Then enable & start as a background user service:"
echo "  systemctl --user daemon-reload && systemctl --user enable --now ampbear-receiver.service"
