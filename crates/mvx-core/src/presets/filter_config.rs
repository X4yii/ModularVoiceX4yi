use serde::{Deserialize, Serialize};

pub const DEFAULT_NOISE_STRENGTH: f32 = 0.75;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FilterConfig {
    NoiseReduction {
        #[serde(default = "default_true")]
        enabled: bool,
        #[serde(default = "default_strength")]
        strength: f32,
    },
    NeuralVoice {
        #[serde(default = "default_true")]
        enabled: bool,
        #[serde(default)]
        target_name: String,
        #[serde(default)]
        embedding: Vec<f32>,
        #[serde(default)]
        tau: f32,
    },
    Gain {
        #[serde(default = "default_true")]
        enabled: bool,
        #[serde(default)]
        gain_db: f32,
    },
    SpeakerLock {
        #[serde(default)]
        enabled: bool,
        #[serde(default)]
        profile: String,
        #[serde(default = "default_threshold")]
        threshold: f32,
        #[serde(default = "default_hold_ms")]
        hold_ms: u32,
        #[serde(default = "default_lookahead_ms")]
        lookahead_ms: u32,
    },
    NoiseGate {
        #[serde(default = "default_true")]
        enabled: bool,
        #[serde(default = "default_gate_threshold")]
        threshold_db: f32,
        #[serde(default = "default_gate_attack_ms")]
        attack_ms: f32,
        #[serde(default = "default_gate_release_ms")]
        release_ms: f32,
    },
    HighPass {
        #[serde(default = "default_true")]
        enabled: bool,
        #[serde(default = "default_hpf_cutoff")]
        cutoff_hz: f32,
    },
    Equalizer {
        #[serde(default = "default_true")]
        enabled: bool,
        #[serde(default)]
        low_db: f32,
        #[serde(default)]
        mid_db: f32,
        #[serde(default)]
        high_db: f32,
    },
    Compressor {
        #[serde(default = "default_true")]
        enabled: bool,
        #[serde(default = "default_comp_threshold")]
        threshold_db: f32,
        #[serde(default = "default_comp_ratio")]
        ratio: f32,
        #[serde(default = "default_comp_attack")]
        attack_ms: f32,
        #[serde(default = "default_comp_release")]
        release_ms: f32,
        #[serde(default)]
        makeup_db: f32,
    },
    Chorus {
        #[serde(default = "default_true")]
        enabled: bool,
        #[serde(default = "default_chorus_rate")]
        rate_hz: f32,
        #[serde(default = "default_chorus_depth")]
        depth_ms: f32,
        #[serde(default = "default_chorus_mix")]
        mix: f32,
    },
    Robotizer {
        #[serde(default = "default_true")]
        enabled: bool,
        #[serde(default = "default_robot_freq")]
        frequency_hz: f32,
        #[serde(default = "default_half_mix")]
        mix: f32,
    },
    RingMod {
        #[serde(default = "default_true")]
        enabled: bool,
        #[serde(default = "default_ring_freq")]
        frequency_hz: f32,
        #[serde(default = "default_half_mix")]
        mix: f32,
    },
    Distortion {
        #[serde(default = "default_true")]
        enabled: bool,
        #[serde(default = "default_dist_drive")]
        drive: f32,
        #[serde(default = "default_crush_bits")]
        crush_bits: u32,
        #[serde(default = "default_dist_mix")]
        mix: f32,
    },
    Reverb {
        #[serde(default = "default_true")]
        enabled: bool,
        #[serde(default = "default_reverb_room")]
        room_size: f32,
        #[serde(default = "default_reverb_damp")]
        damping: f32,
        #[serde(default = "default_reverb_mix")]
        mix: f32,
    },
    Humanizer {
        #[serde(default = "default_true")]
        enabled: bool,
        #[serde(default = "default_human_depth")]
        depth_cents: f32,
        #[serde(default = "default_human_rate")]
        rate_hz: f32,
    },
}

