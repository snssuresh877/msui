use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AudioInfo {
    pub volume_percent: u8,
    pub is_muted: bool,
}

impl Default for AudioInfo {
    fn default() -> Self {
        Self {
            volume_percent: 50,
            is_muted: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AudioDevice {
    pub index: u32,
    pub name: String,
    pub description: String,
    pub volume_percent: u8,
    pub is_muted: bool,
    pub is_default: bool,
    pub is_sink: bool,
    pub icon: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AudioStream {
    pub index: u32,
    pub app_name: String,
    pub media_name: String,
    pub binary: String,
    pub sink_id: Option<u32>,
    pub volume_percent: u8,
    pub is_muted: bool,
    pub icon: String,
}

static AUDIO_CACHE: Mutex<Option<(Instant, AudioInfo)>> = Mutex::new(None);
static IS_FETCHING_AUDIO: AtomicBool = AtomicBool::new(false);

pub(crate) fn update_audio_cache(info: AudioInfo) {
    if let Ok(mut guard) = AUDIO_CACHE.lock() {
        *guard = Some((Instant::now(), info));
    }
}

pub async fn run_audio_subscriber() -> anyhow::Result<()> {
    use tokio::io::{AsyncBufReadExt, BufReader};
    use tokio::process::Command;

    tracing::info!("Starting msUI Reactive Audio Subscriber (pactl subscribe)...");

    loop {
        // Initial sync on start/reconnect
        let vol = AudioMonitor::read_volume().unwrap_or(50);
        let mute = AudioMonitor::read_mute().unwrap_or(false);
        update_audio_cache(AudioInfo {
            volume_percent: vol,
            is_muted: mute,
        });

        let mut child = match Command::new("pactl")
            .arg("subscribe")
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!("Failed to spawn pactl subscribe: {:?}. Retrying in 5s...", e);
                tokio::time::sleep(Duration::from_secs(5)).await;
                continue;
            }
        };

        if let Some(stdout) = child.stdout.take() {
            let reader = BufReader::new(stdout);
            let mut lines = reader.lines();

            while let Ok(Some(line)) = lines.next_line().await {
                if line.contains("sink") || line.contains("server") {
                    let vol = AudioMonitor::read_volume().unwrap_or(50);
                    let mute = AudioMonitor::read_mute().unwrap_or(false);
                    update_audio_cache(AudioInfo {
                        volume_percent: vol,
                        is_muted: mute,
                    });
                }
            }
        }

        let _ = child.wait().await;
        tracing::warn!("pactl subscribe disconnected. Reconnecting in 2s...");
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

pub struct AudioMonitor;

impl AudioMonitor {
    /// Ultra-fast non-blocking audio query for the GUI event loop.
    /// Returns cached state in ~0.001ms. Never blocks the UI thread on subprocesses.
    pub fn read() -> AudioInfo {
        // 1. Return in-memory cache maintained by reactive audio subscriber
        if let Ok(guard) = AUDIO_CACHE.lock()
            && let Some((_, ref info)) = *guard {
                return info.clone();
            }

        // 2. Initial cold-start fetch if cache is empty
        if !IS_FETCHING_AUDIO.swap(true, Ordering::SeqCst) {
            std::thread::Builder::new()
                .name("msui-audio-mon".into())
                .spawn(move || {
                    let volume_percent = Self::read_volume().unwrap_or(50);
                    let is_muted = Self::read_mute().unwrap_or(false);
                    update_audio_cache(AudioInfo {
                        volume_percent,
                        is_muted,
                    });
                    IS_FETCHING_AUDIO.store(false, Ordering::SeqCst);
                })
                .ok();
        }

        AudioInfo::default()
    }

    pub fn invalidate_cache() {
        if let Ok(mut guard) = AUDIO_CACHE.lock() {
            *guard = None;
        }
    }

    fn read_volume() -> Option<u8> {
        let output = Command::new("pactl")
            .args(["get-sink-volume", "@DEFAULT_SINK@"])
            .output()
            .ok()?;

        let text = String::from_utf8_lossy(&output.stdout);
        // Find percentage like "42%"
        for part in text.split('/') {
            let trimmed = part.trim();
            if trimmed.ends_with('%') {
                let num_str = trimmed.trim_end_matches('%').trim();
                if let Ok(vol) = num_str.parse::<u8>() {
                    return Some(vol);
                }
            }
        }
        None
    }

    fn read_mute() -> Option<bool> {
        let output = Command::new("pactl")
            .args(["get-sink-mute", "@DEFAULT_SINK@"])
            .output()
            .ok()?;

        let text = String::from_utf8_lossy(&output.stdout);
        Some(text.to_lowercase().contains("mute: yes"))
    }

    pub fn set_volume(percent: u8) {
        let pct = percent.min(150);
        let pct_str = format!("{pct}%");
        run_pactl(&["set-sink-volume", "@DEFAULT_SINK@", &pct_str]);
        if let Ok(mut guard) = AUDIO_CACHE.lock() {
            if let Some((ref mut instant, ref mut info)) = *guard {
                info.volume_percent = pct;
                *instant = Instant::now();
            } else {
                *guard = Some((Instant::now(), AudioInfo { volume_percent: pct, is_muted: false }));
            }
        }
    }

    pub fn increase_volume(delta: u8) {
        let delta_str = format!("+{delta}%");
        run_pactl(&["set-sink-volume", "@DEFAULT_SINK@", &delta_str]);
        if let Ok(mut guard) = AUDIO_CACHE.lock() {
            if let Some((ref mut instant, ref mut info)) = *guard {
                info.volume_percent = info.volume_percent.saturating_add(delta).min(150);
                *instant = Instant::now();
            } else {
                *guard = Some((Instant::now(), AudioInfo {
                    volume_percent: 50u8.saturating_add(delta).min(150),
                    is_muted: false,
                }));
            }
        }
    }

    pub fn decrease_volume(delta: u8) {
        let delta_str = format!("-{delta}%");
        run_pactl(&["set-sink-volume", "@DEFAULT_SINK@", &delta_str]);
        if let Ok(mut guard) = AUDIO_CACHE.lock() {
            if let Some((ref mut instant, ref mut info)) = *guard {
                info.volume_percent = info.volume_percent.saturating_sub(delta);
                *instant = Instant::now();
            } else {
                *guard = Some((Instant::now(), AudioInfo {
                    volume_percent: 50u8.saturating_sub(delta),
                    is_muted: false,
                }));
            }
        }
    }

    pub fn toggle_mute() {
        run_pactl(&["set-sink-mute", "@DEFAULT_SINK@", "toggle"]);
        if let Ok(mut guard) = AUDIO_CACHE.lock() {
            if let Some((ref mut instant, ref mut info)) = *guard {
                info.is_muted = !info.is_muted;
                *instant = Instant::now();
            } else {
                *guard = Some((Instant::now(), AudioInfo {
                    volume_percent: 50,
                    is_muted: true,
                }));
            }
        }
    }

    pub fn get_default_sink() -> Option<String> {
        let output = Command::new("pactl").arg("get-default-sink").output().ok()?;
        let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    }

    pub fn get_default_source() -> Option<String> {
        let output = Command::new("pactl").arg("get-default-source").output().ok()?;
        let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    }

    pub fn list_sinks() -> Vec<AudioDevice> {
        let default_sink = Self::get_default_sink();
        let output = Command::new("pactl")
            .args(["-f", "json", "list", "sinks"])
            .output();

        match output {
            Ok(out) if out.status.success() => {
                let json_str = String::from_utf8_lossy(&out.stdout);
                Self::parse_sinks_from_json(&json_str, default_sink.as_deref())
            }
            _ => Vec::new(),
        }
    }

    pub fn list_sources() -> Vec<AudioDevice> {
        let default_source = Self::get_default_source();
        let output = Command::new("pactl")
            .args(["-f", "json", "list", "sources"])
            .output();

        match output {
            Ok(out) if out.status.success() => {
                let json_str = String::from_utf8_lossy(&out.stdout);
                Self::parse_sources_from_json(&json_str, default_source.as_deref())
            }
            _ => Vec::new(),
        }
    }

    pub fn parse_sinks_from_json(json_str: &str, default_sink: Option<&str>) -> Vec<AudioDevice> {
        let mut devices = Vec::new();
        let Ok(val) = serde_json::from_str::<serde_json::Value>(json_str) else {
            return devices;
        };

        let Some(items) = val.as_array() else {
            return devices;
        };

        for item in items {
            let index = item.get("index").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let name = item
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if name.is_empty() {
                continue;
            }

            let description = item
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or(&name)
                .to_string();
            let is_muted = item
                .get("mute")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let volume_percent = Self::extract_volume(item.get("volume"));
            let is_default = default_sink.map(|d| d == name).unwrap_or(false);
            let icon = Self::determine_icon(&name, &description, true).to_string();

            devices.push(AudioDevice {
                index,
                name,
                description,
                volume_percent,
                is_muted,
                is_default,
                is_sink: true,
                icon,
            });
        }

        devices
    }

    pub fn parse_sources_from_json(
        json_str: &str,
        default_source: Option<&str>,
    ) -> Vec<AudioDevice> {
        let mut devices = Vec::new();
        let Ok(val) = serde_json::from_str::<serde_json::Value>(json_str) else {
            return devices;
        };

        let Some(items) = val.as_array() else {
            return devices;
        };

        for item in items {
            let index = item.get("index").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let name = item
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if name.is_empty() {
                continue;
            }

            // Filter out monitor sources
            if name.ends_with(".monitor") {
                continue;
            }
            if let Some(props) = item.get("properties")
                && props
                    .get("device.class")
                    .and_then(|v| v.as_str())
                    == Some("monitor")
                {
                    continue;
                }

            let description = item
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or(&name)
                .to_string();
            let is_muted = item
                .get("mute")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let volume_percent = Self::extract_volume(item.get("volume"));
            let is_default = default_source.map(|d| d == name).unwrap_or(false);
            let icon = Self::determine_icon(&name, &description, false).to_string();

            devices.push(AudioDevice {
                index,
                name,
                description,
                volume_percent,
                is_muted,
                is_default,
                is_sink: false,
                icon,
            });
        }

        devices
    }

    fn extract_volume(vol_val: Option<&serde_json::Value>) -> u8 {
        if let Some(obj) = vol_val.and_then(|v| v.as_object()) {
            for (_channel, info) in obj {
                if let Some(pct_str) = info.get("value_percent").and_then(|v| v.as_str()) {
                    let trimmed = pct_str.trim_end_matches('%').trim();
                    if let Ok(pct) = trimmed.parse::<u8>() {
                        return pct;
                    }
                } else if let Some(val) = info.get("value").and_then(|v| v.as_u64()) {
                    let pct = ((val as f64 / 65536.0) * 100.0).round().min(150.0) as u8;
                    return pct;
                }
            }
        }
        0
    }

    fn determine_icon(name: &str, description: &str, is_sink: bool) -> &'static str {
        let combined = format!("{name} {description}").to_lowercase();
        if is_sink {
            if combined.contains("bluez") || combined.contains("bluetooth") {
                "󰂯"
            } else if combined.contains("headphone") || combined.contains("headset") {
                "󰋋"
            } else if combined.contains("hdmi")
                || combined.contains("displayport")
                || combined.contains("monitor")
            {
                "󰡁"
            } else if combined.contains("speaker") {
                "󰓃"
            } else {
                "󰕾"
            }
        } else if combined.contains("bluez") || combined.contains("bluetooth") {
            "󰂯"
        } else if combined.contains("headset") || combined.contains("headphone") {
            "󰋎"
        } else {
            "󰍬"
        }
    }

    pub fn set_default_sink(name: &str) {
        Self::invalidate_cache();
        run_pactl(&["set-default-sink", name]);
    }

    pub fn set_default_source(name: &str) {
        run_pactl(&["set-default-source", name]);
    }

    pub fn set_sink_volume(name: &str, percent: u8) {
        Self::invalidate_cache();
        let pct_str = format!("{percent}%");
        run_pactl(&["set-sink-volume", name, &pct_str]);
    }

    pub fn set_source_volume(name: &str, percent: u8) {
        let pct_str = format!("{percent}%");
        run_pactl(&["set-source-volume", name, &pct_str]);
    }

    pub fn toggle_sink_mute(name: &str) {
        Self::invalidate_cache();
        run_pactl(&["set-sink-mute", name, "toggle"]);
    }

    pub fn toggle_source_mute(name: &str) {
        run_pactl(&["set-source-mute", name, "toggle"]);
    }

    /// List active per-application playback streams (`sink-inputs`).
    pub fn list_streams() -> Vec<AudioStream> {
        let output = Command::new("pactl")
            .args(["-f", "json", "list", "sink-inputs"])
            .output();

        match output {
            Ok(out) if out.status.success() => {
                let json_str = String::from_utf8_lossy(&out.stdout);
                Self::parse_streams_from_json(&json_str)
            }
            _ => Vec::new(),
        }
    }

    /// Parse `pactl -f json list sink-inputs` output into structured app streams.
    pub fn parse_streams_from_json(json_str: &str) -> Vec<AudioStream> {
        let mut streams = Vec::new();
        let Ok(val) = serde_json::from_str::<serde_json::Value>(json_str) else {
            return streams;
        };
        let Some(items) = val.as_array() else {
            return streams;
        };

        for item in items {
            let Some(index) = item.get("index").and_then(|v| v.as_u64()) else {
                continue;
            };
            let sink_id = item.get("sink").and_then(|v| v.as_u64()).map(|v| v as u32);
            let is_muted = item.get("mute").and_then(|v| v.as_bool()).unwrap_or(false);
            let volume_percent = Self::extract_volume(item.get("volume"));
            let props = item.get("properties");

            let prop_str = |key: &str| -> String {
                props
                    .and_then(|p| p.get(key))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string()
            };

            let app_name = {
                let a = prop_str("application.name");
                if !a.is_empty() {
                    a
                } else {
                    let n = prop_str("node.name");
                    if !n.is_empty() { n } else { format!("Stream #{}", index) }
                }
            };
            let raw_media = prop_str("media.name");
            let media_name = if raw_media.eq_ignore_ascii_case(&app_name) {
                String::new()
            } else {
                raw_media
            };
            let binary = prop_str("application.process.binary");
            let icon = Self::determine_stream_icon(&app_name, &binary).to_string();

            streams.push(AudioStream {
                index: index as u32,
                app_name,
                media_name,
                binary,
                sink_id,
                volume_percent,
                is_muted,
                icon,
            });
        }

        streams
    }

    fn determine_stream_icon(app_name: &str, binary: &str) -> &'static str {
        let key = format!("{app_name} {binary}").to_lowercase();
        if key.contains("firefox") || key.contains("zen") {
            "󰈹"
        } else if key.contains("chromium") || key.contains("chrome") || key.contains("brave") {
            ""
        } else if key.contains("wechat") || key.contains("weixin") {
            "󰘑"
        } else if key.contains("spotify") {
            ""
        } else if key.contains("mpv") || key.contains("vlc") {
            "󰐹"
        } else if key.contains("discord") || key.contains("telegram") {
            "󰙯"
        } else {
            "󰎆"
        }
    }

    pub fn set_stream_volume(index: u32, percent: u8) {
        let idx = index.to_string();
        let pct = format!("{}%", percent.min(150));
        run_pactl(&["set-sink-input-volume", &idx, &pct]);
    }

    pub fn toggle_stream_mute(index: u32) {
        let idx = index.to_string();
        run_pactl(&["set-sink-input-mute", &idx, "toggle"]);
    }

    pub fn move_stream_sink(index: u32, sink_name: &str) {
        let idx = index.to_string();
        run_pactl(&["move-sink-input", &idx, sink_name]);
    }
}

fn run_pactl(args: &[&str]) {
    if let Ok(mut child) = Command::new("pactl").args(args).spawn() {
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_streams_from_json() {
        let sample = r#"[
            {
                "index": 42,
                "sink": 55,
                "mute": false,
                "volume": { "front-left": { "value_percent": "75%" } },
                "properties": {
                    "application.name": "Firefox",
                    "media.name": "YouTube Music",
                    "application.process.binary": "firefox"
                }
            },
            {
                "index": 43,
                "sink": 55,
                "mute": true,
                "volume": { "mono": { "value_percent": "40%" } },
                "properties": {
                    "application.name": "WeChat",
                    "media.name": "WeChat",
                    "application.process.binary": "wechat"
                }
            }
        ]"#;
        let streams = AudioMonitor::parse_streams_from_json(sample);
        assert_eq!(streams.len(), 2);
        assert_eq!(streams[0].index, 42);
        assert_eq!(streams[0].app_name, "Firefox");
        assert_eq!(streams[0].media_name, "YouTube Music");
        assert_eq!(streams[0].volume_percent, 75);
        assert!(!streams[0].is_muted);
        assert_eq!(streams[0].icon, "󰈹");

        assert_eq!(streams[1].app_name, "WeChat");
        assert!(streams[1].media_name.is_empty());
        assert!(streams[1].is_muted);
        assert_eq!(streams[1].icon, "󰘑");
    }
}
