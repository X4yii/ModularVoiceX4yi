use std::fs;
use serde::{Deserialize, Serialize};
use crate::paths::{backup_unreadable_file, config_path};
use crate::Quality;

pub const CONFIG_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ConfigResetTarget {
    All,
    Audio,
    Presets,
    Dsp,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub config_version: u32,
    #[serde(default)]
    pub audio: AudioConfig,
    #[serde(default)]
    pub dsp: DspConfig,
    #[serde(default)]
    pub presets: PresetConfig,
    #[serde(default)]
    pub ui: UiConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            config_version: CONFIG_VERSION,
            audio: AudioConfig::default(),
            dsp: DspConfig::default(),
            presets: PresetConfig::default(),
            ui: UiConfig::default(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AudioConfig {
    /// Stable PipeWire node.name of the physical input. `None` means "first available".
    #[serde(default)]
    pub input: Option<String>,
    #[serde(default = "default_sample_rate")]
    pub sample_rate: u32,
    #[serde(default = "default_quantum")]
    pub quantum: u32,
    /// When false (default), MVX requests low latency on its own streams without
    /// forcing the quantum of the entire PipeWire session graph.
    #[serde(default)]
    pub lock_quantum: bool,
    /// Master trim, applied after the preset gain.
    #[serde(default)]
    pub gain_db: f32,
    #[serde(default)]
    pub mute: bool,
    /// Optional real-time sidetone ("hear myself") output to default headphones/speakers.
    #[serde(default)]
    pub monitor_enabled: bool,
    #[serde(default)]
    pub monitor_gain_db: f32,
    #[serde(default = "default_virtual_name")]
    pub virtual_source_name: String,
    #[serde(default = "default_virtual_desc")]
    pub virtual_source_description: String,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            input: None,
            sample_rate: 48_000,
            quantum: 256,
            lock_quantum: false,
            gain_db: 0.0,
            mute: false,
            monitor_enabled: false,
            monitor_gain_db: 0.0,
            virtual_source_name: default_virtual_name(),
            virtual_source_description: default_virtual_desc(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DspConfig {
    #[serde(default)]
    pub default_quality: Quality,
    /// Optional override for the speaker embedding ONNX model.
    #[serde(default)]
    pub speaker_model: Option<String>,
    /// Optional override for the Silero VAD ONNX model.
    #[serde(default)]
    pub vad_model: Option<String>,
    #[serde(default = "default_analysis_hz")]
    pub speaker_analysis_hz: u32,
}

impl Default for DspConfig {
    fn default() -> Self {
        Self {
            default_quality: Quality::Balanced,
            speaker_model: None,
            vad_model: None,
            speaker_analysis_hz: 4,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PresetConfig {
    #[serde(default = "default_active_preset")]
    pub active: String,
}

impl Default for PresetConfig {
    fn default() -> Self {
        Self {
            active: default_active_preset(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UiConfig {
    #[serde(default = "default_true_ui")]
    pub mouse: bool,
    #[serde(default = "default_tab")]
    pub last_tab: String,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            mouse: true,
            last_tab: default_tab(),
        }
    }
}

fn default_sample_rate() -> u32 {
    48_000
}

fn default_quantum() -> u32 {
    256
}

fn default_virtual_name() -> String {
    "mvx_mic".into()
}

fn default_virtual_desc() -> String {
    "MVX Microphone".into()
}

fn default_active_preset() -> String {
    crate::presets::PRESET_NATURAL.into()
}

fn default_analysis_hz() -> u32 {
    4
}

fn default_true_ui() -> bool {
    true
}

fn default_tab() -> String {
    "general".into()
}

impl Config {
    pub fn load() -> Self {
        Self::load_with_status().0
    }

    pub fn load_with_status() -> (Self, bool) {
        let path = config_path();
        match fs::read_to_string(&path) {
            Ok(text) => match toml::from_str::<Self>(&text) {
                Ok(mut config) => {
                    config.config_version = CONFIG_VERSION;
                    (config, false)
                }
                Err(err) => {
                    backup_unreadable_file(&path);
                    eprintln!("mvx: no se pudo parsear {}: {err}", path.display());
                    (Config::default(), true)
                }
            },
            Err(_) => (Config::default(), false),
        }
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let path = config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let text = toml::to_string_pretty(self)?;
        let tmp = path.with_extension("toml.tmp");
        fs::write(&tmp, text)?;
        fs::rename(&tmp, &path)?;
        Ok(())
    }
}
