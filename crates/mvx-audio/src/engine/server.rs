use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use pipewire as pw;
use rtrb::{Producer, RingBuffer};
use tracing::debug;

use mvx_core::{Config, DeviceInfo, Preset, PresetStore, SharedState};

use crate::engine::types::{Capture, NodeMeta, Playback, PortMeta, RING_CAPACITY, SAMPLE_RATE};
use crate::engine::virtual_source::{create_virtual_source, roundtrip};
use crate::speaker::SpeakerWorker;

pub(crate) struct Engine {
    // Drop order matters: stop audio objects before the core/loop.
    pub(crate) capture: Option<Capture>,
    pub(crate) playback: Option<Playback>,
    pub(crate) monitor_playback: Option<Playback>,
    pub(crate) links: Vec<pw::link::Link>,
    pub(crate) linked_ports: HashSet<(u32, u32)>,
    pub(crate) _virtual_listener: Option<pw::proxy::ProxyListener>,
    pub(crate) _virtual_node: Option<pw::node::Node>,
    pub(crate) virtual_node_id: Option<u32>,
    pub(crate) _registry_listener: pw::registry::Listener,
    pub(crate) _registry: pw::registry::RegistryRc,
    pub(crate) core: pw::core::CoreRc,
    pub(crate) mainloop: pw::main_loop::MainLoopRc,

    pub(crate) shared: Arc<SharedState>,
    pub(crate) config: Config,
    pub(crate) nodes: Rc<RefCell<HashMap<u32, NodeMeta>>>,
    pub(crate) ports: Rc<RefCell<HashMap<u32, PortMeta>>>,
    pub(crate) dirty: Rc<Cell<bool>>,
    pub(crate) selected_input: Option<String>,
    pub(crate) presets: PresetStore,
    pub(crate) active_preset: Preset,
    pub(crate) master_gain_db: f32,
    pub(crate) gain: Arc<AtomicU32>,
    pub(crate) mute: Arc<AtomicBool>,
    pub(crate) pitch_control: Arc<AtomicU32>,
    pub(crate) formant_control: Arc<AtomicU32>,
    pub(crate) noise_strength: Arc<AtomicU32>,
    pub(crate) noise_enabled: Arc<AtomicBool>,
    pub(crate) speaker_lookahead_ms: Arc<AtomicU32>,
    pub(crate) bypass: Arc<AtomicBool>,
    pub(crate) monitor_enabled: Arc<AtomicBool>,
    pub(crate) monitor_gain: Arc<AtomicU32>,
    pub(crate) loop_state: Arc<AtomicU32>,
    pub(crate) sounds: Arc<Vec<mvx_core::LoadedSound>>,
    pub(crate) active_sound_index: Arc<std::sync::atomic::AtomicI32>,
    pub(crate) active_sound_cursor: Arc<std::sync::atomic::AtomicUsize>,
    pub(crate) speaker: Option<SpeakerWorker>,
    pub(crate) neural_worker: Option<crate::neural_vc::NeuralVoiceWorker>,
    pub(crate) filter_producer: Option<Producer<Preset>>,
    pub(crate) last_retry: Instant,
    pub(crate) link_warned: bool,
    pub(crate) presets_dirty: bool,
    pub(crate) last_presets_save: Instant,
}

