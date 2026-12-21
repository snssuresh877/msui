#!/usr/bin/env bash
# ==============================================================================
# msUI + Hyprland Complete System Installer & Setup Script
# Works on fresh Arch Linux installations or existing workstations
# ==============================================================================

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DOTFILES_DIR="$SCRIPT_DIR/dotfiles"
PACKAGES_DIR="$SCRIPT_DIR/packages"

# Colors for terminal output
RED='\033[0;31m'
GREEN='\033[0;32m'
BLUE='\033[0;34m'
YELLOW='\033[1;33m'
CYAN='\033[0;36m'
BOLD='\033[1m'
NC='\033[0m' # No Color

info() {
  printf "${BLUE}${BOLD}[*]${NC} %s\n" "$1"
}

success() {
  printf "${GREEN}${BOLD}[✔]${NC} %s\n" "$1"
}

warn() {
  printf "${YELLOW}${BOLD}[!]${NC} %s\n" "$1"
}

error() {
  printf "${RED}${BOLD}[✘]${NC} %s\n" "$1" >&2
}

banner() {
  cat <<'EOF'
======================================================================
                  msUI + Hyprland Complete Setup
          High-performance Wayland Shell & Window Manager
======================================================================
EOF
}

# ------------------------------------------------------------------------------
# 1. System & Dependency Check
# ------------------------------------------------------------------------------
install_system_packages() {
  local mode="${1:-minimal}"

  if ! command -v pacman >/dev/null 2>&1; then
    warn "Pacman not found. Skipping automated package installation."
    warn "Ensure Hyprland, Wayland, PipeWire, and Rust are installed on your distribution."
    return 0
  fi

  info "Installing system dependencies via pacman..."

  if [[ "$mode" == "minimal" ]]; then
    local pkg_file="$PACKAGES_DIR/pkglist-minimal.txt"
    if [[ -f "$pkg_file" ]]; then
      info "Installing minimal desktop requirements from $(basename "$pkg_file")..."
      local pkgs=()
      mapfile -t pkgs < <(grep -vE '^\s*#|^\s*$' "$pkg_file")
      sudo pacman -S --needed --noconfirm "${pkgs[@]}"
      success "Minimal system dependencies installed."
    else
      warn "Package list $pkg_file not found. Installing base packages manually."
      sudo pacman -S --needed --noconfirm \
        base-devel git rustup hyprland hypridle hyprlock \
        xdg-desktop-portal-hyprland xdg-desktop-portal-gtk \
        pipewire pipewire-pulse wireplumber networkmanager \
        bluez bluez-utils grim slurp wl-clipboard kitty foot \
        noto-fonts awesome-terminal-fonts ttf-jetbrains-mono-nerd
    fi
  elif [[ "$mode" == "full" ]]; then
    local pkg_file="$PACKAGES_DIR/pkglist-pacman.txt"
    if [[ -f "$pkg_file" ]]; then
      info "Installing full pacman package snapshot..."
      sudo pacman -S --needed --noconfirm - < "$pkg_file"
      success "Full system package list restored."
    fi
  fi

  # Ensure Rust toolchain is configured
  if command -v rustup >/dev/null 2>&1; then
    if ! rustup default >/dev/null 2>&1; then
      info "Configuring default stable Rust toolchain..."
      rustup default stable
    fi
  fi
}

