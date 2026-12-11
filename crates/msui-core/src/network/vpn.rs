//! Native NetworkManager WireGuard / ProtonVPN / OpenVPN manager.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VpnTunnel {
    pub name: String,
    pub uuid: String,
    pub kind: String,
    pub device: String,
    pub is_active: bool,
    pub is_proton: bool,
    pub country: Option<String>,
    pub address: String,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VpnStatus {
    pub active_tunnel: Option<VpnTunnel>,
    pub tunnels: Vec<VpnTunnel>,
    pub killswitch_active: bool,
}

pub struct VpnManager;

impl VpnManager {
    fn last_vpn_path() -> Option<PathBuf> {
        let home = env::var("HOME").ok()?;
        Some(PathBuf::from(home).join(".local/state/msui/last_vpn.txt"))
    }

    fn save_last_uuid(uuid: &str) {
        if let Some(path) = Self::last_vpn_path() {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::write(path, uuid);
        }
    }

    fn load_last_uuid() -> Option<String> {
        let path = Self::last_vpn_path()?;
        let content = fs::read_to_string(path).ok()?;
        let trimmed = content.trim().to_string();
        if trimmed.is_empty() { None } else { Some(trimmed) }
    }

    /// Extract ISO-like country hint from ProtonVPN/WireGuard profile names (e.g. `ProtonVPN NP#51` -> `NP`).
    pub fn extract_country(name: &str) -> Option<String> {
        let lower = name.to_lowercase();
        let after_proton = lower
            .strip_prefix("protonvpn ")
            .or_else(|| lower.strip_prefix("protonvpn-"))
            .or_else(|| lower.strip_prefix("proton "))?;

        let code: String = after_proton
            .trim()
            .chars()
            .take_while(|c| c.is_ascii_alphabetic())
            .collect();
        if code.len() == 2 {
            Some(code.to_uppercase())
        } else {
            None
        }
    }

    /// Parse `nmcli -t -f UUID,TYPE,DEVICE,NAME con show` lines into VPN status.
    pub fn parse_nmcli_tunnels(raw: &str) -> VpnStatus {
        let mut status = VpnStatus::default();
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            // UUID, TYPE, DEVICE never contain colons; NAME may contain colons.
            let mut parts = trimmed.splitn(4, ':');
            let Some(uuid) = parts.next() else { continue };
            let Some(kind) = parts.next() else { continue };
            let Some(device) = parts.next() else { continue };
            let Some(name) = parts.next() else { continue };

            if name.starts_with("pvpn-killswitch") {
                if !device.is_empty() && device != "--" {
                    status.killswitch_active = true;
                }
                continue;
            }

            if kind != "wireguard" && kind != "vpn" {
                continue;
            }

            let is_active = !device.is_empty() && device != "--";
            let is_proton = name.to_lowercase().contains("proton") || device.starts_with("proton");
            let country = Self::extract_country(name);

            let tunnel = VpnTunnel {
                name: name.to_string(),
                uuid: uuid.to_string(),
                kind: kind.to_string(),
                device: if is_active { device.to_string() } else { String::new() },
                is_active,
                is_proton,
                country,
                address: String::new(),
                rx_bytes: 0,
                tx_bytes: 0,
            };

            if is_active && status.active_tunnel.is_none() {
                status.active_tunnel = Some(tunnel.clone());
            }
            status.tunnels.push(tunnel);
        }

