#!/bin/bash
# Run this script ON the Raspberry Pi to set up the systemd service
set -e

INSTALL_DIR="${INSTALL_DIR:-/home/kyle/epaper-dashboard}"
BINARY_NAME="epaper-dashboard"
SERVICE_NAME="epaper-dashboard"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

info() { echo -e "${GREEN}[INFO]${NC} $1"; }
warn() { echo -e "${YELLOW}[WARN]${NC} $1"; }
error() { echo -e "${RED}[ERROR]${NC} $1"; exit 1; }

# Check if running as root for systemd operations
check_root() {
    if [[ $EUID -ne 0 ]]; then
        warn "Not running as root. Will use sudo for systemd operations."
        SUDO="sudo"
    else
        SUDO=""
    fi
}

# Check if running on Pi
check_pi() {
    if [[ ! -f /proc/device-tree/model ]] || ! grep -q "Raspberry Pi" /proc/device-tree/model 2>/dev/null; then
        warn "This doesn't appear to be a Raspberry Pi. Continuing anyway..."
    fi
}

# Check if binary exists
check_binary() {
    if [[ ! -f "$INSTALL_DIR/$BINARY_NAME" ]]; then
        error "Binary not found at $INSTALL_DIR/$BINARY_NAME. Deploy first!"
    fi
}

# Install systemd service and timer
install_systemd() {
    info "Installing systemd service and timer..."

    # Check if systemd directory exists in install dir
    if [[ ! -d "$INSTALL_DIR/systemd" ]]; then
        error "systemd directory not found at $INSTALL_DIR/systemd. Make sure to deploy first."
    fi

    # Copy service files
    $SUDO cp "$INSTALL_DIR/systemd/$SERVICE_NAME.service" /etc/systemd/system/
    $SUDO cp "$INSTALL_DIR/systemd/$SERVICE_NAME.timer" /etc/systemd/system/

    # Reload systemd
    $SUDO systemctl daemon-reload

    # Enable and start the timer
    $SUDO systemctl enable "$SERVICE_NAME.timer"
    $SUDO systemctl start "$SERVICE_NAME.timer"

    info "Systemd timer enabled and started"
}

# Run the dashboard once to verify it works
test_run() {
    info "Running dashboard once to verify..."
    $SUDO "$INSTALL_DIR/$BINARY_NAME" && info "Test run successful!" || warn "Test run failed - check config"
}

# Show status
show_status() {
    echo ""
    info "Service status:"
    $SUDO systemctl status "$SERVICE_NAME.timer" --no-pager || true
    echo ""
    info "Next scheduled runs:"
    $SUDO systemctl list-timers "$SERVICE_NAME.timer" --no-pager || true
}

# Main
main() {
    check_root
    check_pi
    check_binary

    echo ""
    echo "E-Paper Dashboard Setup"
    echo "========================"
    echo ""

    install_systemd

    echo ""
    read -p "Run the dashboard now to test? [Y/n] " -n 1 -r
    echo
    if [[ ! $REPLY =~ ^[Nn]$ ]]; then
        test_run
    fi

    show_status

    echo ""
    info "Setup complete!"
    echo ""
    echo "Useful commands:"
    echo "  Run now:           sudo systemctl start $SERVICE_NAME"
    echo "  View logs:         journalctl -u $SERVICE_NAME -f"
    echo "  Check timer:       systemctl list-timers $SERVICE_NAME.timer"
    echo "  Disable:           sudo systemctl disable $SERVICE_NAME.timer"
    echo "  Stop timer:        sudo systemctl stop $SERVICE_NAME.timer"
}

main "$@"
