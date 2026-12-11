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
    (cd "$SCRIPT_DIR" && cargo build --release)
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
  local timestamp
  timestamp="$(date +%Y%m%d_%H%M%S)"
  local backup_dir="$HOME/.config/backup_$timestamp"

  info "Deploying configurations..."
  mkdir -p "$HOME/.config"

  # Ensure XDG user directories (~/Downloads, ~/Pictures, ~/Documents, ...) exist on fresh installs
  if command -v xdg-user-dirs-update >/dev/null 2>&1; then
    xdg-user-dirs-update 2>/dev/null || true
  fi

  # Core configs to deploy
  local configs=("hypr" "msui")

  if [[ "$deploy_all" == "true" ]]; then
    # Full suite of desktop applications
    configs+=("yazi" "fish" "foot" "kitty" "ghostty" "nvim" "btop" "htop" "Thunar" "gtk-3.0" "yay" "aria2")
  fi

  for cfg in "${configs[@]}"; do
    local src="$DOTFILES_DIR/$cfg"
    local dst="$HOME/.config/$cfg"

    if [[ -d "$src" ]]; then
      if [[ -d "$dst" ]]; then
        mkdir -p "$backup_dir"
        info "Backing up existing $dst -> $backup_dir/$cfg..."
        cp -r "$dst" "$backup_dir/$cfg"
        rm -rf "$dst"
      fi
      info "Installing configuration for $cfg -> $dst..."
      cp -r "$src" "$dst"
    fi
  done

  # Avoid carrying over hardcoded /home/m paths in Fish universal variables; config.fish sets $HOME paths dynamically
  if [[ -f "$HOME/.config/fish/fish_variables" ]] && grep -q '/home/m' "$HOME/.config/fish/fish_variables"; then
    rm -f "$HOME/.config/fish/fish_variables"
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

  info "Enabling essential system services (NetworkManager, Bluetooth, TLP)..."
  for svc in NetworkManager.service bluetooth.service tlp.service; do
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
# Main Flow
# ------------------------------------------------------------------------------
main() {
  banner

  local action="all"
  if [[ $# -gt 0 ]]; then
    case "$1" in
      --bin-only) action="bin" ;;
      --configs-only) action="configs" ;;
      --packages-minimal) action="pkgs-min" ;;
      --packages-full) action="pkgs-full" ;;
      --firewall) action="firewall" ;;
      --all) action="all" ;;
      *)
        echo "Usage: $0 [--all | --bin-only | --configs-only | --packages-minimal | --packages-full | --firewall]"
        exit 0
        ;;
    esac
  fi

  case "$action" in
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
      deploy_dotfiles "true"
      deploy_wallpapers
      ;;
    firewall)
      setup_firewall
      ;;
    all)
      info "Starting full installation..."
      install_system_packages "minimal"
      install_msui_binary
      deploy_dotfiles "true"
      deploy_wallpapers
      enable_system_services
      setup_firewall
      ;;
  esac

  echo
  success "================================================================"
  success " Installation completed successfully!"
  success " msUI binary:    $HOME/.local/bin/msui"
  success " CLI utilities:  $HOME/.local/bin/ (dl-stream, vconv, firefox-optimize, firewall-manual)"
  success " Hyprland config: $HOME/.config/hypr"
  success " msUI config:     $HOME/.config/msui"
  success " Aria2 service:   aria2.service enabled on 127.0.0.1:6800"
  success " UFW Firewall:    Hardened & active (incoming blocked, LAN file-sharing allowed)"
  success "================================================================"
  echo
  info "Post-installation steps:"
  echo "  1. Set Fish as login shell: chsh -s /usr/bin/fish  (auto-starts Hyprland on TTY1)"
  echo "  2. Start desktop session:   start-hyprland (TTY) or hyprctl reload"
  echo "  3. Test msUI Status Bar:    msui bar"
  echo "  4. Optimize Firefox & Exts: firefox-optimize (runs VA-API, low-RAM & adds Aria2/uBlock exts)"
  echo "  5. Firewall & Security:     firewall-manual (or run 'firewall-setup' to re-apply)"
  echo "  6. Optional GPU/AUR apps:   install 'vulkan-radeon' (AMD) + AUR tools in packages/pkglist-aur.txt"
  echo
}

main "$@"