impl Engine {
    pub(crate) fn new(
        mainloop: pw::main_loop::MainLoopRc,
        core: pw::core::CoreRc,
        registry: pw::registry::RegistryRc,
        shared: Arc<SharedState>,
        config: Config,
    ) -> Result<Self> {
        let nodes = Rc::new(RefCell::new(HashMap::new()));
        let ports = Rc::new(RefCell::new(HashMap::new()));
        let dirty = Rc::new(Cell::new(false));

        let nodes_reg = nodes.clone();
        let ports_reg = ports.clone();
        let dirty_reg = dirty.clone();
        let registry_listener = registry
            .add_listener_local()
            .global(move |global| {
                let Some(props) = global.props else { return };
                match global.type_ {
                    pw::types::ObjectType::Node => {
                        let name = props.get("node.name").unwrap_or("").to_string();
                        let media_class = props.get("media.class").unwrap_or("").to_string();
                        let description = props
                            .get("node.description")
                            .or_else(|| props.get("node.nick"))
                            .or_else(|| props.get("device.description"))
                            .unwrap_or(&name)
                            .to_string();
                        if name.is_empty() {
                            return;
                        }
                        nodes_reg.borrow_mut().insert(
                            global.id,
                            NodeMeta {
                                id: global.id,
                                name,
                                description,
                                media_class,
                            },
                        );
                        dirty_reg.set(true);
                    }
                    pw::types::ObjectType::Port => {
                        let node_id = props
                            .get("node.id")
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(0);
                        if node_id == 0 {
                            return;
                        }
                        ports_reg.borrow_mut().insert(
                            global.id,
                            PortMeta {
                                id: global.id,
                                node_id,
                                name: props.get("port.name").unwrap_or("").to_string(),
                                direction: props.get("port.direction").unwrap_or("").to_string(),
                                channel: props.get("audio.channel").map(str::to_string),
                            },
                        );
                    }
                    _ => {}
                }
            })
            .global_remove({
                let nodes = nodes.clone();
                let ports = ports.clone();
                let dirty = dirty.clone();
                move |id| {
                    nodes.borrow_mut().remove(&id);
                    ports.borrow_mut().remove(&id);
                    dirty.set(true);
                }
            })
            .register();

        // Let the registry deliver its initial globals before we create nodes.
        roundtrip(&mainloop, &core)?;

        let (virtual_node, virtual_listener, virtual_node_id) = create_virtual_source(
            &mainloop,
            &core,
            &registry,
            &nodes,
            &config.audio.virtual_source_name,
            &config.audio.virtual_source_description,
            config.audio.quantum,
            config.audio.lock_quantum,
        )?;

        let (mut presets, presets_corrupt) = PresetStore::load_with_status();
        presets.ensure_builtins();
        let active_preset = presets
            .active(&config.presets.active)
            .cloned()
            .unwrap_or_else(|| presets.presets[0].clone());
        if !presets_corrupt {
            let _ = presets.save();
        } else {
            shared.set_error(Some(
                "presets.toml corrupto: se usaron presets por defecto (respaldo en presets.toml.bak)"
                    .into(),
            ));
        }

        let master_gain_db = config.audio.gain_db;
        let preset_gain_db = active_preset.gain_db();
        let total_gain_db = master_gain_db + preset_gain_db;
        let gain = Arc::new(AtomicU32::new(total_gain_db.to_bits()));
        let mute = Arc::new(AtomicBool::new(config.audio.mute));
        let pitch_control = Arc::new(AtomicU32::new(active_preset.pitch_semitones.to_bits()));
        let formant_control = Arc::new(AtomicU32::new(active_preset.formant_semitones.to_bits()));
        let noise_strength = Arc::new(AtomicU32::new(
            active_preset
                .noise_reduction()
                .unwrap_or(mvx_core::presets::DEFAULT_NOISE_STRENGTH)
                .to_bits(),
        ));
        let noise_enabled = Arc::new(AtomicBool::new(active_preset.noise_reduction().is_some()));
        let speaker_lookahead_ms = Arc::new(AtomicU32::new(
            active_preset
                .speaker_lock()
                .map(|l| l.lookahead_ms)
                .unwrap_or(120),
        ));
        let bypass = Arc::new(AtomicBool::new(false));
        let monitor_enabled = Arc::new(AtomicBool::new(config.audio.monitor_enabled));
        let monitor_gain_lin = 10f32.powf(config.audio.monitor_gain_db / 20.0);
        let monitor_gain = Arc::new(AtomicU32::new(monitor_gain_lin.to_bits()));
        let loop_state = Arc::new(AtomicU32::new(0));
        let sounds = Arc::new(mvx_core::load_all_sounds());
        let active_sound_index = Arc::new(std::sync::atomic::AtomicI32::new(-1));
        let active_sound_cursor = Arc::new(std::sync::atomic::AtomicUsize::new(0));

        let mut engine = Self {
            capture: None,
            playback: None,
            monitor_playback: None,
            links: Vec::new(),
            linked_ports: HashSet::new(),
            _virtual_listener: virtual_listener,
            _virtual_node: virtual_node,
            virtual_node_id: Some(virtual_node_id),
            _registry_listener: registry_listener,
            _registry: registry,
            core,
            mainloop,
            shared,
            config,
            nodes,
            ports,
            dirty,
            selected_input: None,
            presets,
            active_preset,
            master_gain_db,
            gain,
            mute,
            pitch_control,
            formant_control,
            noise_strength,
            noise_enabled,
            speaker_lookahead_ms,
            bypass,
            monitor_enabled,
            monitor_gain,
            loop_state,
            sounds,
            active_sound_index,
            active_sound_cursor,
            speaker: None,
            neural_worker: None,
            filter_producer: None,
            last_retry: Instant::now() - Duration::from_secs(10),
            link_warned: false,
            presets_dirty: false,
            last_presets_save: Instant::now(),
        };

        let clip_infos: Vec<_> = engine.sounds.iter().map(|s| s.to_info()).collect();
        engine.shared.set_soundboard(clip_infos, None);
        engine.shared.set_monitor(
            engine.config.audio.monitor_enabled,
            engine.config.audio.monitor_gain_db,
        );
        engine.shared.set_loop_test_state("idle");

        engine.shared.set_presets(engine.presets.presets.clone());
        engine.shared.set_preset_state(&engine.active_preset);
        engine
            .shared
            .set_voice_profiles(mvx_core::list_voice_profiles());
        engine.shared.set_models_installed(
            mvx_core::speaker_model_path().exists() && mvx_core::vad_model_path().exists(),
        );
        engine.refresh_devices();
        engine.selected_input = engine
            .config
            .audio
            .input
            .clone()
            .filter(|name| engine.nodes.borrow().values().any(|n| &n.name == name))
            .or_else(|| engine.physical_devices().first().map(|d| d.name.clone()));

        if let Some(name) = engine.selected_input.clone() {
            let desc = engine
                .nodes
                .borrow()
                .values()
                .find(|n| n.name == name)
                .map(|n| n.description.clone());
            engine.shared.set_selected_input(Some(name), desc);
        }

        engine.rebuild_audio_path()?;
        engine.update_latency();
        Ok(engine)
    }

