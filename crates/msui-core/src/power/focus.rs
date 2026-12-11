//! Game / Focus Mode toggle: disables Hyprland blur & animations, enables DND, and sets Performance profile.

use crate::monitor::{PowerProfile, PowerProfileManager};
use crate::notification::DndManager;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FocusModeState {
    pub active: bool,
    pub prev_animations: Option<i64>,
    pub prev_blur: Option<i64>,
    pub prev_dnd: Option<bool>,
    pub prev_profile: Option<PowerProfile>,
}

pub struct FocusModeManager;

impl FocusModeManager {
    fn state_path() -> Option<PathBuf> {
        let home = env::var("HOME").ok()?;
        Some(PathBuf::from(home).join(".local/state/msui/focus_mode.json"))
    }

    pub fn load_state() -> FocusModeState {
        let Some(path) = Self::state_path() else {
            return FocusModeState::default();
        };
        let Ok(content) = fs::read_to_string(path) else {
            return FocusModeState::default();
        };
        serde_json::from_str(&content).unwrap_or_default()
    }

    fn save_state(state: &FocusModeState) {
        if let Some(path) = Self::state_path() {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Ok(json) = serde_json::to_string_pretty(state) {
                let _ = fs::write(path, json);
            }
        }
    }

    pub fn is_active() -> bool {
        Self::load_state().active
    }

    fn hypr_get_int_option(option: &str) -> Option<i64> {
        let out = Command::new("hyprctl")
            .args(["getoption", option, "-j"])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let val: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
        val.get("int").and_then(|v| v.as_i64())
    }

    fn apply_hypr_fx(animations: i64, blur: i64) {
        let batch = format!(
            "keyword animations:enabled {} ; keyword decoration:blur:enabled {}",
            animations, blur
        );
        let _ = Command::new("hyprctl")
            .args(["--batch", &batch])
            .output();
    }

    /// Enable Game / Focus Mode, preserving prior compositor, DND, and power state.
    pub fn enable() -> FocusModeState {
        let current = Self::load_state();
        if current.active {
            return current;
        }

        let prev_animations = Self::hypr_get_int_option("animations:enabled").or(Some(1));
        let prev_blur = Self::hypr_get_int_option("decoration:blur:enabled").or(Some(0));
        let prev_dnd = Some(DndManager::is_dnd_enabled());
        let prev_profile = Some(PowerProfileManager::get_profile());

        let state = FocusModeState {
            active: true,
            prev_animations,
            prev_blur,
            prev_dnd,
            prev_profile,
        };
        Self::save_state(&state);

        Self::apply_hypr_fx(0, 0);
        DndManager::set_dnd(true);
        let _ = PowerProfileManager::set_profile(PowerProfile::Performance);
        state
    }

    /// Disable Game / Focus Mode and restore saved settings.
    pub fn disable() -> FocusModeState {
        let prev = Self::load_state();
        let anim = prev.prev_animations.unwrap_or(1);
        let blur = prev.prev_blur.unwrap_or(0);
        let dnd = prev.prev_dnd.unwrap_or(false);
        let profile = prev.prev_profile.unwrap_or(PowerProfile::Balanced);

        Self::apply_hypr_fx(anim, blur);
        DndManager::set_dnd(dnd);
        let _ = PowerProfileManager::set_profile(profile);

        let cleared = FocusModeState {
            active: false,
            prev_animations: None,
            prev_blur: None,
            prev_dnd: None,
            prev_profile: None,
        };
        Self::save_state(&cleared);
        cleared
    }

    /// Toggle Game / Focus Mode and return the new active state.
    pub fn toggle() -> bool {
        if Self::is_active() {
            Self::disable().active
        } else {
            Self::enable().active
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_focus_state_roundtrip() {
        let s = FocusModeState {
            active: true,
            prev_animations: Some(1),
            prev_blur: Some(1),
            prev_dnd: Some(false),
            prev_profile: Some(PowerProfile::PowerSaver),
        };
        let json = serde_json::to_string(&s).unwrap();
        let parsed: FocusModeState = serde_json::from_str(&json).unwrap();
        assert_eq!(s, parsed);
    }
}
