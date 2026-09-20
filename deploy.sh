#!/bin/bash
# Sync the source to the Pi and build it there (a Pi 4 builds this in ~2 min
# the first time, seconds after that). config.toml and quotes.txt on the Pi are
# left alone unless --config / --quotes are given.
set -e

SSH_HOST="${SSH_HOST:-macclassic}"
REMOTE_DIR="${REMOTE_DIR:-epaper-dashboard}"

SYNC_CONFIG=false
SYNC_QUOTES=false
SETUP=false
for arg in "$@"; do
    case $arg in
        --config) SYNC_CONFIG=true ;;
        --quotes) SYNC_QUOTES=true ;;
        --setup)  SETUP=true ;;
        -h|--help)
            echo "usage: $0 [--config] [--quotes] [--setup]"
            echo "  --config  also copy config.toml"
            echo "  --quotes  also copy quotes.txt"
            echo "  --setup   run setup-pi.sh afterwards (installs the user timer)"
            exit 0 ;;
        *) echo "unknown argument: $arg" >&2; exit 1 ;;
    esac
done

cd "$(dirname "$0")"
EXCLUDES=(--exclude target --exclude .git --exclude .DS_Store --exclude config.toml --exclude quotes.txt)
rsync -az --delete "${EXCLUDES[@]}" ./ "$SSH_HOST:$REMOTE_DIR/"
$SYNC_CONFIG && rsync -az config.toml "$SSH_HOST:$REMOTE_DIR/config.toml"
$SYNC_QUOTES && rsync -az quotes.txt "$SSH_HOST:$REMOTE_DIR/quotes.txt"

ssh "$SSH_HOST" "cd $REMOTE_DIR && \$HOME/.cargo/bin/cargo build --release 2>&1 | tail -3"

if $SETUP; then
    ssh "$SSH_HOST" "cd $REMOTE_DIR && ./setup-pi.sh"
else
    ssh "$SSH_HOST" "systemctl --user start epaper-dashboard.service 2>/dev/null && echo 'Dashboard refreshed' || echo 'Timer not installed yet: run with --setup'"
fi