    pub(crate) fn physical_devices(&self) -> Vec<DeviceInfo> {
        let virtual_name = &self.config.audio.virtual_source_name;
        let mut devices: Vec<_> = self
            .nodes
            .borrow()
            .values()
            .filter(|n| n.media_class == "Audio/Source")
            .filter(|n| !n.name.starts_with("mvx."))
            .filter(|n| !n.name.contains(".monitor"))
            .filter(|n| !n.name.contains("echo-cancel"))
            .filter(|n| &n.name != virtual_name)
            .map(|n| DeviceInfo {
                id: n.id,
                name: n.name.clone(),
                description: n.description.clone(),
                media_class: n.media_class.clone(),
            })
            .collect();
        devices.sort_by(|a, b| {
            a.description
                .to_lowercase()
                .cmp(&b.description.to_lowercase())
        });
        devices
    }

    pub(crate) fn refresh_devices(&self) {
        self.shared.set_devices(self.physical_devices());
    }

    pub(crate) fn update_latency(&self) {
        let quantum = self.config.audio.quantum.max(1);
        let latency_ms = quantum as f32 * 1000.0 / SAMPLE_RATE as f32;
        self.shared.set_latency(quantum, latency_ms);
    }

    pub(crate) fn update_gain_atomic(&self) {
        let preset_gain = self.active_preset.gain_db();
        let total = (self.master_gain_db + preset_gain).clamp(-72.0, 36.0);
        self.gain.store(total.to_bits(), Ordering::Relaxed);
        self.shared
            .set_gain(self.master_gain_db, self.mute.load(Ordering::Relaxed));
    }

    pub(crate) fn needs_rebuild(&self, next: &Preset) -> bool {
        let old = &self.active_preset;
        old.quality != next.quality
            || old.speaker_lock().is_some() != next.speaker_lock().is_some()
            || old.neural_voice().is_some() != next.neural_voice().is_some()
            || old
                .speaker_lock()
                .zip(next.speaker_lock())
                .map(|(a, b)| a.profile != b.profile)
                .unwrap_or(false)
            || old
                .neural_voice()
                .zip(next.neural_voice())
                .map(|(a, b)| a.target_name != b.target_name)
                .unwrap_or(false)
    }