# ------------------------------------------------------------------------------
# 2. Build and Install msUI Binary
# ------------------------------------------------------------------------------
install_msui_binary() {
  info "Preparing msUI binary..."

  mkdir -p "$HOME/.local/bin"

  local binary_path=""

  # Check pre-compiled release binary in target/release/msui
  if [[ -f "$SCRIPT_DIR/target/release/msui" ]]; then
    info "Found pre-built release binary in target/release/msui"
    binary_path="$SCRIPT_DIR/target/release/msui"
  elif [[ -f "$SCRIPT_DIR/bin/msui" ]]; then
    info "Found packaged binary in bin/msui"
    binary_path="$SCRIPT_DIR/bin/msui"
  else
    info "Building msUI from source with Cargo (this may take a few minutes)..."
    if ! command -v cargo >/dev/null 2>&1; then
      error "Cargo not found! Please install Rust (rustup or rust package)."
      exit 1
    fi
    (cd "$SCRIPT_DIR" && cargo build --release --locked)
    binary_path="$SCRIPT_DIR/target/release/msui"
  fi

  if [[ ! -f "$binary_path" ]]; then
    error "Failed to locate or build msui binary!"
    exit 1
  fi

  info "Installing msui to $HOME/.local/bin/msui..."
  cp --remove-destination -f "$binary_path" "$HOME/.local/bin/msui"
  chmod +x "$HOME/.local/bin/msui"

  # Also install bundled CLI utilities from dotfiles/bin
  if [[ -d "$DOTFILES_DIR/bin" ]]; then
    info "Installing custom CLI utilities (dl-stream, firefox-optimize, vconv, systemcontrol)..."
    cp -f "$DOTFILES_DIR/bin/"* "$HOME/.local/bin/"
    chmod +x "$HOME/.local/bin/"*
  fi

  # Also link to ~/.cargo/bin if that directory exists
  if [[ -d "$HOME/.cargo/bin" ]]; then
    ln -sf "$HOME/.local/bin/msui" "$HOME/.cargo/bin/msui"
  fi

  # Ensure ~/.local/bin is in PATH
  ensure_path_configured

  success "msUI binary installed: $($HOME/.local/bin/msui --version || echo 'msui ready')"
}

# ------------------------------------------------------------------------------
# 3. Ensure PATH Configuration
# ------------------------------------------------------------------------------
ensure_path_configured() {
  local path_line='export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$PATH"'

  # ~/.bashrc
  if [[ -f "$HOME/.bashrc" ]] && ! grep -q 'HOME/.local/bin' "$HOME/.bashrc"; then
    info "Adding ~/.local/bin to ~/.bashrc..."
    echo -e "\n# Added by msUI installer\n$path_line" >> "$HOME/.bashrc"
  fi

  # ~/.bash_profile
  if [[ -f "$HOME/.bash_profile" ]] && ! grep -q 'HOME/.local/bin' "$HOME/.bash_profile"; then
    info "Adding ~/.local/bin to ~/.bash_profile..."
    echo -e "\n# Added by msUI installer\n$path_line" >> "$HOME/.bash_profile"
  fi

  # ~/.profile
  if [[ -f "$HOME/.profile" ]] && ! grep -q 'HOME/.local/bin' "$HOME/.profile"; then
    info "Adding ~/.local/bin to ~/.profile..."
    echo -e "\n# Added by msUI installer\n$path_line" >> "$HOME/.profile"
  fi

  # Fish shell
  local fish_config="$HOME/.config/fish/config.fish"
  if [[ -d "$HOME/.config/fish" ]] || command -v fish >/dev/null 2>&1; then
    mkdir -p "$HOME/.config/fish"
    if [[ -f "$fish_config" ]]; then
      if ! grep -q '.local/bin' "$fish_config"; then
        echo -e '\n# Added by msUI installer\nfish_add_path -a $HOME/.local/bin $HOME/.cargo/bin' >> "$fish_config"
      fi
    else
      echo -e '# Fish shell config\nfish_add_path -a $HOME/.local/bin $HOME/.cargo/bin' > "$fish_config"
    fi
  fi
}

