//! Lightweight Open-Meteo weather fetcher & cache (zero API key required).

use chrono::NaiveDate;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DailyForecast {
    pub date: String,
    pub day_label: String,
    pub icon: String,
    pub condition: String,
    pub temp_max_c: f32,
    pub temp_min_c: f32,
    pub precip_prob: u8,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WeatherReport {
    pub location: String,
    pub temp_c: f32,
    pub apparent_c: f32,
    pub humidity_pct: u8,
    pub wind_kmh: f32,
    pub weather_code: u16,
    pub icon: String,
    pub condition: String,
    pub daily: Vec<DailyForecast>,
    pub fetched_epoch_secs: u64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct GeoLocation {
    city: String,
    latitude: f64,
    longitude: f64,
    fetched_epoch_secs: u64,
}

static IS_FETCHING_WEATHER: AtomicBool = AtomicBool::new(false);

pub struct WeatherManager;

impl WeatherManager {
    fn now_secs() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    }

    fn cache_dir() -> Option<PathBuf> {
        let home = env::var("HOME").ok()?;
        Some(PathBuf::from(home).join(".cache/msui"))
    }

    fn weather_cache_path() -> Option<PathBuf> {
        Some(Self::cache_dir()?.join("weather.json"))
    }

    fn geo_cache_path() -> Option<PathBuf> {
        Some(Self::cache_dir()?.join("weather_geo.json"))
    }

    /// Map WMO weather code into Nerd Font glyph and human-readable label.
    pub fn describe_wmo(code: u16) -> (&'static str, &'static str) {
        match code {
            0 => ("󰖙", "Clear"),
            1 | 2 => ("󰖕", "Partly Cloudy"),
            3 => ("󰖐", "Overcast"),
            45 | 48 => ("󰖑", "Foggy"),
            51 | 53 | 55 | 56 | 57 => ("󰖗", "Drizzle"),
            61 | 63 | 65 | 66 | 67 | 80 | 81 | 82 => ("󰖖", "Rain"),
            71 | 73 | 75 | 77 | 85 | 86 => ("󰖘", "Snow"),
            95 | 96 | 99 => ("󰙾", "Thunderstorm"),
            _ => ("󰖐", "Cloudy"),
        }
    }

    /// Format Celsius temperature in either Celsius or Fahrenheit.
    pub fn format_temp(temp_c: f32, unit: &str) -> String {
        if unit.eq_ignore_ascii_case("fahrenheit") {
            let f = temp_c * 9.0 / 5.0 + 32.0;
            format!("{:.0}°F", f)
        } else {
            format!("{:.0}°C", temp_c)
        }
    }

    /// Read cached weather synchronously (returns even if slightly stale, triggers async refresh when >30m old).
    pub fn read_cached() -> Option<WeatherReport> {
        let path = Self::weather_cache_path()?;
        let data = fs::read_to_string(path).ok()?;
        let report: WeatherReport = serde_json::from_str(&data).ok()?;
        let age = Self::now_secs().saturating_sub(report.fetched_epoch_secs);
        if age > 1800 {
            Self::trigger_background_refresh();
        }
        Some(report)
    }

    /// Read cached weather immediately or start a background fetch if empty.
    pub fn read_or_trigger_refresh() -> Option<WeatherReport> {
        if let Some(cached) = Self::read_cached() {
            return Some(cached);
        }
        Self::trigger_background_refresh();
        None
    }

    /// Spawn a background thread to refresh weather cache without blocking UI threads.
    pub fn trigger_background_refresh() {
        if IS_FETCHING_WEATHER.swap(true, Ordering::SeqCst) {
            return;
        }
        std::thread::spawn(|| {
            let _ = Self::refresh_blocking();
            IS_FETCHING_WEATHER.store(false, Ordering::SeqCst);
        });
    }

    fn curl_json(url: &str) -> Option<String> {
        let out = Command::new("curl")
            .args(["-fsSL", "--max-time", "6", url])
            .output()
            .ok()?;
        if out.status.success() {
            Some(String::from_utf8_lossy(&out.stdout).to_string())
        } else {
            None
        }
    }

    /// Resolve geolocation from user config overrides, cached IP geo, ipwho.is, or ipapi.co.
    fn resolve_geo_from_config(gui: &crate::config::GuiConfig) -> Option<GeoLocation> {
        if let (Some(lat), Some(lon)) = (gui.weather_lat, gui.weather_lon) {
            let city = if gui.weather_city.trim().is_empty() {
                "Custom".to_string()
            } else {
                gui.weather_city.trim().to_string()
            };
            return Some(GeoLocation {
                city,
                latitude: lat,
                longitude: lon,
                fetched_epoch_secs: Self::now_secs(),
            });
        }
        None
    }

    fn resolve_geo() -> GeoLocation {
        let cfg = crate::config::MsuiConfig::load_or_default();
        if let Some(custom) = Self::resolve_geo_from_config(&cfg.gui) {
            return custom;
        }

        if let Some(path) = Self::geo_cache_path()
            && let Ok(raw) = fs::read_to_string(&path)
            && let Ok(geo) = serde_json::from_str::<GeoLocation>(&raw)
            && Self::now_secs().saturating_sub(geo.fetched_epoch_secs) < 21600
        {
            return geo;
        }

        let mut resolved: Option<GeoLocation> = None;

        if let Some(raw) = Self::curl_json("https://ipwho.is/")
            && let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw)
            && val.get("success").and_then(|v| v.as_bool()).unwrap_or(false)
            && let (Some(lat), Some(lon)) = (
                val.get("latitude").and_then(|v| v.as_f64()),
                val.get("longitude").and_then(|v| v.as_f64()),
            )
        {
            let city = val
                .get("city")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("Local")
                .to_string();
            resolved = Some(GeoLocation {
                city,
                latitude: lat,
                longitude: lon,
                fetched_epoch_secs: Self::now_secs(),
            });
        }

        // Secondary IP geolocation fallback if ipwho.is rate-limits or is unreachable.
        if resolved.is_none()
            && let Some(raw) = Self::curl_json("https://ipapi.co/json/")
            && let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw)
            && let (Some(lat), Some(lon)) = (
                val.get("latitude").and_then(|v| v.as_f64()),
                val.get("longitude").and_then(|v| v.as_f64()),
            )
        {
            let city = val
                .get("city")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("Local")
                .to_string();
            resolved = Some(GeoLocation {
                city,
                latitude: lat,
                longitude: lon,
                fetched_epoch_secs: Self::now_secs(),
            });
        }

        if let Some(geo) = resolved {
            if let Some(path) = Self::geo_cache_path() {
                if let Some(parent) = path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                if let Ok(json) = serde_json::to_string(&geo) {
                    let _ = fs::write(path, json);
                }
            }
            return geo;
        }

        // Safe fallback if offline or geo APIs are blocked
        GeoLocation {
            city: "Local".into(),
            latitude: 28.6139,
            longitude: 77.2090,
            fetched_epoch_secs: 0,
        }
    }

    /// Fetch fresh weather from Open-Meteo and persist to `~/.cache/msui/weather.json`.
    pub fn refresh_blocking() -> Option<WeatherReport> {
        let geo = Self::resolve_geo();
        let url = format!(
            "https://api.open-meteo.com/v1/forecast?latitude={:.4}&longitude={:.4}&current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max&forecast_days=4&timezone=auto",
            geo.latitude, geo.longitude
        );
        let raw = Self::curl_json(&url)?;
        let report = Self::parse_open_meteo_json(&raw, &geo.city, Self::now_secs())?;

        if let Some(path) = Self::weather_cache_path() {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Ok(json) = serde_json::to_string_pretty(&report) {
                let _ = fs::write(path, json);
            }
        }
        Some(report)
    }

    /// Parse an Open-Meteo `/v1/forecast` JSON response into `WeatherReport`.
    pub fn parse_open_meteo_json(
        raw: &str,
        location: &str,
        fetched_epoch_secs: u64,
    ) -> Option<WeatherReport> {
        let val: serde_json::Value = serde_json::from_str(raw).ok()?;
        let cur = val.get("current")?;
        let temp_c = cur.get("temperature_2m")?.as_f64()? as f32;
        let apparent_c = cur
            .get("apparent_temperature")
            .and_then(|v| v.as_f64())
            .unwrap_or(temp_c as f64) as f32;
        let humidity_pct = cur
            .get("relative_humidity_2m")
            .and_then(|v| v.as_u64())
            .unwrap_or(0)
            .min(100) as u8;
        let wind_kmh = cur
            .get("wind_speed_10m")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0) as f32;
        let weather_code = cur
            .get("weather_code")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as u16;
        let (icon, condition) = Self::describe_wmo(weather_code);

        let mut daily = Vec::new();
        if let Some(d) = val.get("daily")
            && let Some(dates) = d.get("time").and_then(|v| v.as_array())
        {
            let codes = d.get("weather_code").and_then(|v| v.as_array());
            let maxs = d.get("temperature_2m_max").and_then(|v| v.as_array());
            let mins = d.get("temperature_2m_min").and_then(|v| v.as_array());
            let precs = d
                .get("precipitation_probability_max")
                .and_then(|v| v.as_array());

            for (idx, date_val) in dates.iter().enumerate() {
                let Some(date_str) = date_val.as_str() else {
                    continue;
                };
                let wcode = codes
                    .and_then(|arr| arr.get(idx))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u16;
                let tmax = maxs
                    .and_then(|arr| arr.get(idx))
                    .and_then(|v| v.as_f64())
                    .unwrap_or(temp_c as f64) as f32;
                let tmin = mins
                    .and_then(|arr| arr.get(idx))
                    .and_then(|v| v.as_f64())
                    .unwrap_or(temp_c as f64) as f32;
                let precip = precs
                    .and_then(|arr| arr.get(idx))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0)
                    .min(100) as u8;
                let (d_icon, d_cond) = Self::describe_wmo(wcode);
                let day_label = if idx == 0 {
                    "Today".to_string()
                } else if idx == 1 {
                    "Tomorrow".to_string()
                } else if let Ok(nd) = NaiveDate::parse_from_str(date_str, "%Y-%m-%d") {
                    nd.format("%a %d").to_string()
                } else {
                    date_str.to_string()
                };

                daily.push(DailyForecast {
                    date: date_str.to_string(),
                    day_label,
                    icon: d_icon.to_string(),
                    condition: d_cond.to_string(),
                    temp_max_c: tmax,
                    temp_min_c: tmin,
                    precip_prob: precip,
                });
            }
        }

        Some(WeatherReport {
            location: location.to_string(),
            temp_c,
            apparent_c,
            humidity_pct,
            wind_kmh,
            weather_code,
            icon: icon.to_string(),
            condition: condition.to_string(),
            daily,
            fetched_epoch_secs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_temp_units() {
        assert_eq!(WeatherManager::format_temp(25.0, "celsius"), "25°C");
        assert_eq!(WeatherManager::format_temp(25.0, "fahrenheit"), "77°F");
    }

    #[test]
    fn test_resolve_geo_from_config() {
        let mut gui = crate::config::GuiConfig::default();
        assert!(WeatherManager::resolve_geo_from_config(&gui).is_none());

        gui.weather_city = "Kathmandu".into();
        gui.weather_lat = Some(27.7172);
        gui.weather_lon = Some(85.3240);
        let geo = WeatherManager::resolve_geo_from_config(&gui).unwrap();
        assert_eq!(geo.city, "Kathmandu");
        assert!((geo.latitude - 27.7172).abs() < 1e-4);
        assert!((geo.longitude - 85.3240).abs() < 1e-4);
    }

    #[test]
    fn test_parse_open_meteo_json() {
        let sample = r#"{
            "current": {
                "temperature_2m": 22.4,
                "apparent_temperature": 21.8,
                "relative_humidity_2m": 54,
                "weather_code": 2,
                "wind_speed_10m": 11.2
            },
            "daily": {
                "time": ["2026-12-11", "2026-12-12", "2026-12-13", "2026-12-14"],
                "weather_code": [2, 61, 0, 95],
                "temperature_2m_max": [24.0, 19.5, 23.1, 20.0],
                "temperature_2m_min": [12.0, 11.0, 10.5, 13.0],
                "precipitation_probability_max": [10, 80, 0, 70]
            }
        }"#;
        let report = WeatherManager::parse_open_meteo_json(sample, "Delhi", 12345).unwrap();
        assert_eq!(report.location, "Delhi");
        assert_eq!(report.condition, "Partly Cloudy");
        assert_eq!(report.humidity_pct, 54);
        assert_eq!(report.daily.len(), 4);
        assert_eq!(report.daily[0].day_label, "Today");
        assert_eq!(report.daily[1].day_label, "Tomorrow");
        assert_eq!(report.daily[1].condition, "Rain");
        assert_eq!(report.daily[1].precip_prob, 80);
    }
}