    pub(crate) fn apply_preset(&mut self, mut preset: Preset, rebuild: bool) -> Result<()> {
        preset.normalize();
        let rebuild = rebuild || self.needs_rebuild(&preset);
        self.active_preset = preset.clone();
        let active_changed = self.config.presets.active != preset.id;
        self.config.presets.active = preset.id.clone();
        if active_changed {
            if let Err(err) = self.config.save() {
                debug!("no se pudo guardar el preset activo: {err}");
            }
        }
        self.shared.set_preset_state(&preset);
        self.shared.set_presets(self.presets.presets.clone());
        self.pitch_control
            .store(preset.pitch_semitones.to_bits(), Ordering::Relaxed);
        self.formant_control
            .store(preset.formant_semitones.to_bits(), Ordering::Relaxed);
        self.noise_strength.store(
            preset
                .noise_reduction()
                .unwrap_or(mvx_core::presets::DEFAULT_NOISE_STRENGTH)
                .to_bits(),
            Ordering::Relaxed,
        );
        self.noise_enabled
            .store(preset.noise_reduction().is_some(), Ordering::Relaxed);
        if let Some(lock) = preset.speaker_lock() {
            self.speaker_lookahead_ms
                .store(lock.lookahead_ms, Ordering::Relaxed);
            self.shared.set_speaker_config(lock.threshold, lock.hold_ms);
        }
        self.update_gain_atomic();
        if let Some(prod) = self.filter_producer.as_mut() {
            let _ = prod.push(preset);
        }
        if rebuild {
            self.rebuild_audio_path()?;
        }
        Ok(())
    }

    pub(crate) fn mark_presets_dirty(&mut self) {
        self.presets_dirty = true;
    }

    pub(crate) fn flush_presets(&mut self, force: bool) {
        if !self.presets_dirty {
            return;
        }
        if !force && self.last_presets_save.elapsed() < Duration::from_millis(500) {
            return;
        }
        self.presets_dirty = false;
        self.last_presets_save = Instant::now();
        if let Err(err) = self.presets.save() {
            self.shared
                .set_error(Some(format!("no se pudo guardar presets.toml: {err}")));
        }
    }