        // Sort active tunnel first, then alphabetically by name.
        status.tunnels.sort_by(|a, b| {
            b.is_active
                .cmp(&a.is_active)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        status
    }

    fn read_interface_stats(dev: &str) -> (u64, u64) {
        if dev.is_empty() {
            return (0, 0);
        }
        let base = PathBuf::from("/sys/class/net").join(dev).join("statistics");
        let rx = fs::read_to_string(base.join("rx_bytes"))
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0);
        let tx = fs::read_to_string(base.join("tx_bytes"))
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0);
        (rx, tx)
    }

    fn read_tunnel_address(uuid: &str) -> String {
        let Ok(out) = Command::new("nmcli")
            .args(["-g", "ipv4.addresses", "con", "show", "uuid", uuid])
            .output()
        else {
            return String::new();
        };
        if out.status.success() {
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        } else {
            String::new()
        }
    }

    /// Query live VPN & WireGuard tunnel status from NetworkManager.
    pub fn status() -> VpnStatus {
        let Ok(out) = Command::new("nmcli")
            .args(["-t", "-f", "UUID,TYPE,DEVICE,NAME", "con", "show"])
            .output()
        else {
            return VpnStatus::default();
        };
        if !out.status.success() {
            return VpnStatus::default();
        }
        let raw = String::from_utf8_lossy(&out.stdout);
        let mut status = Self::parse_nmcli_tunnels(&raw);

        for tunnel in &mut status.tunnels {
            if tunnel.is_active {
                let (rx, tx) = Self::read_interface_stats(&tunnel.device);
                tunnel.rx_bytes = rx;
                tunnel.tx_bytes = tx;
                tunnel.address = Self::read_tunnel_address(&tunnel.uuid);
                Self::save_last_uuid(&tunnel.uuid);
                if let Some(ref mut active) = status.active_tunnel
                    && active.uuid == tunnel.uuid
                {
                    *active = tunnel.clone();
                }
            }
        }
        status
    }

    /// Connect to a VPN tunnel by UUID or connection name.
    pub fn connect(uuid_or_name: &str) -> Result<String, String> {
        let current = Self::status();
        // Disconnect any currently active tunnel first to prevent overlapping routes.
        if let Some(active) = current.active_tunnel
            && active.uuid != uuid_or_name
            && active.name != uuid_or_name
        {
            let _ = Self::disconnect(&active.uuid);
        }

        let is_uuid = uuid_or_name.contains('-') && uuid_or_name.len() >= 32;
        let args = if is_uuid {
            vec!["con", "up", "uuid", uuid_or_name]
        } else {
            vec!["con", "up", "id", uuid_or_name]
        };

        let out = Command::new("nmcli")
            .args(&args)
            .output()
            .map_err(|e| format!("Failed to invoke nmcli: {e}"))?;

        if out.status.success() {
            if is_uuid {
                Self::save_last_uuid(uuid_or_name);
            }
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
        } else {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(if err.is_empty() { "Failed to activate VPN".into() } else { err })
        }
    }

    /// Disconnect a VPN tunnel by UUID or connection name.
    pub fn disconnect(uuid_or_name: &str) -> Result<String, String> {
        let is_uuid = uuid_or_name.contains('-') && uuid_or_name.len() >= 32;
        let args = if is_uuid {
            vec!["con", "down", "uuid", uuid_or_name]
        } else {
            vec!["con", "down", "id", uuid_or_name]
        };

        let out = Command::new("nmcli")
            .args(&args)
            .output()
            .map_err(|e| format!("Failed to invoke nmcli: {e}"))?;

        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
        } else {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(if err.is_empty() { "Failed to disconnect VPN".into() } else { err })
        }
    }

    /// Toggle active VPN: disconnects if connected, or connects last-used / first available tunnel.
    pub fn toggle_default() -> Result<bool, String> {
        let st = Self::status();
        if let Some(active) = st.active_tunnel {
            Self::disconnect(&active.uuid)?;
            return Ok(false);
        }
        let target = Self::load_last_uuid()
            .filter(|last| st.tunnels.iter().any(|t| &t.uuid == last))
            .or_else(|| st.tunnels.first().map(|t| t.uuid.clone()))
            .ok_or_else(|| "No WireGuard or VPN profiles configured in NetworkManager".to_string())?;
        Self::connect(&target)?;
        Ok(true)
    }

    pub fn format_bytes(bytes: u64) -> String {
        const KB: f64 = 1024.0;
        const MB: f64 = KB * 1024.0;
        const GB: f64 = MB * 1024.0;
        let b = bytes as f64;
        if b >= GB {
            format!("{:.2} GB", b / GB)
        } else if b >= MB {
            format!("{:.1} MB", b / MB)
        } else if b >= KB {
            format!("{:.0} KB", b / KB)
        } else {
            format!("{} B", bytes)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_proton_country() {
        assert_eq!(VpnManager::extract_country("ProtonVPN NP#51").as_deref(), Some("NP"));
        assert_eq!(VpnManager::extract_country("ProtonVPN US-FREE#12").as_deref(), Some("US"));
        assert_eq!(VpnManager::extract_country("wg-office"), None);
    }

    #[test]
    fn test_parse_nmcli_tunnels() {
        let raw = "\
32bb4b38-8115-4e29-826b-0e28164b6858:802-11-wireless:wlan0:Alpha_Tech
e380c539-81f1-426f-bde9-4cda18bad5b6:dummy:ipv6leakintrf0:pvpn-killswitch-ipv6
fbcc5b91-c2a1-4f99-9dad-58f44e221906:wireguard:proton0:ProtonVPN NP#51
11111111-2222-3333-4444-555555555555:wireguard::Home WireGuard
";
        let status = VpnManager::parse_nmcli_tunnels(raw);
        assert!(status.killswitch_active);
        assert_eq!(status.tunnels.len(), 2);
        let active = status.active_tunnel.expect("expected active tunnel");
        assert_eq!(active.name, "ProtonVPN NP#51");
        assert_eq!(active.device, "proton0");
        assert_eq!(active.country.as_deref(), Some("NP"));
        assert!(active.is_proton);
        assert!(!status.tunnels[1].is_active);
    }
}
