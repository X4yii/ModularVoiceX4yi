use crate::presets::filter_config::*;
use crate::presets::types::Preset;
use crate::quality::Quality;

pub const PRESET_NATURAL: &str = "natural";
pub const PRESET_BROADCAST: &str = "broadcast";
pub const PRESET_GRAVE: &str = "voz_grave";
pub const PRESET_ARDILLA: &str = "voz_ardilla";
pub const PRESET_FEMALE: &str = "voz_mujer";
pub const PRESET_TITAN: &str = "titan";
pub const PRESET_CYBORG: &str = "cyborg";
pub const PRESET_POLICE: &str = "police_radio";
pub const PRESET_MEGAPHONE: &str = "megaphone";
pub const PRESET_CAVE: &str = "cave_echo";
pub const PRESET_ANONYMOUS: &str = "anonymous";
pub const PRESET_ALIEN: &str = "alien";
pub const PRESET_TELEPHONE: &str = "telephone";
pub const PRESET_HELIUM: &str = "helium";
pub const PRESET_RADIO_DEMON: &str = "radio_demon";

pub fn builtin_presets() -> Vec<Preset> {
    vec![
        Preset {
            id: PRESET_NATURAL.into(),
            name: "Natural (Limpio)".into(),
            builtin: true,
            pitch_semitones: 0.0,
            formant_semitones: 0.0,
            quality: Quality::Balanced,
            filters: vec![
                FilterConfig::NoiseReduction {
                    enabled: true,
                    strength: DEFAULT_NOISE_STRENGTH,
                },
                FilterConfig::Gain {
                    enabled: true,
                    gain_db: 0.0,
                },
            ],
        },
        Preset {
            id: PRESET_BROADCAST.into(),
            name: "Locutor Pro (FM)".into(),
            builtin: true,
            pitch_semitones: 0.0,
            formant_semitones: 0.0,
            quality: Quality::Balanced,
            filters: vec![
                FilterConfig::NoiseReduction {
                    enabled: true,
                    strength: DEFAULT_NOISE_STRENGTH,
                },
                FilterConfig::HighPass {
                    enabled: true,
                    cutoff_hz: 80.0,
                },
                FilterConfig::Equalizer {
                    enabled: true,
                    low_db: 2.0,
                    mid_db: 1.5,
                    high_db: 2.5,
                },
                FilterConfig::Compressor {
                    enabled: true,
                    threshold_db: -18.0,
                    ratio: 3.5,
                    attack_ms: 15.0,
                    release_ms: 120.0,
                    makeup_db: 2.5,
                },
            ],
        },
        Preset {
            id: PRESET_GRAVE.into(),
            name: "Voz grave".into(),
            builtin: true,
            pitch_semitones: -4.5,
            formant_semitones: -1.8,
            quality: Quality::Balanced,
            filters: vec![
                FilterConfig::NoiseReduction {
                    enabled: true,
                    strength: DEFAULT_NOISE_STRENGTH,
                },
                FilterConfig::Equalizer {
                    enabled: true,
                    low_db: 2.5,
                    mid_db: 1.5,
                    high_db: -0.5,
                },
                FilterConfig::Compressor {
                    enabled: true,
                    threshold_db: -16.0,
                    ratio: 3.5,
                    attack_ms: 15.0,
                    release_ms: 140.0,
                    makeup_db: 2.0,
                },
            ],
        },
        Preset {
            id: PRESET_ARDILLA.into(),
            name: "Voz de ardilla".into(),
            builtin: true,
            pitch_semitones: 7.5,
            formant_semitones: 3.8,
            quality: Quality::Balanced,
            filters: vec![
                FilterConfig::HighPass {
                    enabled: true,
                    cutoff_hz: 110.0,
                },
                FilterConfig::NoiseReduction {
                    enabled: true,
                    strength: DEFAULT_NOISE_STRENGTH,
                },
                FilterConfig::Equalizer {
                    enabled: true,
                    low_db: -2.0,
                    mid_db: 2.5,
                    high_db: 1.0,
                },
                FilterConfig::Compressor {
                    enabled: true,
                    threshold_db: -18.0,
                    ratio: 3.0,
                    attack_ms: 8.0,
                    release_ms: 90.0,
                    makeup_db: 2.0,
                },
                FilterConfig::Gain {
                    enabled: true,
                    gain_db: 0.0,
                },
            ],
        },
        Preset {
            id: PRESET_FEMALE.into(),
            name: "Voz femenina (IA)".into(),
            builtin: true,
            pitch_semitones: 5.2,
            formant_semitones: 2.6,
            quality: Quality::Balanced,
            filters: vec![
                FilterConfig::NoiseReduction {
                    enabled: true,
                    strength: DEFAULT_NOISE_STRENGTH,
                },
                FilterConfig::HighPass {
                    enabled: true,
                    cutoff_hz: 105.0,
                },
                FilterConfig::NeuralVoice {
                    enabled: true,
                    target_name: "Femenina Natural".into(),
                    embedding: crate::FEMALE_VOICE_EMBEDDING.to_vec(),
                    tau: 0.35,
                },
                FilterConfig::Equalizer {
                    enabled: true,
                    low_db: -2.5,
                    mid_db: 1.8,
                    high_db: 1.5,
                },
                FilterConfig::Compressor {
                    enabled: true,
                    threshold_db: -18.0,
                    ratio: 3.2,
                    attack_ms: 10.0,
                    release_ms: 110.0,
                    makeup_db: 2.0,
                },
                FilterConfig::Gain {
                    enabled: true,
                    gain_db: 0.0,
                },
            ],
        },
        Preset {
            id: PRESET_TITAN.into(),
            name: "Titán de las Profundidades".into(),
            builtin: true,
            pitch_semitones: -8.0,
            formant_semitones: -3.0,
            quality: Quality::Balanced,
            filters: vec![
                FilterConfig::NoiseReduction {
                    enabled: true,
                    strength: DEFAULT_NOISE_STRENGTH,
                },
                FilterConfig::Distortion {
                    enabled: true,
                    drive: 1.8,
                    crush_bits: 0,
                    mix: 0.25,
                },
                FilterConfig::Reverb {
                    enabled: true,
                    room_size: 0.75,
                    damping: 0.3,
                    mix: 0.35,
                },
            ],
        },
        Preset {
            id: PRESET_CYBORG.into(),
            name: "Cyborg / Androide".into(),
            builtin: true,
            pitch_semitones: 0.0,
            formant_semitones: 0.0,
            quality: Quality::Balanced,
            filters: vec![
                FilterConfig::NoiseReduction {
                    enabled: true,
                    strength: DEFAULT_NOISE_STRENGTH,
                },
                FilterConfig::Robotizer {
                    enabled: true,
                    frequency_hz: 115.0,
                    mix: 0.65,
                },
                FilterConfig::Chorus {
                    enabled: true,
                    rate_hz: 1.8,
                    depth_ms: 3.0,
                    mix: 0.4,
                },
            ],
        },
        Preset {
            id: PRESET_POLICE.into(),
            name: "Radio Policial / Walkie".into(),
            builtin: true,
            pitch_semitones: 0.0,
            formant_semitones: 0.0,
            quality: Quality::Balanced,
            filters: vec![
                FilterConfig::NoiseReduction {
                    enabled: true,
                    strength: DEFAULT_NOISE_STRENGTH,
                },
                FilterConfig::HighPass {
                    enabled: true,
                    cutoff_hz: 400.0,
                },
                FilterConfig::Equalizer {
                    enabled: true,
                    low_db: -12.0,
                    mid_db: 6.0,
                    high_db: -8.0,
                },
                FilterConfig::Distortion {
                    enabled: true,
                    drive: 4.5,
                    crush_bits: 8,
                    mix: 0.7,
                },
                FilterConfig::NoiseGate {
                    enabled: true,
                    threshold_db: -38.0,
                    attack_ms: 2.0,
                    release_ms: 50.0,
                },
            ],
        },
        Preset {
            id: PRESET_MEGAPHONE.into(),
            name: "Megáfono".into(),
            builtin: true,
            pitch_semitones: 0.0,
            formant_semitones: 0.0,
            quality: Quality::Balanced,
            filters: vec![
                FilterConfig::NoiseReduction {
                    enabled: true,
                    strength: DEFAULT_NOISE_STRENGTH,
                },
                FilterConfig::HighPass {
                    enabled: true,
                    cutoff_hz: 500.0,
                },
                FilterConfig::Equalizer {
                    enabled: true,
                    low_db: -15.0,
                    mid_db: 8.0,
                    high_db: -6.0,
                },
                FilterConfig::Distortion {
                    enabled: true,
                    drive: 6.0,
                    crush_bits: 0,
                    mix: 0.8,
                },
            ],
        },
        Preset {
            id: PRESET_CAVE.into(),
            name: "Cueva de Ecos".into(),
            builtin: true,
            pitch_semitones: 0.0,
            formant_semitones: 0.0,
            quality: Quality::Balanced,
            filters: vec![
                FilterConfig::NoiseReduction {
                    enabled: true,
                    strength: DEFAULT_NOISE_STRENGTH,
                },
                FilterConfig::Reverb {
                    enabled: true,
                    room_size: 0.92,
                    damping: 0.2,
                    mix: 0.55,
                },
            ],
        },
        Preset {
            id: PRESET_ANONYMOUS.into(),
            name: "Testigo Protegido (Anónimo)".into(),
            builtin: true,
            pitch_semitones: -3.5,
            formant_semitones: -2.0,
            quality: Quality::Balanced,
            filters: vec![
                FilterConfig::NoiseReduction {
                    enabled: true,
                    strength: DEFAULT_NOISE_STRENGTH,
                },
                FilterConfig::Robotizer {
                    enabled: true,
                    frequency_hz: 95.0,
                    mix: 0.35,
                },
                FilterConfig::Distortion {
                    enabled: true,
                    drive: 1.2,
                    crush_bits: 10,
                    mix: 0.3,
                },
            ],
        },
        Preset {
            id: PRESET_ALIEN.into(),
            name: "Invasor Alienígena".into(),
            builtin: true,
            pitch_semitones: 2.5,
            formant_semitones: -2.5,
            quality: Quality::Balanced,
            filters: vec![
                FilterConfig::NoiseReduction {
                    enabled: true,
                    strength: DEFAULT_NOISE_STRENGTH,
                },
                FilterConfig::RingMod {
                    enabled: true,
                    frequency_hz: 55.0,
                    mix: 0.6,
                },
                FilterConfig::Chorus {
                    enabled: true,
                    rate_hz: 3.0,
                    depth_ms: 4.0,
                    mix: 0.45,
                },
            ],
        },
        Preset {
            id: PRESET_TELEPHONE.into(),
            name: "Teléfono Vintage".into(),
            builtin: true,
            pitch_semitones: 0.0,
            formant_semitones: 0.0,
            quality: Quality::Balanced,
            filters: vec![
                FilterConfig::NoiseReduction {
                    enabled: true,
                    strength: DEFAULT_NOISE_STRENGTH,
                },
                FilterConfig::HighPass {
                    enabled: true,
                    cutoff_hz: 350.0,
                },
                FilterConfig::Equalizer {
                    enabled: true,
                    low_db: -14.0,
                    mid_db: 3.0,
                    high_db: -14.0,
                },
                FilterConfig::Distortion {
                    enabled: true,
                    drive: 2.2,
                    crush_bits: 12,
                    mix: 0.4,
                },
            ],
        },
        Preset {
            id: PRESET_HELIUM.into(),
            name: "Gas Helio".into(),
            builtin: true,
            pitch_semitones: 6.0,
            formant_semitones: 4.5,
            quality: Quality::Balanced,
            filters: vec![
                FilterConfig::NoiseReduction {
                    enabled: true,
                    strength: DEFAULT_NOISE_STRENGTH,
                },
                FilterConfig::HighPass {
                    enabled: true,
                    cutoff_hz: 120.0,
                },
                FilterConfig::Equalizer {
                    enabled: true,
                    low_db: -3.0,
                    mid_db: 2.0,
                    high_db: 1.5,
                },
            ],
        },
        Preset {
            id: PRESET_RADIO_DEMON.into(),
            name: "Entidad Eléctrica".into(),
            builtin: true,
            pitch_semitones: -5.5,
            formant_semitones: -2.5,
            quality: Quality::Balanced,
            filters: vec![
                FilterConfig::NoiseReduction {
                    enabled: true,
                    strength: DEFAULT_NOISE_STRENGTH,
                },
                FilterConfig::RingMod {
                    enabled: true,
                    frequency_hz: 45.0,
                    mix: 0.4,
                },
                FilterConfig::Chorus {
                    enabled: true,
                    rate_hz: 2.5,
                    depth_ms: 5.0,
                    mix: 0.5,
                },
                FilterConfig::Reverb {
                    enabled: true,
                    room_size: 0.8,
                    damping: 0.4,
                    mix: 0.4,
                },
            ],
        },
    ]
}