    pub(crate) fn handle_command(&mut self, command: crate::engine::AudioCommand) {
        use crate::engine::AudioCommand;

        match command {
            AudioCommand::SetInput(name) => {
                debug!("set input: {name}");
                self.selected_input = Some(name.clone());
                let desc = self
                    .nodes
                    .borrow()
                    .values()
                    .find(|n| n.name == name)
                    .map(|n| n.description.clone());
                self.shared.set_selected_input(Some(name.clone()), desc);
                self.config.audio.input = Some(name);
                if let Err(err) = self.config.save() {
                    debug!("no se pudo guardar la entrada en config: {err}");
                }
                self.shared.set_error(None);
                if let Err(err) = self.rebuild_audio_path() {
                    self.shared
                        .set_error(Some(format!("no se pudo cambiar de entrada: {err}")));
                }
            }
            AudioCommand::SetGain(gain_db) => {
                self.master_gain_db = gain_db.clamp(-60.0, 24.0);
                self.config.audio.gain_db = self.master_gain_db;
                self.update_gain_atomic();
                let _ = self.config.save();
            }
            AudioCommand::SetMute(mute) => {
                self.mute.store(mute, Ordering::Relaxed);
                self.config.audio.mute = mute;
                let _ = self.config.save();
                self.update_gain_atomic();
            }
            AudioCommand::ApplyPreset { id } => {
                let Some(preset) = self.presets.find(&id).cloned() else {
                    self.shared
                        .set_error(Some(format!("no existe el preset {id}")));
                    return;
                };
                self.flush_presets(true);
                if let Err(err) = self.apply_preset(preset, false) {
                    self.shared
                        .set_error(Some(format!("no se pudo aplicar el preset: {err}")));
                }
            }
            AudioCommand::UpsertPreset { preset, activate } => {
                if let Err(err) = self.presets.upsert(preset.clone()) {
                    self.shared
                        .set_error(Some(format!("preset inválido: {err}")));
                    return;
                }
                self.mark_presets_dirty();
                self.shared.set_presets(self.presets.presets.clone());
                if activate {
                    let stored = self.presets.find(&preset.id).cloned().unwrap_or(preset);
                    if let Err(err) = self.apply_preset(stored, false) {
                        self.shared
                            .set_error(Some(format!("no se pudo aplicar el preset: {err}")));
                    }
                }
            }
            AudioCommand::DeletePreset { id } => match self.presets.remove(&id) {
                Ok(true) => {
                    self.mark_presets_dirty();
                    self.flush_presets(true);
                    self.shared.set_presets(self.presets.presets.clone());
                    if self.active_preset.id == id {
                        let natural = self
                            .presets
                            .find(mvx_core::PRESET_NATURAL)
                            .cloned()
                            .unwrap_or_else(|| self.presets.presets[0].clone());
                        let _ = self.apply_preset(natural, false);
                    }
                }
                Ok(false) => {}
                Err(err) => self.shared.set_error(Some(err.to_string())),
            },
            AudioCommand::ResetPreset { id } => match self.presets.reset_builtin(&id) {
                Ok(true) => {
                    self.mark_presets_dirty();
                    self.flush_presets(true);
                    self.shared.set_presets(self.presets.presets.clone());
                    if self.active_preset.id == id {
                        if let Some(preset) = self.presets.find(&id).cloned() {
                            let _ = self.apply_preset(preset, false);
                        }
                    }
                }
                Ok(false) => {}
                Err(err) => self.shared.set_error(Some(err.to_string())),
            },
            AudioCommand::EnrollVoice { name, seconds } => {
                if let Err(err) = mvx_core::validate_profile_name(&name) {
                    self.shared.set_error(Some(err));
                    return;
                }
                if let Some(speaker) = &self.speaker {
                    speaker.request_enrollment(name.clone(), seconds);
                    self.shared
                        .set_speaker_status(format!("enrolando «{name}» durante {seconds}s"));
                } else if !self.shared.models_installed() {
                    self.shared.set_speaker_status(
                        "instalá los modelos de voz antes de enrolar un perfil",
                    );
                } else if self.active_preset.speaker_lock().is_none() {
                    self.shared
                        .set_speaker_status("activá «Solo mi voz» antes de enrolar un perfil");
                } else {
                    self.shared
                        .set_speaker_status("no se pudo iniciar el analizador de voz");
                }
            }
            AudioCommand::DeleteVoice { name } => {
                if let Err(err) = mvx_core::validate_profile_name(&name) {
                    self.shared.set_error(Some(err));
                    return;
                }
                let path = mvx_core::profile_path(&name);
                match std::fs::remove_file(path) {
                    Ok(()) => {
                        self.shared
                            .set_voice_profiles(mvx_core::list_voice_profiles());
                        self.shared
                            .set_speaker_status(format!("voz {name} eliminada"));
                        let active_has_lock = self.active_preset.speaker_lock().is_some();
                        let mut changed = false;
                        if let Some(mut preset) = self.presets.find(&self.active_preset.id).cloned()
                        {
                            for filter in &mut preset.filters {
                                if let mvx_core::presets::FilterConfig::SpeakerLock {
                                    profile,
                                    ..
                                } = filter
                                {
                                    if profile == &name {
                                        profile.clear();
                                        changed = true;
                                    }
                                }
                            }
                            if changed {
                                let _ = self.presets.upsert(preset.clone());
                                self.mark_presets_dirty();
                                self.flush_presets(true);
                            }
                        }
                        if changed || active_has_lock {
                            if let Some(preset) = self.presets.find(&self.active_preset.id).cloned()
                            {
                                if let Err(err) = self.apply_preset(preset, true) {
                                    self.shared.set_error(Some(format!(
                                        "no se pudo recargar el perfil de voz: {err}"
                                    )));
                                }
                            } else if let Err(err) = self.rebuild_audio_path() {
                                self.shared.set_error(Some(format!(
                                    "no se pudo recargar el perfil de voz: {err}"
                                )));
                            }
                        }
                    }
                    Err(err) => self
                        .shared
                        .set_error(Some(format!("no se pudo borrar la voz {name}: {err}"))),
                }
            }
            AudioCommand::SetBypass(bypass) => {
                self.bypass.store(bypass, Ordering::Relaxed);
                self.shared.set_bypass(bypass);
            }
            AudioCommand::SetMonitor { enabled, gain_db } => {
                self.monitor_enabled.store(enabled, Ordering::Relaxed);
                let gain_lin = 10f32.powf(gain_db / 20.0);
                self.monitor_gain
                    .store(gain_lin.to_bits(), Ordering::Relaxed);
                self.config.audio.monitor_enabled = enabled;
                self.config.audio.monitor_gain_db = gain_db;
                let _ = self.config.save();
                self.shared.set_monitor(enabled, gain_db);
            }
            AudioCommand::StartLoopRecord => {
                self.loop_state.store(1, Ordering::Relaxed);
                self.shared.set_loop_test_state("recording");
            }
            AudioCommand::StopLoopTest => {
                self.loop_state.store(0, Ordering::Relaxed);
                self.shared.set_loop_test_state("idle");
            }
            AudioCommand::TriggerSound { id } => {
                if let Some(pos) = self.sounds.iter().position(|s| s.id == id) {
                    self.active_sound_cursor.store(0, Ordering::Relaxed);
                    self.active_sound_index.store(pos as i32, Ordering::Relaxed);
                    self.shared.set_active_sound_clip(Some(id));
                }
            }
            AudioCommand::StopSounds => {
                self.active_sound_index.store(-1, Ordering::Relaxed);
                self.shared.set_active_sound_clip(None);
            }
            AudioCommand::ResetConfig(target) => match target {
                mvx_core::ConfigResetTarget::All => {
                    self.config = Config::default();
                    let _ = self.config.save();
                    self.presets = PresetStore::default();
                    self.presets.ensure_builtins();
                    let _ = self.presets.save();
                    self.shared.set_config(&self.config);
                    self.shared.set_presets(self.presets.presets.clone());
                    let default_preset = self.presets.presets[0].clone();
                    let _ = self.apply_preset(default_preset, true);
                    self.shared.set_error(None);
                }
                mvx_core::ConfigResetTarget::Audio => {
                    self.config.audio = mvx_core::AudioConfig::default();
                    let _ = self.config.save();
                    self.shared.set_config(&self.config);
                    let _ = self.rebuild_audio_path();
                }
                mvx_core::ConfigResetTarget::Presets => {
                    self.presets = PresetStore::default();
                    self.presets.ensure_builtins();
                    let _ = self.presets.save();
                    self.shared.set_presets(self.presets.presets.clone());
                    let default_preset = self.presets.presets[0].clone();
                    let _ = self.apply_preset(default_preset, false);
                }
                mvx_core::ConfigResetTarget::Dsp => {
                    self.config.dsp = mvx_core::DspConfig::default();
                    let _ = self.config.save();
                    self.shared.set_config(&self.config);
                }
            },
            AudioCommand::CloneVoiceValidate(path_str) => {
                let mut session = mvx_core::VoiceCloneSession::default();
                let path = std::path::Path::new(&path_str);
                let resolved = mvx_core::clone::resolve_path(path);
                if let Err(e) = session.validate_source(&resolved) {
                    session.status = mvx_core::CloneStatus::Error;
                    session.status_message = e.to_string();
                } else {
                    let models_dir = mvx_core::models_dir();
                    match crate::neural_vc::NeuralVoiceConverter::new(&models_dir) {
                        Ok(converter) => {
                            match crate::neural_vc::decode_audio_file(&resolved, 48_000) {
                                Ok(samples) => match converter.extract_embedding_48k(&samples) {
                                    Ok(emb) => {
                                        if let Err(err) = mvx_core::clone::save_cloned_embedding(
                                            &session.name,
                                            &emb,
                                        ) {
                                            session.status_message =
                                                format!("Error guardando embedding: {err}");
                                        } else {
                                            session.model_target =
                                                "OpenVoice V2 (Neural Timbre ONNX)".into();
                                            session.status_message = format!(
                                                "IA Neural 256-dim lista | {:.1}s | F0: {:.0}Hz | Pitch: {:+.1}st",
                                                session.duration_secs, session.pitch_offset, session.pitch_offset
                                            );
                                        }
                                    }
                                    Err(err) => {
                                        session.status_message =
                                            format!("Error extracción embedding: {err}");
                                    }
                                },
                                Err(err) => {
                                    session.status_message =
                                        format!("Error decodificación audio: {err}");
                                }
                            }
                        }
                        Err(err) => {
                            session.status_message =
                                format!("Modelos neuronales no disponibles: {err}");
                        }
                    }
                }
                self.shared.set_clone_session(&session);
            }
            AudioCommand::CloneVoiceSave(session) => {
                let preset = session.to_preset();
                let _ = self.presets.upsert(preset.clone());
                self.mark_presets_dirty();
                self.flush_presets(true);
                self.shared.set_presets(self.presets.presets.clone());
                let _ = self.apply_preset(preset, true);
            }
            AudioCommand::ReloadAudio => {
                if let Err(err) = self.rebuild_audio_path() {
                    self.shared
                        .set_error(Some(format!("no se pudo recargar el audio: {err}")));
                }
            }
            AudioCommand::Rescan => {
                self.dirty.set(true);
            }
            AudioCommand::Tick => self.tick(),
            AudioCommand::Shutdown => {
                self.flush_presets(true);
                self.shared.set_running(false);
                self.mainloop.quit();
            }
        }
    }

