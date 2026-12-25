use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub directory: PathBuf,
    pub auto_save: bool,
    pub notifications: bool,
    pub tray_capture: bool,
    pub delay: u64,
    pub magnifier: bool,
    pub snap: bool,
    pub decoration: bool,
    pub cursor: bool,
    pub ink: usize,
    pub weight: i32,
    pub opacity: u8,
    pub zoom: u8,
    pub language: String,
    pub scroll_pause: u64,
    pub scroll_interval: u64,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            directory: PathBuf::new(),
            auto_save: false,
            notifications: true,
            tray_capture: false,
            delay: 3,
            magnifier: true,
            snap: true,
            decoration: true,
            cursor: false,
            ink: 0,
            weight: 3,
            opacity: 100,
            zoom: 100,
            language: "auto".into(),
            scroll_pause: 3,
            scroll_interval: 80,
        }
    }
}

impl Preferences {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.directory.as_os_str().is_empty() || self.directory.is_absolute(),
            "请选择绝对路径"
        );
        ensure!(
            (1..=30).contains(&self.delay)
                && (1..=12).contains(&self.weight)
                && self.ink < crate::editor::INKS.len()
                && (20..=100).contains(&self.opacity)
                && (10..=200).contains(&self.zoom)
                && (1..=30).contains(&self.scroll_pause)
                && (40..=500).contains(&self.scroll_interval),
            "截图参数超出范围"
        );
        ensure!(
            matches!(
                self.language.as_str(),
                "auto" | "chi_sim" | "chi_tra" | "eng"
            ),
            "无效的识别语言"
        );
        Ok(())
    }
}

// Each capture, pin and OCR command runs in its own process.
pub fn current() -> &'static Preferences {
    static PREFS: std::sync::OnceLock<Preferences> = std::sync::OnceLock::new();
    PREFS.get_or_init(|| {
        crate::shortcuts::Settings::load()
            .unwrap_or_default()
            .preferences
    })
}
