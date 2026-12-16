use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const APP_DIR_NAME: &str = "MonoTamilPlayer";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AudioQuality {
    #[default]
    AutoLosslessFirst,
    Lossless,
    High,
    Normal,
    DataSaver,
}

impl AudioQuality {
    pub const ALL: [AudioQuality; 5] = [
        AudioQuality::AutoLosslessFirst,
        AudioQuality::Lossless,
        AudioQuality::High,
        AudioQuality::Normal,
        AudioQuality::DataSaver,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AudioQuality::AutoLosslessFirst => "Auto (Lossless First)",
            AudioQuality::Lossless => "Lossless · FLAC / ALAC up to 24-bit",
            AudioQuality::High => "High · 256–320 kbps",
            AudioQuality::Normal => "Normal · 128 kbps",
            AudioQuality::DataSaver => "Data Saver · 48–64 kbps",
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|q| *q == self).unwrap_or(0)
    }

    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or_default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ShuffleMode {
    #[default]
    Off,
    Standard,
    TamilSmart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub volume: f32,
    pub muted: bool,
    pub quality: AudioQuality,
    pub exclusive_mode: bool,
    pub monochrome_covers: bool,
    pub crossfade_secs: f32,
    pub shuffle: ShuffleMode,
    pub repeat: RepeatMode,
    pub show_queue: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            volume: 0.8,
            muted: false,
            quality: AudioQuality::AutoLosslessFirst,
            exclusive_mode: false,
            monochrome_covers: true,
            crossfade_secs: 0.0,
            shuffle: ShuffleMode::Off,
            repeat: RepeatMode::Off,
            show_queue: false,
        }
    }
}

impl AppConfig {
    /// `%APPDATA%\MonoTamilPlayer`, falling back to the working directory.
    pub fn app_dir() -> PathBuf {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join(APP_DIR_NAME)
    }

    pub fn default_path() -> PathBuf {
        Self::app_dir().join("config.json")
    }

    /// Never fails: a missing or corrupt file yields defaults.
    pub fn load_from(path: &Path) -> Self {
        fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<AppConfig>(&bytes).ok())
            .map(AppConfig::sanitized)
            .unwrap_or_default()
    }

    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
        fs::write(&tmp, json)?;
        fs::rename(&tmp, path)
    }

    fn sanitized(mut self) -> Self {
        self.volume = if self.volume.is_finite() {
            self.volume.clamp(0.0, 1.0)
        } else {
            0.8
        };
        self.crossfade_secs = if self.crossfade_secs.is_finite() {
            self.crossfade_secs.clamp(0.0, 12.0)
        } else {
            0.0
        };
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_sanitize() {
        let dir = std::env::temp_dir().join(format!("mtp-config-{}", std::process::id()));
        let path = dir.join("config.json");
        let cfg = AppConfig {
            volume: 0.42,
            exclusive_mode: true,
            quality: AudioQuality::Lossless,
            ..AppConfig::default()
        };
        cfg.save_to(&path).unwrap();
        assert_eq!(AppConfig::load_from(&path), cfg);

        fs::write(&path, br#"{"volume": 7.0, "crossfade_secs": 99}"#).unwrap();
        let loaded = AppConfig::load_from(&path);
        assert_eq!(loaded.volume, 1.0);
        assert_eq!(loaded.crossfade_secs, 12.0);

        fs::write(&path, b"not json").unwrap();
        assert_eq!(AppConfig::load_from(&path), AppConfig::default());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn quality_index_mapping() {
        for q in AudioQuality::ALL {
            assert_eq!(AudioQuality::from_index(q.index()), q);
        }
        assert_eq!(
            AudioQuality::from_index(99),
            AudioQuality::AutoLosslessFirst
        );
    }
}
