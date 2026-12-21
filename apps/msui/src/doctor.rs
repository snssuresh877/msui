//! System & environment diagnostics for `msui doctor`.

use msui_core::ipc::{IpcClient, IpcCommand};
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CheckStatus {
    Ok,
    Warn,
    Fail,
}

#[derive(Default)]
struct DoctorSummary {
    ok: usize,
    warn: usize,
    fail: usize,
}

impl DoctorSummary {
    fn record(&mut self, status: CheckStatus, label: &str, detail: &str) {
        let tag = match status {
            CheckStatus::Ok => {
                self.ok += 1;
                "\x1b[1;32m[✔]\x1b[0m"
            }
            CheckStatus::Warn => {
                self.warn += 1;
                "\x1b[1;33m[!]\x1b[0m"
            }
            CheckStatus::Fail => {
                self.fail += 1;
                "\x1b[1;31m[✘]\x1b[0m"
            }
        };
        println!("  {} {:<28} {}", tag, label, detail);
    }
}

fn find_in_path(bin: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(bin);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn systemd_is_active(unit: &str, user: bool) -> bool {
    let mut cmd = Command::new("systemctl");
    if user {
        cmd.arg("--user");
    }
    cmd.args(["is-active", "--quiet", unit])
        .status()
        .is_ok_and(|s| s.success())
}

fn systemd_is_enabled(unit: &str, user: bool) -> bool {
    let mut cmd = Command::new("systemctl");
    if user {
        cmd.arg("--user");
    }
    cmd.args(["is-enabled", "--quiet", unit])
        .status()
        .is_ok_and(|s| s.success())
}

fn format_path_mode(path: &Path) -> String {
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => {
            let target = std::fs::read_link(path)
                .map(|t| t.display().to_string())
                .unwrap_or_else(|_| "?".into());
            format!("symlink -> {}", target)
        }
        Ok(_) => format!("present ({})", path.display()),
        Err(_) => format!("missing ({})", path.display()),
    }
}

