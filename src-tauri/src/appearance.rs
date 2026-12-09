//! 외관 설정. 기존 파이썬 앱과 같은 파일(`%APPDATA%/CopyAndPaste/appearance.json`)과 키를 쓴다.

use crate::store::atomic_write;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{fs, path::{Path, PathBuf}};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Appearance {
    pub theme: String,
    pub backdrop: String,
    pub panel_density: i64,
    pub window_opacity: i64,
    pub pin_enabled: bool,
    pub pin_seconds: i64,
}

impl Default for Appearance {
    fn default() -> Self {
        Appearance {
            theme: "system".into(),
            backdrop: "off".into(),
            panel_density: 80,
            window_opacity: 65,
            pin_enabled: false,
            pin_seconds: 5,
        }
    }
}

/// 잘못된 값은 기본값으로, 숫자는 허용 범위로 맞춘다.
pub fn normalize(v: &Value) -> Appearance {
    let mut a = Appearance::default();
    let pick = |key: &str, choices: &[&str]| {
        v.get(key)
            .and_then(Value::as_str)
            .filter(|s| choices.contains(s))
            .map(str::to_string)
    };
    if let Some(t) = pick("theme", &["system", "light", "dark"]) {
        a.theme = t;
    }
    if let Some(b) = pick("backdrop", &["off", "acrylic", "mica"]) {
        a.backdrop = b;
    }
    if let Some(n) = v.get("panel_density").and_then(Value::as_i64) {
        a.panel_density = n.clamp(50, 100);
    }
    if let Some(n) = v.get("window_opacity").and_then(Value::as_i64) {
        a.window_opacity = n.clamp(20, 90);
    }
    if let Some(b) = v.get("pin_enabled").and_then(Value::as_bool) {
        a.pin_enabled = b;
    }
    if let Some(n) = v.get("pin_seconds").and_then(Value::as_i64) {
        a.pin_seconds = n.clamp(1, 30);
    }
    a
}

pub fn path() -> PathBuf {
    if let Some(p) = std::env::var_os("COPYANDPASTE_APPEARANCE") {
        return p.into();
    }
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("CopyAndPaste").join("appearance.json")
}

pub fn load(path: &Path) -> Appearance {
    fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .map(|v| normalize(&v))
        .unwrap_or_default()
}

pub fn save(path: &Path, a: &Appearance) -> Result<(), String> {
    let json = serde_json::to_string_pretty(a).map_err(|e| e.to_string())?;
    atomic_write(path, json.as_bytes()).map_err(|e| format!("설정을 저장할 수 없습니다. 저장 위치를 확인하세요. ({e})"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn garbage_falls_back_to_defaults() {
        assert_eq!(normalize(&json!("x")), Appearance::default());
        assert_eq!(normalize(&json!({"theme": "neon", "panel_density": true, "window_opacity": 1.5})), Appearance::default());
    }

    #[test]
    fn removed_blur_value_falls_back_to_off() {
        assert_eq!(normalize(&json!({"backdrop": "blur"})).backdrop, "off");
    }

    #[test]
    fn numbers_are_clamped() {
        let a = normalize(&json!({"panel_density": 10, "window_opacity": 999, "backdrop": "acrylic", "theme": "dark"}));
        assert_eq!((a.panel_density, a.window_opacity), (50, 90));
        assert_eq!((a.backdrop.as_str(), a.theme.as_str()), ("acrylic", "dark"));
    }

    #[test]
    fn pin_settings_are_validated() {
        let a = normalize(&json!({"pin_enabled": true, "pin_seconds": 99}));
        assert_eq!((a.pin_enabled, a.pin_seconds), (true, 30));
        assert!(!normalize(&json!({"pin_enabled": "yes"})).pin_enabled);
    }

    #[test]
    fn reads_what_the_python_app_wrote() {
        let a = normalize(&json!({"theme": "light", "backdrop": "off", "panel_density": 80, "window_opacity": 65}));
        assert_eq!(a, Appearance { theme: "light".into(), ..Appearance::default() });
    }
}