    pub(crate) fn tick(&mut self) {
        if self.dirty.replace(false) {
            self.refresh_devices();
        }
        self.flush_presets(false);

        // If the selected physical source disappeared, fall back to the first one.
        let selected_exists = self
            .selected_input
            .as_ref()
            .map(|name| self.nodes.borrow().values().any(|n| &n.name == name))
            .unwrap_or(true);
        if !selected_exists {
            let fallback = self.physical_devices().first().map(|d| d.name.clone());
            self.selected_input = fallback.clone();
            self.shared.set_selected_input(
                fallback.clone(),
                fallback.as_ref().and_then(|name| {
                    self.nodes
                        .borrow()
                        .values()
                        .find(|n| &n.name == name)
                        .map(|n| n.description.clone())
                }),
            );
            self.shared.set_error(Some(
                "la entrada seleccionada desapareció; usando el fallback".into(),
            ));
            if let Err(err) = self.rebuild_audio_path() {
                self.shared
                    .set_error(Some(format!("fallback falló: {err}")));
            }
        }

        self.try_link();

        // Retry capture creation if there is no active path and enough time has passed.
        if self.capture.is_none() && self.last_retry.elapsed() > Duration::from_secs(2) {
            if let Err(err) = self.rebuild_audio_path() {
                debug!("retry capture: {err}");
                self.last_retry = Instant::now();
            }
        }
    }

