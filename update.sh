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
YELLOW='\033[0;33m'
DIM='\033[2m'
BOLD='\033[1m'
RESET='\033[0m'

info() { printf "${CYAN}::${RESET} %s\n" "$*"; }
ok()   { printf "${GREEN}✓${RESET}  %s\n" "$*"; }
warn() { printf "${YELLOW}!${RESET}  %s\n" "$*"; }
err()  { printf "${RED}✗${RESET}  %s\n" "$*" >&2; }

FORCE=0
FROM_SOURCE=0

for arg in "$@"; do
    case "$arg" in
        --force|-f)
            FORCE=1
            ;;
        --from-source|-s)
            FROM_SOURCE=1
            ;;
        --help|-h)
            cat <<EOF
SysScope Updater

Usage:
  curl -fsSL https://raw.githubusercontent.com/$REPO/main/update.sh | bash
  ./update.sh [options]

Options:
  --force, -f         Reinstall even if already on the latest version
  --from-source, -s   Rebuild latest main from source with -C target-cpu=native
  --help, -h          Show this help message
EOF
            exit 0
            ;;
        *)
            err "Unknown option: $arg"
            exit 1
            ;;
    esac
done

fetch_text() {
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL "$1"
    elif command -v wget >/dev/null 2>&1; then
        wget -qO- "$1"
    else
        err "Neither curl nor wget is installed."
        exit 1
    fi
}

download_file() {
    local url="$1" dest="$2"
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL "$url" -o "$dest"
    elif command -v wget >/dev/null 2>&1; then
        wget -qO "$dest" "$url"
    else
        err "Neither curl nor wget is installed."
        exit 1
    fi
}

printf "\n${BOLD}● SYSSCOPE${RESET} ${DIM}— Updater${RESET}\n\n"

# 1. Detect currently installed version
CURRENT_VER=""
if [ -x "$BIN_PATH" ]; then
    CURRENT_RAW="$("$BIN_PATH" -V 2>/dev/null || true)"
    CURRENT_VER="$(printf '%s' "$CURRENT_RAW" | sed -n 's/.*\(v[0-9][0-9.]*\).*/\1/p')"
    if [ -n "$CURRENT_VER" ]; then
        info "Installed version : $CURRENT_VER"
    else
        info "Installed binary  : $BIN_PATH (legacy / pre-versioning)"
    fi
else
    warn "SysScope is not installed yet — performing a fresh install."
fi

# 2. Query latest GitHub Release tag
LATEST_TAG="$(fetch_text "https://api.github.com/repos/$REPO/releases/latest" \
    | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)"

if [ -z "$LATEST_TAG" ]; then
    err "Could not query latest release from GitHub."
    exit 1
fi
info "Latest release    : $LATEST_TAG"

if [ "$FORCE" -eq 0 ] && [ "$FROM_SOURCE" -eq 0 ] && [ "$CURRENT_VER" = "$LATEST_TAG" ]; then
    ok "SysScope is already up to date ($LATEST_TAG). Use --force to reinstall."
    exit 0
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT
mkdir -p "$BIN_DIR" "$APPS_DIR" "$ICONS_DIR"

# 3. Download & verify prebuilt release binary (or build from source)
if [ "$FROM_SOURCE" -eq 0 ] && [ "$(uname -m)" = "x86_64" ]; then
    BASE_URL="https://github.com/$REPO/releases/download/$LATEST_TAG"
    info "Downloading $LATEST_TAG prebuilt x86_64 binary..."
    if download_file "$BASE_URL/sysscope-linux-x86_64" "$TMP_DIR/$BIN_NAME"; then
        # Verify SHA-256 checksum if SHA256SUMS.txt & sha256sum are available
        if command -v sha256sum >/dev/null 2>&1 \
            && download_file "$BASE_URL/SHA256SUMS.txt" "$TMP_DIR/SHA256SUMS.txt" 2>/dev/null; then
            EXPECTED="$(awk '/sysscope-linux-x86_64$/ { print $1 }' "$TMP_DIR/SHA256SUMS.txt" | head -n 1)"
            ACTUAL="$(sha256sum "$TMP_DIR/$BIN_NAME" | awk '{ print $1 }')"
            if [ -n "$EXPECTED" ] && [ "$EXPECTED" != "$ACTUAL" ]; then
                err "SHA-256 checksum mismatch! Expected $EXPECTED, got $ACTUAL."
                exit 1
            fi
            ok "Verified SHA-256 checksum"
        fi
        install -Dm755 "$TMP_DIR/$BIN_NAME" "$BIN_PATH"
    else
        warn "Prebuilt binary unavailable for $LATEST_TAG — falling back to source build..."
        FROM_SOURCE=1
    fi
else
    FROM_SOURCE=1
fi

if [ "$FROM_SOURCE" -eq 1 ]; then
    if ! command -v cargo >/dev/null 2>&1; then
        err "Rust/Cargo is required to build from source."
        exit 1
    fi
    info "Cloning $REPO ($LATEST_TAG)..."
    git clone --depth 1 --branch "$LATEST_TAG" "https://github.com/$REPO.git" "$TMP_DIR/repo" \
        || git clone --depth 1 "https://github.com/$REPO.git" "$TMP_DIR/repo"
    info "Compiling optimized native release binary..."
    (cd "$TMP_DIR/repo" && RUSTFLAGS="-C target-cpu=native" cargo build --release)
    install -Dm755 "$TMP_DIR/repo/target/release/$BIN_NAME" "$BIN_PATH"
fi

# 4. Refresh SVG icon and .desktop entry
download_file "https://raw.githubusercontent.com/$REPO/main/src/resources/sysscope.svg" "$ICON_PATH" || true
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

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q "$APPS_DIR" 2>/dev/null || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t -f "$DATA_DIR/icons/hicolor" 2>/dev/null || true
fi

NEW_VER="$("$BIN_PATH" -V 2>/dev/null || echo "SysScope $LATEST_TAG")"
ok "Updated successfully → $NEW_VER"
