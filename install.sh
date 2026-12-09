#!/usr/bin/env bash
set -euo pipefail

REPO="DenisVargaeu/sysscope"
APP_ID="io.sysscope.SystemMonitor"
BIN_NAME="sysscope"

BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
APPS_DIR="$DATA_DIR/applications"
ICONS_DIR="$DATA_DIR/icons/hicolor/scalable/apps"

BIN_PATH="$BIN_DIR/$BIN_NAME"
DESKTOP_PATH="$APPS_DIR/$APP_ID.desktop"
ICON_PATH="$ICONS_DIR/$APP_ID.svg"

RED='\033[0;31m'
GREEN='\033[0;32m'
CYAN='\033[0;36m'
DIM='\033[2m'
BOLD='\033[1m'
RESET='\033[0m'

info()  { printf "${CYAN}::${RESET} %s\n" "$*"; }
ok()    { printf "${GREEN}✓${RESET}  %s\n" "$*"; }
warn()  { printf "${RED}!${RESET}  %s\n" "$*"; }

refresh_desktop_caches() {
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database -q "$APPS_DIR" 2>/dev/null || true
    fi
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -q -t -f "$DATA_DIR/icons/hicolor" 2>/dev/null || true
    fi
}

uninstall_sysscope() {
    info "Uninstalling SysScope..."
    rm -f "$BIN_PATH" "$DESKTOP_PATH" "$ICON_PATH"
    refresh_desktop_caches
    ok "SysScope removed from $BIN_DIR and your application launcher."
    exit 0
}

FORCE_SOURCE=0
for arg in "$@"; do
    case "$arg" in
        --uninstall|-u)
            uninstall_sysscope
            ;;
        --from-source|-s)
            FORCE_SOURCE=1
            ;;
        --help|-h)
            cat <<EOF
SysScope Installer

Usage:
  curl -fsSL https://raw.githubusercontent.com/$REPO/main/install.sh | bash
  ./install.sh [options]

Options:
  --from-source, -s   Compile from source with cargo (RUSTFLAGS="-C target-cpu=native")
  --uninstall, -u     Remove SysScope binary, icon, and .desktop launcher entry
  --help, -h          Show this help message
EOF
            exit 0
            ;;
        *)
            warn "Unknown option: $arg"
            exit 1
            ;;
    esac
done

printf "\n${BOLD}● SYSSCOPE${RESET} ${DIM}— Native Linux System Monitor Installer${RESET}\n\n"

mkdir -p "$BIN_DIR" "$APPS_DIR" "$ICONS_DIR"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

# 1. Obtain binary: prefer local release build, else download latest GitHub Release, else build from source
if [ "$FORCE_SOURCE" -eq 0 ] && [ -x "./target/release/$BIN_NAME" ]; then
    info "Using local release binary (./target/release/$BIN_NAME)..."
    install -Dm755 "./target/release/$BIN_NAME" "$BIN_PATH"
elif [ "$FORCE_SOURCE" -eq 0 ] && [ "$(uname -m)" = "x86_64" ]; then
    ASSET_URL="https://github.com/$REPO/releases/latest/download/sysscope-linux-x86_64"
    info "Downloading latest prebuilt x86_64 binary from GitHub Releases..."
    if command -v curl >/dev/null 2>&1 && curl -fsSL "$ASSET_URL" -o "$TMP_DIR/$BIN_NAME"; then
        install -Dm755 "$TMP_DIR/$BIN_NAME" "$BIN_PATH"
    elif command -v wget >/dev/null 2>&1 && wget -qO "$TMP_DIR/$BIN_NAME" "$ASSET_URL"; then
        install -Dm755 "$TMP_DIR/$BIN_NAME" "$BIN_PATH"
    else
        warn "Prebuilt binary download failed — falling back to building from source..."
        FORCE_SOURCE=1
    fi
else
    FORCE_SOURCE=1
fi

if [ "$FORCE_SOURCE" -eq 1 ]; then
    if ! command -v cargo >/dev/null 2>&1; then
        warn "Rust/Cargo is required to build from source. Install rust + gtk4 + libadwaita first."
        exit 1
    fi
    if [ -f "./Cargo.toml" ] && grep -q 'name = "sysscope"' ./Cargo.toml; then
        BUILD_DIR="."
    else
        info "Cloning $REPO..."
        git clone --depth 1 "https://github.com/$REPO.git" "$TMP_DIR/repo"
        BUILD_DIR="$TMP_DIR/repo"
    fi
    info "Building optimized native release binary..."
    (cd "$BUILD_DIR" && RUSTFLAGS="-C target-cpu=native" cargo build --release)
    install -Dm755 "$BUILD_DIR/target/release/$BIN_NAME" "$BIN_PATH"
fi
ok "Installed binary → $BIN_PATH"

# 2. Install scalable SVG icon
if [ -f "./src/resources/sysscope.svg" ]; then
    install -Dm644 "./src/resources/sysscope.svg" "$ICON_PATH"
else
    ICON_URL="https://raw.githubusercontent.com/$REPO/main/src/resources/sysscope.svg"
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL "$ICON_URL" -o "$ICON_PATH"
    elif command -v wget >/dev/null 2>&1; then
        wget -qO "$ICON_PATH" "$ICON_URL"
    fi
fi
ok "Installed icon   → $ICON_PATH"

# 3. Install Freedesktop .desktop entry with explicit Exec path
cat > "$DESKTOP_PATH" <<EOF
[Desktop Entry]
Type=Application
Name=SysScope
GenericName=System Monitor
Comment=Blazingly fast, native Linux system monitor built with Rust, GTK4, and libadwaita
Exec=$BIN_PATH
Icon=$APP_ID
Terminal=false
Categories=System;Monitor;GTK;
Keywords=system;monitor;cpu;memory;ram;processes;network;disk;storage;performance;telemetry;
StartupNotify=true
StartupWMClass=$APP_ID
EOF
chmod 644 "$DESKTOP_PATH"
ok "Installed entry  → $DESKTOP_PATH"

refresh_desktop_caches

printf "\n${GREEN}${BOLD}SysScope is installed!${RESET}\n"
printf "Launch it from your application menu or run: ${BOLD}sysscope${RESET}\n"

case ":$PATH:" in
    *":$BIN_DIR:"*) ;;
    *)
        printf "\n${DIM}Note: Add $BIN_DIR to your PATH to launch from terminal:${RESET}\n"
        printf "  export PATH=\"\$HOME/.local/bin:\$PATH\"\n"
        ;;
esac
