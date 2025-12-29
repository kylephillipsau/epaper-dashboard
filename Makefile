# E-Paper Dashboard - Development Makefile
# ==========================================

# Configuration (can be overridden via environment)
SSH_HOST ?= macclassic
REMOTE_DIR ?= /home/kyle/epaper-dashboard
TARGET ?= aarch64-unknown-linux-gnu

# Export for deploy.sh
export SSH_HOST
export REMOTE_DIR
export TARGET

.PHONY: help build build-release deploy deploy-all run-remote logs ssh setup clean check test status

help: ## Show this help
	@echo "E-Paper Dashboard - Development Commands"
	@echo "========================================="
	@echo ""
	@echo "Local Development:"
	@echo "  make check        - Check code without building"
	@echo "  make build        - Build debug binary (local)"
	@echo "  make build-release - Build release binary (local)"
	@echo "  make test         - Run tests"
	@echo ""
	@echo "Deployment:"
	@echo "  make deploy       - Build and deploy binary to Pi"
	@echo "  make deploy-all   - Deploy binary + config + quotes"
	@echo "  make setup        - Install systemd service on Pi"
	@echo ""
	@echo "Remote Operations:"
	@echo "  make run-remote   - Run the dashboard on the Pi (once)"
	@echo "  make logs         - Follow systemd logs on the Pi"
	@echo "  make status       - Check service status and next run"
	@echo "  make ssh          - SSH into the Pi"
	@echo ""
	@echo "Configuration:"
	@echo "  SSH_HOST=$(SSH_HOST)"
	@echo "  REMOTE_DIR=$(REMOTE_DIR)"
	@echo "  TARGET=$(TARGET)"

# === Local Development ===

check: ## Check code compiles
	cargo check

build: ## Build debug binary (local)
	cargo build

build-release: ## Build release binary (local)
	cargo build --release

test: ## Run tests
	cargo test

# === Deployment ===

deploy: ## Build and deploy binary to Pi
	./deploy.sh

deploy-all: ## Deploy binary + config + quotes
	./deploy.sh --all

deploy-config: ## Deploy only config files
	./deploy.sh --deploy-only --config --quotes

# === Remote Operations ===

setup: ## Install systemd service on Pi
	scp setup-pi.sh $(SSH_HOST):$(REMOTE_DIR)/
	ssh -t $(SSH_HOST) "chmod +x $(REMOTE_DIR)/setup-pi.sh && $(REMOTE_DIR)/setup-pi.sh"

run-remote: ## Run the dashboard on the Pi (once)
	ssh -t $(SSH_HOST) "sudo systemctl start epaper-dashboard"

logs: ## Follow systemd logs on the Pi
	ssh $(SSH_HOST) "journalctl -u epaper-dashboard -f"

ssh: ## SSH into the Pi
	ssh $(SSH_HOST)

status: ## Check service status and next run
	@echo "=== Service Status ==="
	@ssh $(SSH_HOST) "systemctl status epaper-dashboard.timer --no-pager 2>/dev/null || echo 'Timer not installed'"
	@echo ""
	@echo "=== Next Scheduled Run ==="
	@ssh $(SSH_HOST) "systemctl list-timers epaper-dashboard.timer --no-pager 2>/dev/null || echo 'No timer found'"
	@echo ""
	@echo "=== Recent Logs ==="
	@ssh $(SSH_HOST) "journalctl -u epaper-dashboard -n 20 --no-pager 2>/dev/null || echo 'No logs yet'"

# === Cleanup ===

clean: ## Clean build artifacts
	cargo clean

clean-remote: ## Remove dashboard and service from Pi
	ssh $(SSH_HOST) "sudo systemctl stop epaper-dashboard.timer 2>/dev/null || true"
	ssh $(SSH_HOST) "sudo systemctl disable epaper-dashboard.timer 2>/dev/null || true"
	ssh $(SSH_HOST) "sudo rm -f /etc/systemd/system/epaper-dashboard.service /etc/systemd/system/epaper-dashboard.timer"
	ssh $(SSH_HOST) "sudo systemctl daemon-reload"
	ssh $(SSH_HOST) "rm -rf $(REMOTE_DIR)"
