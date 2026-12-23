#!/usr/bin/env bash

PAUSE_ON_EXIT=0
for arg in "$@"; do
  case "$arg" in
    --pause) PAUSE_ON_EXIT=1 ;;
  esac
done

echo "======================================="
echo "   Arch Linux System Cleanup Script"
echo "======================================="

if ! sudo -v; then
  echo ""
  echo "✖ Authentication failed or temporarily locked by pam_faillock."
  echo "  Wait ~10 minutes from the last failed attempt (or run 'faillock --user $USER' to check)."
  if [ "$PAUSE_ON_EXIT" -eq 1 ]; then
    echo ""
    read -r -p "Press Enter to close..." _
  fi
  exit 1
fi

# 1. Pacman cache (clean stale partial download dirs first, then FULL CLEAN)
echo "▶ Cleaning pacman cache..."
if [ ! -e /var/lib/pacman/db.lck ]; then
  sudo find /var/cache/pacman/pkg -maxdepth 1 -type d -name 'download-*' -exec rm -rf {} + 2>/dev/null || true
fi
sudo pacman -Sc --noconfirm

# 2. Remove orphan packages
echo "▶ Removing orphan packages..."
mapfile -t orphans < <(pacman -Qtdq 2>/dev/null || true)
if [ "${#orphans[@]}" -gt 0 ]; then
  sudo pacman -Rns --noconfirm "${orphans[@]}"
else
  echo "✔ No orphan packages found"
fi

# 3. yay / AUR cache
echo "▶ Cleaning yay cache..."
rm -rf ~/.cache/yay/*

# 4. User cache (preserve msui wallpaper/theme/clipboard state, shell & GPU shader caches)
echo "▶ Cleaning user cache (preserving desktop state)..."
if [ -d "$HOME/.cache" ]; then
  find "$HOME/.cache" -mindepth 1 -maxdepth 1 \
    ! -name 'msui' \
    ! -name 'blesh' \
    ! -name 'starship' \
    ! -name 'yazi' \
    ! -name 'fontconfig' \
    ! -name 'mesa_shader_cache*' \
    ! -name 'radv_builtin_shaders*' \
    ! -name 'nvim' \
    -exec rm -rf {} + 2>/dev/null || true
fi

# 5. Thumbnail cache
echo "▶ Cleaning thumbnails..."
rm -rf ~/.cache/thumbnails/*

# 6. Journal logs (keep last 3 days)
echo "▶ Cleaning system logs..."
sudo journalctl --vacuum-time=3d

# 7. Trash
echo "▶ Emptying trash..."
rm -rf ~/.local/share/Trash/*

# 8. Flatpak unused (if installed)
if command -v flatpak &>/dev/null; then
  echo "▶ Cleaning Flatpak..."
  flatpak uninstall --unused -y
else
  echo "✔ Flatpak not installed"
fi

# 9. Rebuild font cache
echo "▶ Rebuilding font cache..."
fc-cache -rv >/dev/null 2>&1

echo "======================================="
echo "   Cleanup completed successfully ✅"
echo "======================================="

if [ "$PAUSE_ON_EXIT" -eq 1 ]; then
  echo ""
  read -r -p "Press Enter to close..." _
fi