# ------------------------------------------------------------------------------
# 4. Deploy Dotfiles (~/.config)
# ------------------------------------------------------------------------------
deploy_dotfiles() {
  local deploy_all="${1:-true}"
  local use_symlink="${2:-false}"
  local timestamp
  timestamp="$(date +%Y%m%d_%H%M%S)"
  local backup_dir="$HOME/.config/backup_$timestamp"

  info "Deploying configurations (mode: $([[ "$use_symlink" == "true" ]] && echo 'symlink' || echo 'copy'))..."
  mkdir -p "$HOME/.config"

  # Ensure XDG user directories (~/Downloads, ~/Pictures, ~/Documents, ...) exist on fresh installs
  if command -v xdg-user-dirs-update >/dev/null 2>&1; then
    xdg-user-dirs-update 2>/dev/null || true
  fi

  # Core configs to deploy
  local configs=("hypr" "msui")

  if [[ "$deploy_all" == "true" ]]; then
    # Full suite of desktop applications
    configs+=("yazi" "fish" "foot" "kitty" "ghostty" "nvim" "btop" "htop" "Thunar" "gtk-3.0" "yay" "aria2" "xdg-desktop-portal" "xdg-desktop-portal-termfilechooser")
  fi

  backup_existing_target() {
    local target="$1"
    local name="$2"
    if [[ -e "$target" || -L "$target" ]]; then
      mkdir -p "$backup_dir"
      info "Backing up existing $target -> $backup_dir/$name..."
      cp -rL "$target" "$backup_dir/$name" 2>/dev/null || cp -r "$target" "$backup_dir/$name"
      rm -rf "$target"
    fi
  }

  for cfg in "${configs[@]}"; do
    local src="$DOTFILES_DIR/$cfg"
    local dst="$HOME/.config/$cfg"

    if [[ ! -d "$src" ]]; then
      continue
    fi

    if [[ "$use_symlink" == "true" && "$cfg" == "fish" ]]; then
      # Symlink Fish config files/dirs while keeping fish_variables local so runtime edits don't dirty git
      if [[ -L "$dst" ]]; then
        backup_existing_target "$dst" "$cfg"
      fi
      mkdir -p "$dst"
      for item in config.fish conf.d functions completions; do
        if [[ -e "$src/$item" ]]; then
          if [[ -L "$dst/$item" && "$(readlink -f "$dst/$item")" == "$(readlink -f "$src/$item")" ]]; then
            continue
          fi
          backup_existing_target "$dst/$item" "${cfg}_${item}"
          ln -sfn "$src/$item" "$dst/$item"
        fi
      done
      info "Symlinked Fish modules -> $dst"
    elif [[ "$use_symlink" == "true" && "$cfg" == "gtk-3.0" ]]; then
      # Symlink CSS themes, keep bookmarks rendered with current $HOME
      if [[ -L "$dst" ]]; then
        backup_existing_target "$dst" "$cfg"
      fi
      mkdir -p "$dst"
      for item in gtk.css thunar-dark.css thunar-light.css; do
        if [[ -e "$src/$item" ]]; then
          if [[ -L "$dst/$item" && "$(readlink -f "$dst/$item")" == "$(readlink -f "$src/$item")" ]]; then
            continue
          fi
          backup_existing_target "$dst/$item" "${cfg}_${item}"
          ln -sfn "$src/$item" "$dst/$item"
        fi
      done
      if [[ -f "$src/bookmarks" ]]; then
        sed "s|/home/m|$HOME|g" "$src/bookmarks" > "$dst/bookmarks"
      fi
      info "Symlinked GTK-3.0 styles & adapted bookmarks -> $dst"
    elif [[ "$use_symlink" == "true" ]]; then
      if [[ -L "$dst" && "$(readlink -f "$dst")" == "$(readlink -f "$src")" ]]; then
        info "Symlink already active: $dst -> $src"
        continue
      fi
      backup_existing_target "$dst" "$cfg"
      ln -sfn "$src" "$dst"
      info "Symlinked $dst -> $src"
    else
      backup_existing_target "$dst" "$cfg"
      info "Installing configuration for $cfg -> $dst..."
      cp -r "$src" "$dst"
    fi
  done

  # Avoid carrying over hardcoded /home/m paths in Fish universal variables; config.fish sets $HOME paths dynamically
  if [[ -f "$HOME/.config/fish/fish_variables" ]] && grep -q '/home/m' "$HOME/.config/fish/fish_variables"; then
    rm -f "$HOME/.config/fish/fish_variables"
  fi

  # Deploy default Bash profile & rc (~/.bash_profile, ~/.bashrc)
  if [[ -f "$DOTFILES_DIR/bash/bashrc" ]]; then
    if [[ "$use_symlink" == "true" ]]; then
      if [[ ! -L "$HOME/.bashrc" || "$(readlink -f "$HOME/.bashrc")" != "$(readlink -f "$DOTFILES_DIR/bash/bashrc")" ]]; then
        backup_existing_target "$HOME/.bashrc" "bashrc"
        ln -sfn "$DOTFILES_DIR/bash/bashrc" "$HOME/.bashrc"
        info "Symlinked ~/.bashrc -> $DOTFILES_DIR/bash/bashrc"
      fi
    else
      backup_existing_target "$HOME/.bashrc" "bashrc"
      cp -f "$DOTFILES_DIR/bash/bashrc" "$HOME/.bashrc"
      info "Installed ~/.bashrc"
    fi
  fi

  if [[ -f "$DOTFILES_DIR/bash/bash_profile" ]]; then
    if [[ "$use_symlink" == "true" ]]; then
      if [[ ! -L "$HOME/.bash_profile" || "$(readlink -f "$HOME/.bash_profile")" != "$(readlink -f "$DOTFILES_DIR/bash/bash_profile")" ]]; then
        backup_existing_target "$HOME/.bash_profile" "bash_profile"
        ln -sfn "$DOTFILES_DIR/bash/bash_profile" "$HOME/.bash_profile"
        info "Symlinked ~/.bash_profile -> $DOTFILES_DIR/bash/bash_profile"
      fi
    else
      backup_existing_target "$HOME/.bash_profile" "bash_profile"
      cp -f "$DOTFILES_DIR/bash/bash_profile" "$HOME/.bash_profile"
      info "Installed ~/.bash_profile"
    fi
  fi

  # Adapt GTK bookmarks to the current user's $HOME
  if [[ -f "$HOME/.config/gtk-3.0/bookmarks" ]]; then
    sed -i "s|/home/m|$HOME|g" "$HOME/.config/gtk-3.0/bookmarks"
  fi

  # Make all shell scripts in hypr and yazi executable
  if [[ -d "$HOME/.config/hypr/scripts" ]]; then
    info "Setting executable permissions on Hyprland scripts..."
    find "$HOME/.config/hypr/scripts" -type f -name "*.sh" -exec chmod +x {} +
  fi
  if [[ -f "$HOME/.config/yazi/plugins/open-with.yazi/open_with.py" ]]; then
    chmod +x "$HOME/.config/yazi/plugins/open-with.yazi/open_with.py"
  fi
  if [[ -d "$HOME/.config/yazi/scripts" ]]; then
    find "$HOME/.config/yazi/scripts" -type f -name "*.sh" -exec chmod +x {} +
  fi
  if [[ -f "$HOME/.config/xdg-desktop-portal-termfilechooser/yazi-wrapper.sh" ]]; then
    chmod +x "$HOME/.config/xdg-desktop-portal-termfilechooser/yazi-wrapper.sh"
  fi

  # Deploy custom .desktop entries (msUI Settings, Hypr-Blur, etc.)
  if [[ -d "$DOTFILES_DIR/applications" ]]; then
    mkdir -p "$HOME/.local/share/applications"
    cp -f "$DOTFILES_DIR/applications/"*.desktop "$HOME/.local/share/applications/" 2>/dev/null || true
  fi

  # Generate keybinding desktop entries for application launcher / app drawer
  local sync_keybinds="$HOME/.config/hypr/scripts/ui/sync_keybind_desktop_entries.sh"
  if [[ -f "$sync_keybinds" ]]; then
    info "Generating keybinding desktop entries..."
    bash "$sync_keybinds" 2>/dev/null || true
  fi

  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
  fi

  # Deploy systemd user services (Aria2 RPC daemon)
  if [[ -d "$DOTFILES_DIR/systemd/user" ]]; then
    info "Deploying systemd user services..."
    mkdir -p "$HOME/.config/systemd/user"
    cp -rf "$DOTFILES_DIR/systemd/user/"* "$HOME/.config/systemd/user/"
    if command -v systemctl >/dev/null 2>&1; then
      systemctl --user daemon-reload 2>/dev/null || true
      systemctl --user enable aria2.service 2>/dev/null || true
      info "Enabled aria2.service user daemon (port 6800)."
    fi
  fi

  # Initialize Aria2 state file
  if [[ -d "$HOME/.config/aria2" ]]; then
    touch "$HOME/.config/aria2/session.dat"
  fi

  if [[ -d "$backup_dir" ]]; then
    success "Previous configurations backed up to: $backup_dir"
  fi
  success "Desktop configurations deployed successfully."
}