impl FilterConfig {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::NoiseReduction { .. } => "noise_reduction",
            Self::NeuralVoice { .. } => "neural_voice",
            Self::Gain { .. } => "gain",
            Self::SpeakerLock { .. } => "speaker_lock",
            Self::NoiseGate { .. } => "noise_gate",
            Self::HighPass { .. } => "high_pass",
            Self::Equalizer { .. } => "equalizer",
            Self::Compressor { .. } => "compressor",
            Self::Chorus { .. } => "chorus",
            Self::Robotizer { .. } => "robotizer",
            Self::RingMod { .. } => "ring_mod",
            Self::Distortion { .. } => "distortion",
            Self::Reverb { .. } => "reverb",
            Self::Humanizer { .. } => "humanizer",
        }
    }

    pub fn enabled(&self) -> bool {
        match self {
            Self::NoiseReduction { enabled, .. } => *enabled,
            Self::NeuralVoice { enabled, .. } => *enabled,
            Self::Gain { enabled, .. } => *enabled,
            Self::SpeakerLock { enabled, .. } => *enabled,
            Self::NoiseGate { enabled, .. } => *enabled,
            Self::HighPass { enabled, .. } => *enabled,
            Self::Equalizer { enabled, .. } => *enabled,
            Self::Compressor { enabled, .. } => *enabled,
            Self::Chorus { enabled, .. } => *enabled,
            Self::Robotizer { enabled, .. } => *enabled,
            Self::RingMod { enabled, .. } => *enabled,
            Self::Distortion { enabled, .. } => *enabled,
            Self::Reverb { enabled, .. } => *enabled,
            Self::Humanizer { enabled, .. } => *enabled,
        }
    }

    pub fn set_enabled(&mut self, value: bool) {
        match self {
            Self::NoiseReduction { enabled, .. } => *enabled = value,
            Self::NeuralVoice { enabled, .. } => *enabled = value,
            Self::Gain { enabled, .. } => *enabled = value,
            Self::SpeakerLock { enabled, .. } => *enabled = value,
            Self::NoiseGate { enabled, .. } => *enabled = value,
            Self::HighPass { enabled, .. } => *enabled = value,
            Self::Equalizer { enabled, .. } => *enabled = value,
            Self::Compressor { enabled, .. } => *enabled = value,
            Self::Chorus { enabled, .. } => *enabled = value,
            Self::Robotizer { enabled, .. } => *enabled = value,
            Self::RingMod { enabled, .. } => *enabled = value,
            Self::Distortion { enabled, .. } => *enabled = value,
            Self::Reverb { enabled, .. } => *enabled = value,
            Self::Humanizer { enabled, .. } => *enabled = value,
        }
    }

    pub fn normalize(&mut self) {
        match self {
            Self::NoiseReduction { strength, .. } => {
                *strength = strength.clamp(0.0, 1.0);
            }
            Self::NeuralVoice { tau, .. } => {
                *tau = tau.clamp(0.0, 1.0);
            }
            Self::Gain { gain_db, .. } => {
                *gain_db = gain_db.clamp(-24.0, 24.0);
            }
            Self::SpeakerLock {
                threshold,
                hold_ms,
                lookahead_ms,
                ..
            } => {
                *threshold = threshold.clamp(0.0, 1.0);
                *hold_ms = (*hold_ms).min(5_000);
                *lookahead_ms = (*lookahead_ms).min(200);
            }
            Self::NoiseGate {
                threshold_db,
                attack_ms,
                release_ms,
                ..
            } => {
                *threshold_db = threshold_db.clamp(-90.0, 0.0);
                *attack_ms = attack_ms.clamp(0.5, 100.0);
                *release_ms = release_ms.clamp(5.0, 1_000.0);
            }
            Self::HighPass { cutoff_hz, .. } => {
                *cutoff_hz = cutoff_hz.clamp(20.0, 1_000.0);
            }
            Self::Equalizer {
                low_db,
                mid_db,
                high_db,
                ..
            } => {
                *low_db = low_db.clamp(-24.0, 24.0);
                *mid_db = mid_db.clamp(-24.0, 24.0);
                *high_db = high_db.clamp(-24.0, 24.0);
            }
            Self::Compressor {
                threshold_db,
                ratio,
                attack_ms,
                release_ms,
                makeup_db,
                ..
            } => {
                *threshold_db = threshold_db.clamp(-60.0, 0.0);
                *ratio = ratio.clamp(1.0, 20.0);
                *attack_ms = attack_ms.clamp(0.5, 200.0);
                *release_ms = release_ms.clamp(5.0, 1_000.0);
                *makeup_db = makeup_db.clamp(0.0, 24.0);
            }
            Self::Chorus {
                rate_hz,
                depth_ms,
                mix,
                ..
            } => {
                *rate_hz = rate_hz.clamp(0.1, 10.0);
                *depth_ms = depth_ms.clamp(0.5, 20.0);
                *mix = mix.clamp(0.0, 1.0);
            }
            Self::Robotizer {
                frequency_hz, mix, ..
            } => {
                *frequency_hz = frequency_hz.clamp(20.0, 2_000.0);
                *mix = mix.clamp(0.0, 1.0);
            }
            Self::RingMod {
                frequency_hz, mix, ..
            } => {
                *frequency_hz = frequency_hz.clamp(1.0, 4_000.0);
                *mix = mix.clamp(0.0, 1.0);
            }
            Self::Distortion {
                drive,
                crush_bits,
                mix,
                ..
            } => {
                *drive = drive.clamp(1.0, 20.0);
                *crush_bits = (*crush_bits).min(16);
                *mix = mix.clamp(0.0, 1.0);
            }
            Self::Reverb {
                room_size,
                damping,
                mix,
                ..
            } => {
                *room_size = room_size.clamp(0.0, 1.0);
                *damping = damping.clamp(0.0, 1.0);
                *mix = mix.clamp(0.0, 1.0);
            }
            Self::Humanizer {
                depth_cents,
                rate_hz,
                ..
            } => {
                *depth_cents = depth_cents.clamp(0.0, 100.0);
                *rate_hz = rate_hz.clamp(0.1, 20.0);
            }
        }
    }
}

