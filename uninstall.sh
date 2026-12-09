#!/usr/bin/env bash
set -euo pipefail

APP_ID="io.sysscope.SystemMonitor"
BIN_NAME="sysscope"

BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
APPS_DIR="$DATA_DIR/applications"
ICONS_DIR="$DATA_DIR/icons/hicolor/scalable/apps"

BIN_PATH="$BIN_DIR/$BIN_NAME"
DESKTOP_PATH="$APPS_DIR/$APP_ID.desktop"
ICON_PATH="$ICONS_DIR/$APP_ID.svg"

GREEN='\033[0;32m'
CYAN='\033[0;36m'
DIM='\033[2m'
BOLD='\033[1m'
RESET='\033[0m'

info() { printf "${CYAN}::${RESET} %s\n" "$*"; }
ok()   { printf "${GREEN}✓${RESET}  %s\n" "$*"; }

printf "\n${BOLD}● SYSSCOPE${RESET} ${DIM}— Uninstaller${RESET}\n\n"

REMOVED=0

if [ -e "$BIN_PATH" ]; then
    rm -f "$BIN_PATH"
    ok "Removed binary → $BIN_PATH"
    REMOVED=1
fi

if [ -e "$DESKTOP_PATH" ]; then
    rm -f "$DESKTOP_PATH"
    ok "Removed entry  → $DESKTOP_PATH"
    REMOVED=1
fi

if [ -e "$ICON_PATH" ]; then
    rm -f "$ICON_PATH"
    ok "Removed icon   → $ICON_PATH"
    REMOVED=1
fi

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q "$APPS_DIR" 2>/dev/null || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t -f "$DATA_DIR/icons/hicolor" 2>/dev/null || true
fi

if [ "$REMOVED" -eq 0 ]; then
    info "SysScope was not installed in $BIN_DIR or $APPS_DIR."
else
    printf "\n${GREEN}${BOLD}SysScope has been completely uninstalled.${RESET}\n"
fi