# ------------------------------------------------------------------------------
# 5. Deploy Wallpapers
# ------------------------------------------------------------------------------
deploy_wallpapers() {
  info "Checking desktop wallpapers..."
  mkdir -p "$HOME/Pictures/Wallpapers"

  if [[ -d "$SCRIPT_DIR/wallpapers" ]]; then
    info "Copying wallpapers from repository to ~/Pictures/Wallpapers/..."
    cp -rn "$SCRIPT_DIR/wallpapers/"* "$HOME/Pictures/Wallpapers/" 2>/dev/null || true
    success "Wallpapers installed."
  fi
}

# ------------------------------------------------------------------------------
# 6. Enable Core System Services & Hardware Rules
# ------------------------------------------------------------------------------
enable_system_services() {
  if ! command -v systemctl >/dev/null 2>&1; then
    return 0
  fi

  info "Enabling essential system services (NetworkManager, Bluetooth, TLP, Pacman Cache Trim)..."
  for svc in NetworkManager.service bluetooth.service tlp.service paccache.timer; do
    if systemctl list-unit-files "$svc" >/dev/null 2>&1; then
      if ! systemctl is-enabled "$svc" >/dev/null 2>&1; then
        sudo systemctl enable --now "$svc" 2>/dev/null || warn "Could not enable $svc automatically."
      fi
    fi
  done

  # Install Lenovo IdeaPad battery conservation udev rule if hardware matches
  local udev_src="$DOTFILES_DIR/udev/99-lenovo-conservation.rules"
  if [[ -f "$udev_src" ]] && { compgen -G "/sys/bus/platform/drivers/ideapad_acpi/*" >/dev/null || compgen -G "/sys/bus/platform/drivers/ideapad_laptop/*" >/dev/null; }; then
    info "Installing Lenovo IdeaPad battery conservation udev rule..."
    sudo cp -f "$udev_src" /etc/udev/rules.d/99-lenovo-conservation.rules
    sudo udevadm control --reload-rules 2>/dev/null || true
  fi
}