/// Run diagnostics across Wayland session, system services, dotfiles, and binaries.
pub fn run_doctor() -> i32 {
    let mut summary = DoctorSummary::default();
    let home = PathBuf::from(env::var("HOME").unwrap_or_else(|_| "/home/m".into()));

    println!("\x1b[1;36m============================================================\x1b[0m");
    println!("\x1b[1;36m                 msUI + Hyprland Doctor                     \x1b[0m");
    println!("\x1b[1;36m============================================================\x1b[0m");

    // 1. Session & Daemon
    println!("\n\x1b[1m1. Wayland Session & Daemon\x1b[0m");
    for (var, critical) in [
        ("WAYLAND_DISPLAY", false),
        ("XDG_CURRENT_DESKTOP", false),
        ("HYPRLAND_INSTANCE_SIGNATURE", false),
    ] {
        match env::var(var) {
            Ok(val) if !val.is_empty() => summary.record(CheckStatus::Ok, var, &val),
            _ => {
                let st = if critical { CheckStatus::Fail } else { CheckStatus::Warn };
                summary.record(st, var, "not set (normal if running from TTY)");
            }
        }
    }

    match IpcClient::send_blocking(&IpcCommand::Ping) {
        Ok(_) => summary.record(CheckStatus::Ok, "msui daemon IPC", "running & responsive"),
        Err(_) => summary.record(CheckStatus::Warn, "msui daemon IPC", "not running"),
    }

    // 2. System & User Services
    println!("\n\x1b[1m2. System & User Services\x1b[0m");
    let services: &[(&str, bool, bool)] = &[
        ("NetworkManager.service", false, true),
        ("bluetooth.service", false, false),
        ("tlp.service", false, false),
        ("ufw.service", false, false),
        ("pipewire.service", true, true),
        ("wireplumber.service", true, true),
        ("xdg-desktop-portal.service", true, false),
        ("xdg-desktop-portal-hyprland.service", true, false),
        ("xdg-desktop-portal-gtk.service", true, false),
        ("aria2.service", true, false),
    ];
    for &(unit, user, critical) in services {
        if systemd_is_active(unit, user) {
            summary.record(CheckStatus::Ok, unit, "active");
        } else if systemd_is_enabled(unit, user) {
            summary.record(CheckStatus::Warn, unit, "enabled (inactive)");
        } else {
            let st = if critical { CheckStatus::Fail } else { CheckStatus::Warn };
            summary.record(st, unit, "disabled / inactive");
        }
    }

    // 3. Configs & User Directories
    println!("\n\x1b[1m3. Dotfiles & User Directories\x1b[0m");
    let config_root = home.join(".config");
    for (label, full, critical) in [
        ("hypr/hyprland.lua", config_root.join("hypr/hyprland.lua"), true),
        ("msui/msui.toml", config_root.join("msui/msui.toml"), true),
        ("yazi/yazi.toml", config_root.join("yazi/yazi.toml"), true),
        (".bashrc", home.join(".bashrc"), true),
        (".bash_profile", home.join(".bash_profile"), false),
        ("gtk-3.0/bookmarks", config_root.join("gtk-3.0/bookmarks"), true),
    ] {
        let detail = format_path_mode(&full);
        if full.exists() {
            summary.record(CheckStatus::Ok, label, &detail);
        } else {
            let st = if critical { CheckStatus::Fail } else { CheckStatus::Warn };
            summary.record(st, label, &detail);
        }
    }
    for dir_name in ["Downloads", "Pictures", "Documents"] {
        let d = home.join(dir_name);
        if d.is_dir() {
            summary.record(CheckStatus::Ok, &format!("~/{}", dir_name), "exists");
        } else {
            summary.record(CheckStatus::Warn, &format!("~/{}", dir_name), "missing (run xdg-user-dirs-update)");
        }
    }

    // 4. Required & Optional Binaries
    println!("\n\x1b[1m4. Core & Workflow Binaries\x1b[0m");
    let bins: &[(&str, bool)] = &[
        ("Hyprland", true),
        ("start-hyprland", true),
        ("hyprlock", true),
        ("hypridle", true),
        ("hyprsunset", false),
        ("hyprpicker", false),
        ("foot", true),
        ("kitty", false),
        ("bash", true),
        ("nvim", true),
        ("yazi", true),
        ("fzf", true),
        ("fd", false),
        ("rg", false),
        ("libreoffice", false),
        ("pdftoppm", false),
        ("grim", true),
        ("slurp", true),
        ("wl-copy", true),
        ("notify-send", true),
        ("wpctl", true),
        ("brightnessctl", false),
        ("gio", true),
        ("pkexec", true),
    ];
    for &(bin, critical) in bins {
        match find_in_path(bin) {
            Some(p) => summary.record(CheckStatus::Ok, bin, &p.display().to_string()),
            None => {
                let st = if critical { CheckStatus::Fail } else { CheckStatus::Warn };
                summary.record(st, bin, "not found in PATH");
            }
        }
    }

    // 5. Hardware & Graphics
    println!("\n\x1b[1m5. Hardware & Graphics\x1b[0m");
    if Path::new("/dev/dri/renderD128").exists() {
        summary.record(CheckStatus::Ok, "DRM render node", "/dev/dri/renderD128 available");
    } else {
        summary.record(CheckStatus::Warn, "DRM render node", "not detected");
    }
    if Path::new("/usr/lib/libvulkan_radeon.so").exists()
        || Path::new("/usr/lib/libvulkan_intel.so").exists()
        || Path::new("/usr/lib/libGLX_nvidia.so.0").exists()
    {
        summary.record(CheckStatus::Ok, "GPU Vulkan/GL ICD", "vendor driver present");
    } else {
        summary.record(CheckStatus::Warn, "GPU Vulkan/GL ICD", "no vendor Vulkan ICD (install vulkan-radeon/vulkan-intel if needed)");
    }

    println!("\n------------------------------------------------------------");
    println!(
        "Summary: \x1b[1;32m{} ok\x1b[0m, \x1b[1;33m{} warn\x1b[0m, \x1b[1;31m{} fail\x1b[0m",
        summary.ok, summary.warn, summary.fail
    );

    if summary.fail > 0 { 1 } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_find_in_path_sh() {
        assert!(find_in_path("sh").is_some(), "`sh` should be found in PATH");
        assert!(find_in_path("__definitely_missing_binary_msui_test__").is_none());
    }

    #[test]
    fn test_format_path_mode_missing() {
        let missing = Path::new("/tmp/__nonexistent_msui_doctor_path__");
        assert!(format_path_mode(missing).starts_with("missing ("));
    }
}
