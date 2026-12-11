# msUI + Hyprland Complete System Restore & Installation Guide

This guide describes how to replicate and restore your complete **msUI + Hyprland** desktop environment onto any new Arch Linux computer or freshly formatted system.

---

## ⚡ Method 1: Restore via Git (Recommended for Online Installs)

If your new system has internet access:

### 1. Install Base Git & Clone msUI
```bash
sudo pacman -S --needed base-devel git
git clone https://github.com/snssuresh877/msui.git ~/Projects/msui
cd ~/Projects/msui
```
*(If SSH keys are not yet configured on the new machine, HTTPS works out of the box.)*

### 2. Run the Turnkey Installer (Recommended: Symlink Mode)
```bash
./install.sh --symlink --aur --post-install
```

*(Or without AUR/post-install helpers first: `./install.sh --symlink`, then verify anytime with `msui doctor`.)*

If Fish isn't already your login shell, set it so TTY1 auto-launches `start-hyprland`:
```bash
chsh -s /usr/bin/fish
```

On an existing machine, to finish `.svg` preview and Yazi system file-picker portal setup:
```bash
yay -S --needed resvg xdg-desktop-portal-termfilechooser && systemctl --user restart xdg-desktop-portal
```

The script will automatically:
1. Install minimal Arch packages from `packages/pkglist-minimal.txt` (Hyprland, PipeWire, NetworkManager, Bluetooth, TLP, Yazi + LibreOffice/poppler previews, Neovim, Fish, fonts, Mesa/Vulkan).
2. Build or install the high-performance `msui` binary and CLI utilities (`dl-stream`, `firefox-optimize`, `vconv`, `systemcontrol`) directly to `~/.local/bin/`.
3. Configure `PATH` across `.bashrc`, `.bash_profile`, `.profile`, and `fish`.
4. Symlink (`--symlink`) or copy all desktop configurations (`~/.config/hypr`, `~/.config/msui`, `yazi`, `fish`, `foot`, `kitty`, `gtk-3.0`, etc.) while creating safety backups of existing configurations.
5. Deploy and enable `NetworkManager`, `bluetooth`, `tlp`, `ufw`, and user `aria2.service` on port 6800.
6. Deploy wallpapers to `~/Pictures/Wallpapers/` and Lenovo conservation udev rule (when detected).
7. Set executable permissions on all Hyprland and Yazi scripts.

---

## 💾 Method 2: Offline / USB Pendrive Restore (Tarball Archive)

If you copied `msui-hyprland-complete-backup-YYYY-MM-DD.tar.zst` to a USB drive:

### 1. Mount USB Drive & Extract
```bash
# Example if your USB is mounted at /run/media/$USER/VENTOY:
tar --zstd -xvf /run/media/$USER/VENTOY/msui-hyprland-complete-backup-*.tar.zst -C ~
cd ~/Projects/msui
```

### 2. Run Installer
```bash
./install.sh
```
*(Because the archive includes the pre-compiled `msui` binary in `bin/msui`, installation takes under 10 seconds without needing to recompile Rust!)*

---

## 🚀 Starting Your Desktop Session

After running `./install.sh`:

1. **From Linux TTY Console**:
   ```bash
   exec Hyprland
   ```
2. **From Login Manager (SDDM / GDM / Ly)**:
   Select **Hyprland** and log in.
3. msUI Status Bar, Wallpaper Daemon, and PolicyKit Agent will automatically start via Hyprland's `autostart.lua`.

---

## 🌐 Browser & Aria2 Extension Setup

To deploy the low-RAM / AMD VA-API hardware accelerated profile and bundled extensions (**Aria2 Integration**, **The Stream Detector**, and **uBlock Origin**) across all Firefox profiles:

```bash
firefox-optimize
```

* **Aria2 Integration:** Connects directly to `http://127.0.0.1:6800/jsonrpc` with **zero** external scripts or NodeJS required. Right-click any link to download with Aria2.
* **The Stream Detector:** Intercepts HLS (`.m3u8`) and DASH video streams for one-click downloading with `dl-stream`.
* **uBlock Origin:** Cuts RAM and CPU usage on Wayland by stripping ads and trackers.

For complete documentation, run `firefox-optimize --manual` or view [Firefox Extensions Manual](dotfiles/docs/firefox-extensions-manual.md).

---

## 🛠️ Installer Command Line Options

The `install.sh` script supports modular flags if you only want to update specific parts:

| Command | Action |
|---|---|
| `./install.sh` or `./install.sh --all` | Complete end-to-end minimal Arch setup |
| `./install.sh --symlink` | Symlink `~/.config/*` to `dotfiles/*` so edits stay tracked in git |
| `./install.sh --aur` / `--aur-full` | Bootstrap `yay-bin`, AMD `vulkan-radeon`, and AUR packages |
| `./install.sh --post-install` | Set Fish default shell, run `firefox-optimize`, optional WeChat setup |
| `./install.sh --check` / `msui doctor` | Healthcheck for Wayland, services, dotfiles, and binaries |
| `./install.sh --bundle [PATH]` | Build release binary & create an offline `.tar.zst` restore archive |
| `./install.sh --bin-only` | Compiles/installs `msui` binary only to `~/.local/bin/msui` |
| `./install.sh --configs-only` | Deploys desktop configs (`hypr`, `msui`, `yazi`, terminal, shell) |
| `./install.sh --packages-minimal` | Installs minimal desktop packages from `packages/pkglist-minimal.txt` |
| `./install.sh --packages-full` | Restores the complete snapshot from `packages/pkglist-pacman.txt` |

---

## 📂 Backup & Config Structure

- **Repository**: `~/Projects/msui`
- **Active msUI Binary**: `~/.local/bin/msui`
- **Hyprland Configuration**: `~/.config/hypr/` (managed via Lua modules and direct socket dispatch)
- **msUI Configuration**: `~/.config/msui/msui.toml`
- **System Package Snapshot**: `packages/pkglist-pacman.txt` and `packages/pkglist-aur.txt`
- **Wallpapers**: `~/Pictures/Wallpapers/`
