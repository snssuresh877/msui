#!/usr/bin/env bash
# Portal wrapper connecting xdg-desktop-portal-termfilechooser to a floating Yazi window.
set -euo pipefail

multiple="${1:-0}"
directory="${2:-0}"
save="${3:-0}"
path="${4:-$HOME/Downloads}"
out="${5:-}"

if [ -z "$out" ]; then
    exit 1
fi

export PATH="$HOME/.local/bin:$HOME/.cargo/bin:/usr/local/bin:/usr/bin:/bin"

# Build Yazi invocation args
args=(--chooser-file="$out")

if [ "$save" = "1" ]; then
    # Save dialog: ensure parent directory exists and pre-focus target folder/file
    save_dir=$(dirname "$path")
    mkdir -p "$save_dir"
    printf '%s' "$path" > "${out}.suggested" 2>/dev/null || true
    args+=("$path")
elif [ "$directory" = "1" ]; then
    args+=("$path")
else
    args+=("$path")
fi

# Launch Yazi inside a floating terminal window matching Hyprland rules.lua
if command -v foot >/dev/null 2>&1; then
    exec foot --app-id=yazi_filechooser -T "Select File — Yazi" -e yazi "${args[@]}"
elif command -v kitty >/dev/null 2>&1; then
    exec kitty --class=yazi_filechooser -T "Select File — Yazi" -e yazi "${args[@]}"
elif command -v alacritty >/dev/null 2>&1; then
    exec alacritty --class=yazi_filechooser -t "Select File — Yazi" -e yazi "${args[@]}"
else
    exit 1
fi
