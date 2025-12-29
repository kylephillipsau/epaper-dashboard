#!/bin/bash
set -e

# Configuration
SSH_HOST="${SSH_HOST:-macclassic}"
REMOTE_DIR="${REMOTE_DIR:-/home/kyle/epaper-dashboard}"
BINARY_NAME="epaper-dashboard"

# Rust target for Raspberry Pi
# aarch64-unknown-linux-gnu = 64-bit Pi OS (Pi 3/4/5)
# armv7-unknown-linux-gnueabihf = 32-bit Pi OS (Pi 2/3/4)
TARGET="${TARGET:-aarch64-unknown-linux-gnu}"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

info() { echo -e "${GREEN}[INFO]${NC} $1"; }
warn() { echo -e "${YELLOW}[WARN]${NC} $1"; }
error() { echo -e "${RED}[ERROR]${NC} $1"; exit 1; }

# Build method: "cross" (recommended) or "cargo"
# cross uses Docker and works reliably on any platform
BUILD_METHOD="${BUILD_METHOD:-auto}"

# Parse arguments
SYNC_CONFIG=false
SYNC_QUOTES=false
BUILD_ONLY=false
DEPLOY_ONLY=false

while [[ $# -gt 0 ]]; do
    case $1 in
        --config)
            SYNC_CONFIG=true
            shift
            ;;
        --quotes)
            SYNC_QUOTES=true
            shift
            ;;
        --all)
            SYNC_CONFIG=true
            SYNC_QUOTES=true
            shift
            ;;
        --build-only)
            BUILD_ONLY=true
            shift
            ;;
        --deploy-only)
            DEPLOY_ONLY=true
            shift
            ;;
        --target)
            TARGET="$2"
            shift 2
            ;;
        --cross)
            BUILD_METHOD="cross"
            shift
            ;;
        --cargo)
            BUILD_METHOD="cargo"
            shift
            ;;
        --remote)
            BUILD_METHOD="remote"
            shift
            ;;
        --help|-h)
            echo "Usage: $0 [OPTIONS]"
            echo ""
            echo "Options:"
            echo "  --config       Also sync config.toml"
            echo "  --quotes       Also sync quotes.txt"
            echo "  --all          Sync config.toml and quotes.txt"
            echo "  --build-only   Only build, don't deploy"
            echo "  --deploy-only  Only deploy (skip build)"
            echo "  --target TARGET  Set Rust target (default: aarch64-unknown-linux-gnu)"
            echo "  --cross        Use cross for building (Docker-based)"
            echo "  --cargo        Use cargo directly (requires cross-compiler toolchain)"
            echo "  --remote       Build on the Pi itself (simplest, recommended)"
            echo ""
            echo "Environment variables:"
            echo "  SSH_HOST       SSH host to deploy to (default: macclassic)"
            echo "  REMOTE_DIR     Remote directory (default: /home/pi/epaper-dashboard)"
            echo "  TARGET         Rust cross-compile target"
            echo "  BUILD_METHOD   'cross', 'cargo', 'remote', or 'auto' (default: auto)"
            exit 0
            ;;
        *)
            error "Unknown option: $1"
            ;;
    esac
done

# Determine build method
select_build_method() {
    if [[ "$BUILD_METHOD" == "cross" ]]; then
        if ! command -v cross &> /dev/null; then
            error "cross not installed. Run: cargo install cross --git https://github.com/cross-rs/cross"
        fi
        echo "cross"
    elif [[ "$BUILD_METHOD" == "cargo" ]]; then
        echo "cargo"
    elif [[ "$BUILD_METHOD" == "remote" ]]; then
        echo "remote"
    else
        # Auto-detect: default to remote (most reliable)
        echo "remote"
    fi
}

# Ensure cross-compilation target is installed (for cargo builds)
ensure_target() {
    if ! rustup target list --installed | grep -q "$TARGET"; then
        warn "Target $TARGET not installed. Installing..."
        rustup target add "$TARGET"
    fi
}

# Sync source code to Pi for remote builds
sync_source() {
    info "Syncing source code to $SSH_HOST:$REMOTE_DIR..."

    # Create remote directory
    ssh "$SSH_HOST" "mkdir -p $REMOTE_DIR"

    # Sync source files (excluding target dir and config)
    rsync -avz --progress \
        --exclude 'target/' \
        --exclude '.git/' \
        --exclude 'config.toml' \
        --include 'Cargo.toml' \
        --include 'Cargo.lock' \
        --include 'src/***' \
        --include 'fonts/***' \
        --include 'it8951/***' \
        --include 'systemd/***' \
        --include 'quotes.txt' \
        --exclude '*' \
        ./ "$SSH_HOST:$REMOTE_DIR/"

    info "Source synced"
}

# Build on the Pi remotely
build_remote() {
    info "Building on $SSH_HOST (this may take a while first time)..."

    # Sync source first
    sync_source

    # Check if Rust is installed on Pi
    if ! ssh "$SSH_HOST" "command -v cargo" &>/dev/null; then
        warn "Rust not installed on Pi. Installing..."
        ssh "$SSH_HOST" "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y"
        ssh "$SSH_HOST" "source ~/.cargo/env"
    fi

    # Build on Pi
    ssh -t "$SSH_HOST" "cd $REMOTE_DIR && source ~/.cargo/env 2>/dev/null; cargo build --release"

    info "Remote build complete"
}