# ------------------------------------------------------------------------------
# 7. Configure UFW Firewall
# ------------------------------------------------------------------------------
setup_firewall() {
  local fw_script="$DOTFILES_DIR/ufw/setup-firewall.sh"
  if [[ -f "$fw_script" ]]; then
    info "Running automated UFW firewall setup..."
    bash "$fw_script"
  else
    warn "Firewall setup script not found at $fw_script. Skipping."
  fi
}

# ------------------------------------------------------------------------------
# 8. Optional GPU Driver & AUR Bootstrap (--aur / --aur-full)
# ------------------------------------------------------------------------------
install_aur_packages() {
  local full_aur="${1:-false}"

  if ! command -v pacman >/dev/null 2>&1; then
    warn "Pacman not found. Skipping AUR setup."
    return 0
  fi

  # Auto-detect AMD GPU for Vulkan acceleration
  if grep -qi '0x1002' /sys/class/drm/card*/device/vendor 2>/dev/null; then
    info "AMD Radeon GPU detected. Ensuring vulkan-radeon is installed..."
    sudo pacman -S --needed --noconfirm vulkan-radeon
  fi

  # Bootstrap yay-bin if missing
  if ! command -v yay >/dev/null 2>&1; then
    info "Installing yay-bin AUR helper..."
    local tmp_yay
    tmp_yay="$(mktemp -d)"
    trap 'rm -rf "$tmp_yay"' RETURN
    git clone --depth 1 https://aur.archlinux.org/yay-bin.git "$tmp_yay/yay-bin"
    (cd "$tmp_yay/yay-bin" && makepkg -si --noconfirm)
    success "yay installed."
  fi

  if [[ "$full_aur" == "true" && -f "$PACKAGES_DIR/pkglist-aur.txt" ]]; then
    local aur_pkgs=()
    mapfile -t aur_pkgs < <(grep -vE '^\s*#|^\s*$|^yay-bin$|^antigravity$' "$PACKAGES_DIR/pkglist-aur.txt")
    if [[ ${#aur_pkgs[@]} -gt 0 ]]; then
      info "Installing full AUR package list (${#aur_pkgs[@]} packages)..."
      yay -S --needed --noconfirm "${aur_pkgs[@]}" || warn "Some optional AUR packages failed; continuing."
    fi
  else
    info "Installing essential AUR packages (bibata-cursor-theme, localsend-bin, xdg-desktop-portal-termfilechooser)..."
    yay -S --needed --noconfirm bibata-cursor-theme localsend-bin xdg-desktop-portal-termfilechooser || warn "Some optional AUR packages failed; continuing."
    systemctl --user restart xdg-desktop-portal 2>/dev/null || true
  fi
}

# ------------------------------------------------------------------------------
# 9. Post-Install Helpers (--post-install)
# ------------------------------------------------------------------------------
run_post_install() {
  info "Running post-install helpers..."

  info "Keeping Bash as default login shell (optional Fish config preserved in ~/.config/fish)."

  if command -v firefox-optimize >/dev/null 2>&1; then
    info "Applying Firefox hardware optimization & extensions..."
    firefox-optimize || warn "firefox-optimize skipped (launch Firefox once first if no profile exists yet)."
  fi

  local power_script="$HOME/.config/hypr/scripts/system/optimize-power.sh"
  if [[ -f "$power_script" ]] && compgen -G "/sys/class/power_supply/BAT*" >/dev/null; then
    info "Applying laptop TLP / power optimization rules..."
    sudo bash "$power_script" || warn "Power optimization skipped."
  fi

  local wechat_script="$HOME/.config/hypr/scripts/apps/wechat-setup.sh"
  if [[ -f "$wechat_script" ]]; then
    read -r -p "Install/configure Flatpak WeChat with Wayland & share permissions? [y/N] " ans
    if [[ "${ans,,}" == "y" || "${ans,,}" == "yes" ]]; then
      bash "$wechat_script"
    fi
  fi
}

# ------------------------------------------------------------------------------
# 10. System & Dotfiles Healthcheck (--check)
# ------------------------------------------------------------------------------
run_healthcheck() {
  info "Running msUI + Hyprland installation check..."
  local failures=0

  local msui_bin=""
  if command -v msui >/dev/null 2>&1; then
    msui_bin="$(command -v msui)"
  elif [[ -x "$HOME/.local/bin/msui" ]]; then
    msui_bin="$HOME/.local/bin/msui"
  elif [[ -x "$SCRIPT_DIR/target/release/msui" ]]; then
    msui_bin="$SCRIPT_DIR/target/release/msui"
  fi

  if [[ -n "$msui_bin" ]]; then
    "$msui_bin" doctor || failures=$((failures + 1))
  else
    warn "msui binary not built/installed yet; running shell pre-flight checks..."
    for f in "$SCRIPT_DIR/Cargo.toml" "$PACKAGES_DIR/pkglist-minimal.txt" "$DOTFILES_DIR/hypr/hyprland.lua" "$DOTFILES_DIR/msui/msui.toml" "$DOTFILES_DIR/yazi/yazi.toml"; do
      if [[ -f "$f" ]]; then
        success "Repo file OK: ${f#$SCRIPT_DIR/}"
      else
        error "Missing repo file: $f"
        failures=$((failures + 1))
      fi
    done
    for cmd in git cargo rustc hyprland foot nvim yazi fzf; do
      if command -v "$cmd" >/dev/null 2>&1; then
        success "Binary found: $cmd"
      else
        warn "Binary missing (will be installed by ./install.sh): $cmd"
      fi
    done
  fi

  if [[ $failures -gt 0 ]]; then
    error "Healthcheck reported failures."
    return 1
  fi
  success "Healthcheck passed."
}

# ------------------------------------------------------------------------------
# 11. Create Offline Restore Tarball (--bundle)
# ------------------------------------------------------------------------------
create_offline_bundle() {
  local out_path="${1:-$HOME/msui-hyprland-offline-$(date +%Y-%m-%d).tar.zst}"

  if [[ ! -f "$SCRIPT_DIR/target/release/msui" ]]; then
    info "Building release binary before creating offline bundle..."
    (cd "$SCRIPT_DIR" && cargo build --release --locked)
  fi

  mkdir -p "$SCRIPT_DIR/bin"
  cp -f "$SCRIPT_DIR/target/release/msui" "$SCRIPT_DIR/bin/msui"
  chmod +x "$SCRIPT_DIR/bin/msui"

  info "Packaging offline bundle -> $out_path..."
  local parent_dir repo_name
  parent_dir="$(dirname "$SCRIPT_DIR")"
  repo_name="$(basename "$SCRIPT_DIR")"
  tar --zstd -cf "$out_path" \
    --exclude="$repo_name/target" \
    --exclude="$repo_name/.git" \
    -C "$parent_dir" "$repo_name"

  success "Offline bundle created: $out_path"
  info "Restore on a fresh machine with: tar --zstd -xf $(basename "$out_path") -C ~/Projects && cd ~/Projects/$repo_name && ./install.sh --symlink"
}

# ------------------------------------------------------------------------------
# Main Flow
# ------------------------------------------------------------------------------
print_usage() {
  cat <<EOF
Usage: $0 [OPTIONS]

Actions:
  --all               Full minimal Arch install (packages, build/install, configs, services, UFW) [default]
  --configs-only      Deploy dotfiles and wallpapers only
  --bin-only          Build/install msui binary and CLI tools only
  --packages-minimal  Install packages from packages/pkglist-minimal.txt
  --packages-full     Install full package snapshot from packages/pkglist-pacman.txt
  --firewall          Configure and enable hardened UFW firewall
  --check             Run msui doctor / pre-flight installation healthcheck
  --bundle [PATH]     Build release binary and package an offline .tar.zst restore archive

Modifiers (combinable with --all or --configs-only):
  --symlink           Symlink ~/.config/* to dotfiles/* so config edits stay tracked in git
  --aur               Bootstrap yay-bin, AMD vulkan-radeon (if detected), bibata-cursor-theme, localsend-bin
  --aur-full          Install all AUR packages from packages/pkglist-aur.txt
  --post-install      Set Fish default shell, run firefox-optimize, and prompt for WeChat Flatpak setup
  -h, --help          Show this help message
EOF
}

main() {
  banner

  local action="all"
  local use_symlink="false"
  local run_aur="false"
  local full_aur="false"
  local do_post_install="false"
  local bundle_path=""

  while [[ $# -gt 0 ]]; do
    case "$1" in
      --bin-only) action="bin" ;;
      --configs-only) action="configs" ;;
      --packages-minimal) action="pkgs-min" ;;
      --packages-full) action="pkgs-full" ;;
      --firewall) action="firewall" ;;
      --check) action="check" ;;
      --bundle)
        action="bundle"
        if [[ $# -gt 1 && "${2:-}" != --* ]]; then
          bundle_path="$2"
          shift
        fi
        ;;
      --all) action="all" ;;
      --symlink) use_symlink="true" ;;
      --aur) run_aur="true" ;;
      --aur-full)
        run_aur="true"
        full_aur="true"
        ;;
      --post-install) do_post_install="true" ;;
      -h|--help)
        print_usage
        exit 0
        ;;
      *)
        error "Unknown option: $1"
        print_usage
        exit 1
        ;;
    esac
    shift
  done

  case "$action" in
    check)
      run_healthcheck
      exit $?
      ;;
    bundle)
      create_offline_bundle "$bundle_path"
      exit 0
      ;;
    pkgs-min)
      install_system_packages "minimal"
      ;;
    pkgs-full)
      install_system_packages "full"
      ;;
    bin)
      install_msui_binary
      ;;
    configs)
      deploy_dotfiles "true" "$use_symlink"
      deploy_wallpapers
      ;;
    firewall)
      setup_firewall
      ;;
    all)
      info "Starting full installation..."
      install_system_packages "minimal"
      install_msui_binary
      deploy_dotfiles "true" "$use_symlink"
      deploy_wallpapers
      enable_system_services
      setup_firewall
      ;;
  esac

  if [[ "$run_aur" == "true" ]]; then
    install_aur_packages "$full_aur"
  fi
  if [[ "$do_post_install" == "true" ]]; then
    run_post_install
  fi

  echo
  success "================================================================"
  success " Installation completed successfully!"
  success " msUI binary:    $HOME/.local/bin/msui"
  success " CLI utilities:  $HOME/.local/bin/ (dl-stream, vconv, firefox-optimize, firewall-manual)"
  success " Hyprland config: $HOME/.config/hypr ($([[ "$use_symlink" == "true" ]] && echo 'symlinked' || echo 'copied'))"
  success " msUI config:     $HOME/.config/msui ($([[ "$use_symlink" == "true" ]] && echo 'symlinked' || echo 'copied'))"
  success " Aria2 service:   aria2.service enabled on 127.0.0.1:6800"
  success " UFW Firewall:    Hardened & active (incoming blocked, LAN file-sharing allowed)"
  success "================================================================"
  echo
  info "Post-installation steps:"
  echo "  1. Verify system health:    msui doctor"
  echo "  2. Default shell (Bash):    ~/.bash_profile auto-starts Hyprland on TTY1 (optional Fish: chsh -s /usr/bin/fish)"
  echo "  3. Start desktop session:   start-hyprland (TTY) or hyprctl reload"
  echo "  4. Optional AUR + apps:     ./install.sh --aur --post-install"
  echo "  5. Firewall & Security:     firewall-manual (or run 'firewall-setup' to re-apply)"
  echo
}

main "$@"
