use serde::{Deserialize, Serialize};

use crate::presets::filter_config::*;
use crate::quality::Quality;

#[derive(Clone, Debug, PartialEq)]
pub struct NoiseGateConfig {
    pub threshold_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CompressorConfig {
    pub threshold_db: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub makeup_db: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChorusConfig {
    pub rate_hz: f32,
    pub depth_ms: f32,
    pub mix: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DistortionConfig {
    pub drive: f32,
    pub crush_bits: u32,
    pub mix: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReverbConfig {
    pub room_size: f32,
    pub damping: f32,
    pub mix: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NeuralVoiceConfig {
    pub target_name: String,
    pub embedding: Vec<f32>,
    pub tau: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpeakerLockConfig {
    pub profile: String,
    pub threshold: f32,
    pub hold_ms: u32,
    pub lookahead_ms: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Preset {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default)]
    pub pitch_semitones: f32,
    #[serde(default)]
    pub formant_semitones: f32,
    #[serde(default)]
    pub quality: Quality,
    #[serde(default)]
    pub filters: Vec<FilterConfig>,
}

impl Preset {
    pub fn normalize(&mut self) {
        self.pitch_semitones = self.pitch_semitones.clamp(-24.0, 24.0);
        self.formant_semitones = self.formant_semitones.clamp(-12.0, 12.0);
        self.filters.iter_mut().for_each(FilterConfig::normalize);
    }

    pub fn gain_db(&self) -> f32 {
        self.filters
            .iter()
            .find_map(|filter| match filter {
                FilterConfig::Gain {
                    enabled: true,
                    gain_db,
                } => Some(*gain_db),
                _ => None,
            })
            .unwrap_or(0.0)
    }

    pub fn noise_reduction(&self) -> Option<f32> {
        self.filters.iter().find_map(|filter| match filter {
            FilterConfig::NoiseReduction {
                enabled: true,
                strength,
            } => Some(*strength),
            _ => None,
        })
    }

    pub fn neural_voice(&self) -> Option<NeuralVoiceConfig> {
        self.filters.iter().find_map(|filter| match filter {
            FilterConfig::NeuralVoice {
                enabled: true,
                target_name,
                embedding,
                tau,
            } => Some(NeuralVoiceConfig {
                target_name: target_name.clone(),
                embedding: embedding.clone(),
                tau: *tau,
            }),
            _ => None,
        })
    }

    pub fn speaker_lock(&self) -> Option<SpeakerLockConfig> {
        self.filters.iter().find_map(|filter| match filter {
            FilterConfig::SpeakerLock {
                enabled: true,
                profile,
                threshold,
                hold_ms,
                lookahead_ms,
            } => Some(SpeakerLockConfig {
                profile: profile.clone(),
                threshold: *threshold,
                hold_ms: *hold_ms,
                lookahead_ms: *lookahead_ms,
            }),
            _ => None,
        })
    }

    pub fn noise_gate(&self) -> Option<NoiseGateConfig> {
        self.filters.iter().find_map(|filter| match filter {
            FilterConfig::NoiseGate {
                enabled: true,
                threshold_db,
                attack_ms,
                release_ms,
            } => Some(NoiseGateConfig {
                threshold_db: *threshold_db,
                attack_ms: *attack_ms,
                release_ms: *release_ms,
            }),
            _ => None,
        })
    }

    pub fn high_pass(&self) -> Option<f32> {
        self.filters.iter().find_map(|filter| match filter {
            FilterConfig::HighPass {
                enabled: true,
                cutoff_hz,
            } => Some(*cutoff_hz),
            _ => None,
        })
    }

    pub fn equalizer(&self) -> Option<(f32, f32, f32)> {
        self.filters.iter().find_map(|filter| match filter {
            FilterConfig::Equalizer {
                enabled: true,
                low_db,
                mid_db,
                high_db,
            } => Some((*low_db, *mid_db, *high_db)),
            _ => None,
        })
    }

    pub fn compressor(&self) -> Option<CompressorConfig> {
        self.filters.iter().find_map(|filter| match filter {
            FilterConfig::Compressor {
                enabled: true,
                threshold_db,
                ratio,
                attack_ms,
                release_ms,
                makeup_db,
            } => Some(CompressorConfig {
                threshold_db: *threshold_db,
                ratio: *ratio,
                attack_ms: *attack_ms,
                release_ms: *release_ms,
                makeup_db: *makeup_db,
            }),
            _ => None,
        })
    }

    pub fn chorus(&self) -> Option<ChorusConfig> {
        self.filters.iter().find_map(|filter| match filter {
            FilterConfig::Chorus {
                enabled: true,
                rate_hz,
                depth_ms,
                mix,
            } => Some(ChorusConfig {
                rate_hz: *rate_hz,
                depth_ms: *depth_ms,
                mix: *mix,
            }),
            _ => None,
        })
    }

    pub fn robotizer(&self) -> Option<(f32, f32)> {
        self.filters.iter().find_map(|filter| match filter {
            FilterConfig::Robotizer {
                enabled: true,
                frequency_hz,
                mix,
            } => Some((*frequency_hz, *mix)),
            _ => None,
        })
    }

    pub fn ring_mod(&self) -> Option<(f32, f32)> {
        self.filters.iter().find_map(|filter| match filter {
            FilterConfig::RingMod {
                enabled: true,
                frequency_hz,
                mix,
            } => Some((*frequency_hz, *mix)),
            _ => None,
        })
    }

    pub fn distortion(&self) -> Option<DistortionConfig> {
        self.filters.iter().find_map(|filter| match filter {
            FilterConfig::Distortion {
                enabled: true,
                drive,
                crush_bits,
                mix,
            } => Some(DistortionConfig {
                drive: *drive,
                crush_bits: *crush_bits,
                mix: *mix,
            }),
            _ => None,
        })
    }

    pub fn reverb(&self) -> Option<ReverbConfig> {
        self.filters.iter().find_map(|filter| match filter {
            FilterConfig::Reverb {
                enabled: true,
                room_size,
                damping,
                mix,
            } => Some(ReverbConfig {
                room_size: *room_size,
                damping: *damping,
                mix: *mix,
            }),
            _ => None,
        })
    }

    pub fn humanizer(&self) -> Option<(f32, f32)> {
        self.filters.iter().find_map(|filter| match filter {
            FilterConfig::Humanizer {
                enabled: true,
                depth_cents,
                rate_hz,
            } => Some((*depth_cents, *rate_hz)),
            _ => None,
        })
    }

    pub fn has_filter(&self, kind: &str) -> bool {
        self.filters.iter().any(|filter| filter.kind() == kind)
    }

    pub fn remove_filter(&mut self, kind: &str) -> bool {
        let prev_len = self.filters.len();
        self.filters.retain(|f| f.kind() != kind);
        self.filters.len() < prev_len
    }

    pub fn add_filter(&mut self, kind: &str) {
        if self.has_filter(kind) {
            return;
        }
        let filter = match kind {
            "noise_reduction" => FilterConfig::NoiseReduction {
                enabled: true,
                strength: default_strength(),
            },
            "neural_voice" => FilterConfig::NeuralVoice {
                enabled: true,
                target_name: "Femenina Natural".into(),
                embedding: crate::FEMALE_VOICE_EMBEDDING.to_vec(),
                tau: 0.35,
            },
            "gain" => FilterConfig::Gain {
                enabled: true,
                gain_db: 0.0,
            },
            "speaker_lock" => FilterConfig::SpeakerLock {
                enabled: false,
                profile: String::new(),
                threshold: default_threshold(),
                hold_ms: default_hold_ms(),
                lookahead_ms: default_lookahead_ms(),
            },
            "noise_gate" => FilterConfig::NoiseGate {
                enabled: true,
                threshold_db: default_gate_threshold(),
                attack_ms: default_gate_attack_ms(),
                release_ms: default_gate_release_ms(),
            },
            "high_pass" => FilterConfig::HighPass {
                enabled: true,
                cutoff_hz: default_hpf_cutoff(),
            },
            "equalizer" => FilterConfig::Equalizer {
                enabled: true,
                low_db: 0.0,
                mid_db: 0.0,
                high_db: 0.0,
            },
            "compressor" => FilterConfig::Compressor {
                enabled: true,
                threshold_db: default_comp_threshold(),
                ratio: default_comp_ratio(),
                attack_ms: default_comp_attack(),
                release_ms: default_comp_release(),
                makeup_db: 3.0,
            },
            "chorus" => FilterConfig::Chorus {
                enabled: true,
                rate_hz: default_chorus_rate(),
                depth_ms: default_chorus_depth(),
                mix: default_chorus_mix(),
            },
            "robotizer" => FilterConfig::Robotizer {
                enabled: true,
                frequency_hz: default_robot_freq(),
                mix: default_half_mix(),
            },
            "ring_mod" => FilterConfig::RingMod {
                enabled: true,
                frequency_hz: default_ring_freq(),
                mix: default_half_mix(),
            },
            "distortion" => FilterConfig::Distortion {
                enabled: true,
                drive: default_dist_drive(),
                crush_bits: default_crush_bits(),
                mix: default_dist_mix(),
            },
            "reverb" => FilterConfig::Reverb {
                enabled: true,
                room_size: default_reverb_room(),
                damping: default_reverb_damp(),
                mix: default_reverb_mix(),
            },
            "humanizer" => FilterConfig::Humanizer {
                enabled: true,
                depth_cents: default_human_depth(),
                rate_hz: default_human_rate(),
            },
            _ => return,
        };
        self.filters.push(filter);
    }
}