# Build for the target (local cross-compilation)
build_local() {
    local method=$1
    info "Building for $TARGET using $method..."

    if [[ "$method" == "cross" ]]; then
        # Check Docker is running
        if ! docker info &> /dev/null; then
            error "Docker is not running. Start Docker Desktop first."
        fi
        CROSS_CUSTOM_TOOLCHAIN=1 cross build --release --target "$TARGET"
    else
        # Using cargo directly - need cross-compiler
        ensure_target
        case $TARGET in
            aarch64-unknown-linux-gnu)
                if ! command -v aarch64-linux-gnu-gcc &> /dev/null; then
                    error "aarch64-linux-gnu-gcc not found. Either:
  1. Use --remote to build on the Pi
  2. Install cross: cargo install cross --git https://github.com/cross-rs/cross
  3. Or install toolchain: brew tap messense/macos-cross-toolchains && brew install aarch64-unknown-linux-gnu"
                fi
                export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc
                ;;
            armv7-unknown-linux-gnueabihf)
                if ! command -v arm-linux-gnueabihf-gcc &> /dev/null; then
                    error "arm-linux-gnueabihf-gcc not found. Use --remote instead."
                fi
                export CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABIHF_LINKER=arm-linux-gnueabihf-gcc
                ;;
        esac
        cargo build --release --target "$TARGET"
    fi

    BINARY_PATH="target/$TARGET/release/$BINARY_NAME"
    if [[ -f "$BINARY_PATH" ]]; then
        info "Build successful: $BINARY_PATH"
        ls -lh "$BINARY_PATH"
    else
        error "Build failed - binary not found"
    fi
}

# Main build function
build() {
    local method=$(select_build_method)

    if [[ "$method" == "remote" ]]; then
        build_remote
    else
        build_local "$method"
    fi
}

# Deploy to the Pi
deploy() {
    local method=$(select_build_method)

    if [[ "$method" == "remote" ]]; then
        # For remote builds, binary is already on Pi in target/release/
        info "Setting up deployment on $SSH_HOST..."

        # Copy binary from build location to main dir
        ssh "$SSH_HOST" "cd $REMOTE_DIR && cp target/release/$BINARY_NAME ./"

        # Optionally copy config
        if [[ "$SYNC_CONFIG" == "true" ]]; then
            if [[ -f "config.toml" ]]; then
                info "Copying config.toml..."
                rsync -avz --progress config.toml "$SSH_HOST:$REMOTE_DIR/"
            else
                warn "config.toml not found locally"
            fi
        fi

        # Optionally copy quotes (already synced during build, but allow override)
        if [[ "$SYNC_QUOTES" == "true" ]]; then
            if [[ -f "quotes.txt" ]]; then
                info "Copying quotes.txt..."
                rsync -avz --progress quotes.txt "$SSH_HOST:$REMOTE_DIR/"
            fi
        fi
    else
        # For local cross-compilation, copy binary to Pi
        info "Deploying to $SSH_HOST:$REMOTE_DIR..."

        # Create remote directory if it doesn't exist
        ssh "$SSH_HOST" "mkdir -p $REMOTE_DIR/fonts"

        # Copy the binary
        BINARY_PATH="target/$TARGET/release/$BINARY_NAME"
        if [[ ! -f "$BINARY_PATH" ]]; then
            error "Binary not found at $BINARY_PATH. Run build first."
        fi

        info "Copying binary..."
        rsync -avz --progress "$BINARY_PATH" "$SSH_HOST:$REMOTE_DIR/"

        # Copy fonts
        info "Copying fonts..."
        rsync -avz --progress fonts/ "$SSH_HOST:$REMOTE_DIR/fonts/"

        # Optionally copy config
        if [[ "$SYNC_CONFIG" == "true" ]]; then
            if [[ -f "config.toml" ]]; then
                info "Copying config.toml..."
                rsync -avz --progress config.toml "$SSH_HOST:$REMOTE_DIR/"
            else
                warn "config.toml not found locally"
            fi
        fi

        # Optionally copy quotes
        if [[ "$SYNC_QUOTES" == "true" ]]; then
            if [[ -f "quotes.txt" ]]; then
                info "Copying quotes.txt..."
                rsync -avz --progress quotes.txt "$SSH_HOST:$REMOTE_DIR/"
            else
                warn "quotes.txt not found locally"
            fi
        fi
    fi

    info "Deployment complete!"
    echo ""
    info "To run manually on the Pi:"
    echo "  ssh $SSH_HOST"
    echo "  cd $REMOTE_DIR"
    echo "  sudo ./$BINARY_NAME"
}

# Main
cd "$(dirname "$0")"

if [[ "$DEPLOY_ONLY" == "true" ]]; then
    deploy
elif [[ "$BUILD_ONLY" == "true" ]]; then
    build
else
    build
    deploy
fi
