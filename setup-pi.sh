#!/bin/bash
# Run ON the Raspberry Pi, as the user whose Sway session shows the dashboard.
# Installs the user-level systemd service + timer and runs the dashboard once.
set -e

INSTALL_DIR="${INSTALL_DIR:-$HOME/epaper-dashboard}"
UNIT_DIR="$HOME/.config/systemd/user"

[[ -f "$INSTALL_DIR/target/release/epaper-dashboard" ]] || {
    echo "Binary not found. Build first: cd $INSTALL_DIR && cargo build --release" >&2
    exit 1
}
[[ -f "$INSTALL_DIR/config.toml" ]] || {
    echo "No config.toml in $INSTALL_DIR (copy config.example.toml and fill it in)" >&2
    exit 1
}

mkdir -p "$UNIT_DIR"
cp "$INSTALL_DIR/systemd/epaper-dashboard.service" "$INSTALL_DIR/systemd/epaper-dashboard.timer" "$UNIT_DIR/"
systemctl --user daemon-reload
systemctl --user enable --now epaper-dashboard.timer
systemctl --user start epaper-dashboard.service

echo
systemctl --user list-timers epaper-dashboard.timer --no-pager
echo
echo "Run now:     systemctl --user start epaper-dashboard"
echo "Logs:        journalctl --user -u epaper-dashboard -f"
echo "Stop timer:  systemctl --user disable --now epaper-dashboard.timer"