    pub(crate) fn rebuild_audio_path(&mut self) -> Result<()> {
        self.capture = None;
        self.playback = None;
        self.monitor_playback = None;
        self.filter_producer = None;
        self.speaker = None;
        self.neural_worker = None;
        self.links.clear();
        self.linked_ports.clear();
        self.link_warned = false;
        self.shared.set_running(false);
        self.shared.set_speaker_enabled(false, false);
        self.last_retry = Instant::now();

        let speaker_producer = if let Some(lock) = self.active_preset.speaker_lock() {
            let model = self
                .config
                .dsp
                .speaker_model
                .as_deref()
                .map(std::path::PathBuf::from)
                .unwrap_or_else(mvx_core::speaker_model_path);
            let vad = self
                .config
                .dsp
                .vad_model
                .as_deref()
                .map(std::path::PathBuf::from)
                .unwrap_or_else(mvx_core::vad_model_path);
            self.shared.set_speaker_config(lock.threshold, lock.hold_ms);
            let start = SpeakerWorker::start(
                self.shared.clone(),
                lock.profile,
                model,
                vad,
                self.config.dsp.speaker_analysis_hz,
            );
            self.speaker = start.worker;
            start.producer
        } else {
            self.shared.set_speaker_enabled(false, false);
            self.shared.set_speaker_metrics(0.0, false, false);
            self.shared.set_speaker_status("desactivado");
            None
        };

        let (neural_in, neural_out) = if let Some(vc_cfg) = self.active_preset.neural_voice() {
            tracing::warn!(
                "clonacion de voz neuronal en etapa ALPHA: la calidad y la estabilidad no estan garantizadas"
            );
            if !mvx_core::openvoice_models_ready() {
                tracing::warn!(
                    "modelos OpenVoice V2 ausentes; se usa el DSP clasico (ejecuta `mvx models install`)"
                );
            }
            let models_dir = mvx_core::models_dir();
            let start = crate::neural_vc::NeuralVoiceWorker::start(
                &models_dir,
                vc_cfg.embedding,
                vc_cfg.tau,
            );
            self.neural_worker = start.worker;
            (start.producer, start.consumer)
        } else {
            self.neural_worker = None;
            (None, None)
        };

        let (producer, consumer) = RingBuffer::new(RING_CAPACITY);
        let (mon_producer, mon_consumer) = RingBuffer::new(RING_CAPACITY);
        self.playback = Some(self.create_playback(consumer)?);
        self.monitor_playback = Some(self.create_monitor(mon_consumer)?);
        let (capture, filter_producer) = self.create_capture(
            producer,
            Some(mon_producer),
            speaker_producer,
            neural_in,
            neural_out,
        )?;
        self.capture = Some(capture);
        self.filter_producer = Some(filter_producer);
        Ok(())
    }
}
