use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use serde::{Deserialize, Serialize};

use crate::clone::VoiceCloneSession;
use crate::config::Config;
use crate::math::linear_to_db;
use crate::presets::{Preset, PRESET_NATURAL};
use crate::Quality;

pub const SPECTRUM_BANDS: usize = 8;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PROTOCOL_VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceInfo {
    pub id: u32,
    pub name: String,
    pub description: String,
    pub media_class: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SoundClipInfo {
    pub id: String,
    pub name: String,
    pub duration_secs: f32,
    pub builtin: bool,
}

fn default_neg_inf_db() -> f32 {
    -120.0
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Snapshot {
    pub daemon_version: String,
    pub protocol_version: u32,
    pub running: bool,
    pub selected_input: Option<String>,
    pub selected_input_description: Option<String>,
    pub virtual_source: String,
    pub sample_rate: u32,
    pub channels: u32,
    pub quantum: u32,
    pub latency_ms: f32,
    pub dsp_latency_ms: f32,
    pub total_latency_ms: f32,
    pub input_peak_db: f32,
    pub output_peak_db: f32,
    #[serde(default = "default_neg_inf_db")]
    pub input_rms_db: f32,
    #[serde(default = "default_neg_inf_db")]
    pub output_rms_db: f32,
    #[serde(default)]
    pub gate_reduction_db: f32,
    #[serde(default)]
    pub comp_reduction_db: f32,
    #[serde(default)]
    pub spectrum_db: Vec<f32>,
    /// Number of input samples that reached digital full scale. This is
    /// cumulative for the lifetime of the daemon and helps diagnose a hot
    /// physical input or an excessive preset gain.
    #[serde(default)]
    pub input_clip_count: u64,
    pub xruns: u64,
    pub underruns: u64,
    pub overflows: u64,
    pub capture_blocks: u64,
    pub playback_blocks: u64,
    pub capture_frames: u64,
    pub playback_frames: u64,
    pub ring_fill: u64,
    pub gain_db: f32,
    pub preset_gain_db: f32,
    pub muted: bool,
    #[serde(default)]
    pub bypass: bool,
    #[serde(default)]
    pub monitor_enabled: bool,
    #[serde(default)]
    pub monitor_gain_db: f32,
    #[serde(default)]
    pub loop_test_state: String,
    #[serde(default)]
    pub active_sound_clip: Option<String>,
    #[serde(default)]
    pub sound_clips: Vec<SoundClipInfo>,
    pub active_preset: String,
    pub active_preset_name: String,
    pub presets: Vec<Preset>,
    pub pitch_semitones: f32,
    pub formant_semitones: f32,
    pub quality: Quality,
    pub noise_reduction_strength: Option<f32>,
    pub speaker_lock_enabled: bool,
    pub speaker_lock_available: bool,
    pub speaker_lock_profile: String,
    pub speaker_score: f32,
    pub speaker_target: bool,
    pub speaker_vad: bool,
    #[serde(default)]
    pub speaker_enroll_progress: Option<f32>,
    pub speaker_status: String,
    pub voice_profiles: Vec<String>,
    pub models_installed: bool,
    pub devices: Vec<DeviceInfo>,
    #[serde(default)]
    pub config: Config,
    #[serde(default)]
    pub clone_session: VoiceCloneSession,
    pub error: Option<String>,
}

impl Snapshot {
    pub fn initial() -> Self {
        Self {
            daemon_version: VERSION.to_string(),
            protocol_version: PROTOCOL_VERSION,
            virtual_source: "mvx_mic".to_string(),
            sample_rate: 48_000,
            channels: 2,
            quantum: 256,
            latency_ms: 0.0,
            dsp_latency_ms: 0.0,
            total_latency_ms: 0.0,
            input_peak_db: -120.0,
            output_peak_db: -120.0,
            input_rms_db: -120.0,
            output_rms_db: -120.0,
            gate_reduction_db: 0.0,
            comp_reduction_db: 0.0,
            spectrum_db: vec![-120.0; SPECTRUM_BANDS],
            gain_db: 0.0,
            preset_gain_db: 0.0,
            monitor_gain_db: 0.0,
            loop_test_state: "inactivo".to_string(),
            active_preset: PRESET_NATURAL.to_string(),
            active_preset_name: "Natural".to_string(),
            quality: Quality::Balanced,
            voice_profiles: Vec::new(),
            speaker_status: "desactivado".to_string(),
            ..Self::default()
        }
    }
}

/// State shared between the PipeWire/audio thread and the IPC thread.
///
/// The audio callback only touches the atomics. The `Snapshot` is updated from
/// the PipeWire main loop thread and from the IPC thread, never from the RT
/// process callback.
pub struct SharedState {
    inner: RwLock<Snapshot>,
    input_peak: AtomicU32,
    output_peak: AtomicU32,
    input_rms: AtomicU32,
    output_rms: AtomicU32,
    gate_reduction_db: AtomicU32,
    comp_reduction_db: AtomicU32,
    spectrum_bands: [AtomicU32; SPECTRUM_BANDS],
    input_clip_count: AtomicU64,
    running: AtomicBool,
    xruns: AtomicU64,
    underruns: AtomicU64,
    overflows: AtomicU64,
    capture_blocks: AtomicU64,
    playback_blocks: AtomicU64,
    capture_frames: AtomicU64,
    playback_frames: AtomicU64,
    ring_fill: AtomicU64,
    speaker_vad: AtomicBool,
    speaker_threshold: AtomicU32,
    speaker_hold_ms: AtomicU32,
    speaker_gate: SpeakerGate,
    config_had_parse_error: AtomicBool,
    loop_playing_rt: AtomicBool,
    sound_finished_rt: AtomicBool,
}

/// Atomics shared with the audio callback for the speaker gate.
pub struct SpeakerGate {
    pub enabled: Arc<AtomicBool>,
    pub available: Arc<AtomicBool>,
    pub target: Arc<AtomicBool>,
    pub score: Arc<AtomicU32>,
}

impl SpeakerGate {
    pub fn new() -> Self {
        Self {
            enabled: Arc::new(AtomicBool::new(false)),
            available: Arc::new(AtomicBool::new(false)),
            target: Arc::new(AtomicBool::new(false)),
            score: Arc::new(AtomicU32::new(0.0f32.to_bits())),
        }
    }
}

impl Default for SpeakerGate {
    fn default() -> Self {
        Self::new()
    }
}

impl SharedState {
    pub fn new(config: &Config) -> Self {
        let mut snap = Snapshot::initial();
        snap.quantum = config.audio.quantum;
        snap.sample_rate = config.audio.sample_rate;
        snap.virtual_source = config.audio.virtual_source_name.clone();
        snap.gain_db = config.audio.gain_db;
        snap.muted = config.audio.mute;
        snap.selected_input = config.audio.input.clone();
        snap.active_preset = config.presets.active.clone();
        snap.quality = config.dsp.default_quality;
        snap.monitor_enabled = config.audio.monitor_enabled;
        snap.monitor_gain_db = config.audio.monitor_gain_db;
        snap.config = config.clone();
        Self {
            inner: RwLock::new(snap),
            input_peak: AtomicU32::new(0.0f32.to_bits()),
            output_peak: AtomicU32::new(0.0f32.to_bits()),
            input_rms: AtomicU32::new(0.0f32.to_bits()),
            output_rms: AtomicU32::new(0.0f32.to_bits()),
            gate_reduction_db: AtomicU32::new(0.0f32.to_bits()),
            comp_reduction_db: AtomicU32::new(0.0f32.to_bits()),
            spectrum_bands: std::array::from_fn(|_| AtomicU32::new((-60.0f32).to_bits())),
            input_clip_count: AtomicU64::new(0),
            running: AtomicBool::new(false),
            xruns: AtomicU64::new(0),
            underruns: AtomicU64::new(0),
            overflows: AtomicU64::new(0),
            capture_blocks: AtomicU64::new(0),
            playback_blocks: AtomicU64::new(0),
            capture_frames: AtomicU64::new(0),
            playback_frames: AtomicU64::new(0),
            ring_fill: AtomicU64::new(0),
            speaker_vad: AtomicBool::new(false),
            speaker_threshold: AtomicU32::new(0.72f32.to_bits()),
            speaker_hold_ms: AtomicU32::new(300),
            speaker_gate: SpeakerGate::new(),
            config_had_parse_error: AtomicBool::new(false),
            loop_playing_rt: AtomicBool::new(false),
            sound_finished_rt: AtomicBool::new(false),
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let mut snap = self.inner.read().expect("state poisoned").clone();
        snap.running = self.running.load(Ordering::Relaxed);
        if self.loop_playing_rt.load(Ordering::Relaxed) && snap.loop_test_state == "recording" {
            snap.loop_test_state = "playing".into();
        }
        if self.sound_finished_rt.load(Ordering::Relaxed) {
            snap.active_sound_clip = None;
        }
        snap.input_peak_db = linear_to_db(f32::from_bits(self.input_peak.load(Ordering::Relaxed)));
        snap.output_peak_db =
            linear_to_db(f32::from_bits(self.output_peak.load(Ordering::Relaxed)));
        snap.input_rms_db = linear_to_db(f32::from_bits(self.input_rms.load(Ordering::Relaxed)));
        snap.output_rms_db = linear_to_db(f32::from_bits(self.output_rms.load(Ordering::Relaxed)));
        snap.gate_reduction_db = f32::from_bits(self.gate_reduction_db.load(Ordering::Relaxed));
        snap.comp_reduction_db = f32::from_bits(self.comp_reduction_db.load(Ordering::Relaxed));
        snap.spectrum_db = self
            .spectrum_bands
            .iter()
            .map(|b| f32::from_bits(b.load(Ordering::Relaxed)))
            .collect();
        snap.input_clip_count = self.input_clip_count.load(Ordering::Relaxed);
        snap.xruns = self.xruns.load(Ordering::Relaxed);
        snap.underruns = self.underruns.load(Ordering::Relaxed);
        snap.overflows = self.overflows.load(Ordering::Relaxed);
        snap.capture_blocks = self.capture_blocks.load(Ordering::Relaxed);
        snap.playback_blocks = self.playback_blocks.load(Ordering::Relaxed);
        snap.capture_frames = self.capture_frames.load(Ordering::Relaxed);
        snap.playback_frames = self.playback_frames.load(Ordering::Relaxed);
        snap.ring_fill = self.ring_fill.load(Ordering::Relaxed);
        snap.speaker_lock_available = self.speaker_gate.available.load(Ordering::Relaxed);
        snap.speaker_target = self.speaker_gate.target.load(Ordering::Relaxed);
        snap.speaker_vad = self.speaker_vad.load(Ordering::Relaxed);
        snap.speaker_score = f32::from_bits(self.speaker_gate.score.load(Ordering::Relaxed));
        let rate = snap.sample_rate.max(1) as f32;
        // `ring_fill` stores mono frames; playback duplicates each frame across
        // all output channels.
        let buffered_frames = snap.ring_fill + snap.quantum as u64;
        snap.latency_ms = buffered_frames as f32 * 1000.0 / rate;
        snap.total_latency_ms = snap.latency_ms + snap.dsp_latency_ms;
        snap
    }

    pub fn update<F: FnOnce(&mut Snapshot)>(&self, f: F) {
        let mut snap = self.inner.write().expect("state poisoned");
        f(&mut snap);
    }

    pub fn set_devices(&self, devices: Vec<DeviceInfo>) {
        self.update(|s| s.devices = devices);
    }

    pub fn set_selected_input(&self, name: Option<String>, description: Option<String>) {
        self.update(|s| {
            s.selected_input = name;
            s.selected_input_description = description;
        });
    }

    pub fn set_format(&self, sample_rate: u32, channels: u32) {
        self.update(|s| {
            s.sample_rate = sample_rate;
            s.channels = channels;
        });
    }

    pub fn set_running(&self, running: bool) {
        self.running.store(running, Ordering::Relaxed);
    }

    pub fn set_error(&self, error: Option<String>) {
        self.update(|s| s.error = error);
    }

    pub fn set_config(&self, config: &Config) {
        self.update(|s| s.config = config.clone());
    }

    pub fn set_clone_session(&self, session: &VoiceCloneSession) {
        self.update(|s| s.clone_session = session.clone());
    }

    pub fn set_gain(&self, gain_db: f32, muted: bool) {
        self.update(|s| {
            s.gain_db = gain_db;
            s.muted = muted;
        });
    }

    pub fn set_latency(&self, quantum: u32, latency_ms: f32) {
        self.update(|s| {
            s.quantum = quantum;
            s.latency_ms = latency_ms;
            s.total_latency_ms = latency_ms + s.dsp_latency_ms;
        });
    }

    pub fn set_dsp_latency(&self, latency_ms: f32) {
        self.update(|s| {
            s.dsp_latency_ms = latency_ms;
            s.total_latency_ms = s.latency_ms + latency_ms;
        });
    }

    pub fn set_preset_state(&self, preset: &Preset) {
        self.update(|s| {
            s.active_preset = preset.id.clone();
            s.active_preset_name = preset.name.clone();
            s.pitch_semitones = preset.pitch_semitones;
            s.formant_semitones = preset.formant_semitones;
            s.quality = preset.quality;
            s.preset_gain_db = preset.gain_db();
            s.noise_reduction_strength = preset.noise_reduction();
            s.speaker_lock_enabled = preset.speaker_lock().is_some();
            s.speaker_lock_profile = preset
                .speaker_lock()
                .map(|lock| lock.profile)
                .unwrap_or_default();
        });
    }

    pub fn set_presets(&self, presets: Vec<Preset>) {
        self.update(|s| s.presets = presets);
    }

    pub fn set_active_preset_id(&self, id: String) {
        self.update(|s| s.active_preset = id);
    }

    pub fn set_voice_profiles(&self, profiles: Vec<String>) {
        self.update(|s| s.voice_profiles = profiles);
    }

    pub fn set_models_installed(&self, installed: bool) {
        self.update(|s| s.models_installed = installed);
    }

    pub fn models_installed(&self) -> bool {
        self.inner.read().expect("state poisoned").models_installed
    }

    pub fn set_speaker_status(&self, status: impl Into<String>) {
        self.update(|s| s.speaker_status = status.into());
    }

    pub fn set_speaker_enroll_progress(&self, progress: Option<f32>) {
        self.update(|s| s.speaker_enroll_progress = progress.map(|p| p.clamp(0.0, 1.0)));
    }

    pub fn set_bypass(&self, bypass: bool) {
        self.update(|s| s.bypass = bypass);
    }

    pub fn set_monitor(&self, enabled: bool, gain_db: f32) {
        self.update(|s| {
            s.monitor_enabled = enabled;
            s.monitor_gain_db = gain_db;
        });
    }

    pub fn set_loop_test_state(&self, state: impl Into<String>) {
        self.loop_playing_rt.store(false, Ordering::Relaxed);
        self.update(|s| s.loop_test_state = state.into());
    }

    pub fn mark_loop_playing_rt(&self) {
        self.loop_playing_rt.store(true, Ordering::Relaxed);
    }

    pub fn set_soundboard(&self, clips: Vec<SoundClipInfo>, active: Option<String>) {
        self.sound_finished_rt.store(false, Ordering::Relaxed);
        self.update(|s| {
            s.sound_clips = clips;
            s.active_sound_clip = active;
        });
    }

    pub fn set_active_sound_clip(&self, active: Option<String>) {
        self.sound_finished_rt.store(false, Ordering::Relaxed);
        self.update(|s| s.active_sound_clip = active);
    }

    pub fn mark_sound_finished_rt(&self) {
        self.sound_finished_rt.store(true, Ordering::Relaxed);
    }

    pub fn set_config_parse_error(&self, had_error: bool) {
        self.config_had_parse_error
            .store(had_error, Ordering::Relaxed);
    }

    pub fn config_had_parse_error(&self) -> bool {
        self.config_had_parse_error.load(Ordering::Relaxed)
    }

    pub fn set_speaker_metrics(&self, score: f32, target: bool, vad: bool) {
        self.speaker_gate
            .score
            .store(score.to_bits(), Ordering::Relaxed);
        self.speaker_gate.target.store(target, Ordering::Relaxed);
        self.speaker_vad.store(vad, Ordering::Relaxed);
    }

    pub fn set_speaker_config(&self, threshold: f32, hold_ms: u32) {
        self.speaker_threshold
            .store(threshold.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        self.speaker_hold_ms
            .store(hold_ms.min(5_000), Ordering::Relaxed);
    }

    pub fn speaker_config(&self) -> (f32, u32) {
        (
            f32::from_bits(self.speaker_threshold.load(Ordering::Relaxed)),
            self.speaker_hold_ms.load(Ordering::Relaxed),
        )
    }

    pub fn set_speaker_enabled(&self, enabled: bool, available: bool) {
        self.speaker_gate
            .enabled
            .store(enabled && available, Ordering::Relaxed);
        self.speaker_gate
            .available
            .store(available, Ordering::Relaxed);
    }

    pub fn speaker_gate(&self) -> SpeakerGate {
        SpeakerGate {
            enabled: self.speaker_gate.enabled.clone(),
            available: self.speaker_gate.available.clone(),
            target: self.speaker_gate.target.clone(),
            score: self.speaker_gate.score.clone(),
        }
    }

    pub fn set_peak(&self, input: f32) {
        self.input_peak.store(input.to_bits(), Ordering::Relaxed);
    }

    pub fn set_output_peak(&self, output: f32) {
        self.output_peak.store(output.to_bits(), Ordering::Relaxed);
    }

    pub fn set_rms(&self, input: f32, output: f32) {
        self.input_rms.store(input.to_bits(), Ordering::Relaxed);
        self.output_rms.store(output.to_bits(), Ordering::Relaxed);
    }

    pub fn set_dynamics_reduction(&self, gate_db: f32, comp_db: f32) {
        self.gate_reduction_db
            .store(gate_db.to_bits(), Ordering::Relaxed);
        self.comp_reduction_db
            .store(comp_db.to_bits(), Ordering::Relaxed);
    }

    pub fn set_spectrum(&self, bands: &[f32; SPECTRUM_BANDS]) {
        for (slot, val) in self.spectrum_bands.iter().zip(bands.iter()) {
            slot.store(val.to_bits(), Ordering::Relaxed);
        }
    }

    pub fn add_input_clip(&self, samples: u64) {
        if samples > 0 {
            self.input_clip_count.fetch_add(samples, Ordering::Relaxed);
        }
    }

    pub fn inc_xrun(&self) {
        self.xruns.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_underrun(&self) {
        self.underruns.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_overflow(&self) {
        self.overflows.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_capture_block(&self, frames: usize) {
        self.capture_blocks.fetch_add(1, Ordering::Relaxed);
        self.capture_frames
            .fetch_add(frames as u64, Ordering::Relaxed);
    }

    pub fn inc_playback_block(&self, frames: usize) {
        self.playback_blocks.fetch_add(1, Ordering::Relaxed);
        self.playback_frames
            .fetch_add(frames as u64, Ordering::Relaxed);
    }

    pub fn inc_error(&self) {
        self.inc_xrun();
    }

    pub fn set_ring_fill(&self, samples: usize) {
        self.ring_fill.store(samples as u64, Ordering::Relaxed);
    }
}