pub(crate) fn default_true() -> bool {
    true
}

pub(crate) fn default_strength() -> f32 {
    DEFAULT_NOISE_STRENGTH
}

pub(crate) fn default_threshold() -> f32 {
    0.72
}

pub(crate) fn default_hold_ms() -> u32 {
    300
}

pub(crate) fn default_lookahead_ms() -> u32 {
    0
}

pub(crate) fn default_gate_threshold() -> f32 {
    -45.0
}

pub(crate) fn default_gate_attack_ms() -> f32 {
    5.0
}

pub(crate) fn default_gate_release_ms() -> f32 {
    100.0
}

pub(crate) fn default_hpf_cutoff() -> f32 {
    80.0
}

pub(crate) fn default_comp_threshold() -> f32 {
    -18.0
}

pub(crate) fn default_comp_ratio() -> f32 {
    4.0
}

pub(crate) fn default_comp_attack() -> f32 {
    15.0
}

pub(crate) fn default_comp_release() -> f32 {
    120.0
}

pub(crate) fn default_chorus_rate() -> f32 {
    1.2
}

pub(crate) fn default_chorus_depth() -> f32 {
    2.5
}

pub(crate) fn default_chorus_mix() -> f32 {
    0.4
}

pub(crate) fn default_robot_freq() -> f32 {
    110.0
}

pub(crate) fn default_ring_freq() -> f32 {
    60.0
}

pub(crate) fn default_half_mix() -> f32 {
    0.5
}

pub(crate) fn default_dist_drive() -> f32 {
    2.5
}

pub(crate) fn default_crush_bits() -> u32 {
    0
}

pub(crate) fn default_dist_mix() -> f32 {
    0.5
}

pub(crate) fn default_reverb_room() -> f32 {
    0.6
}

pub(crate) fn default_reverb_damp() -> f32 {
    0.3
}

pub(crate) fn default_reverb_mix() -> f32 {
    0.35
}

pub(crate) fn default_human_depth() -> f32 {
    15.0
}

pub(crate) fn default_human_rate() -> f32 {
    4.5
}

