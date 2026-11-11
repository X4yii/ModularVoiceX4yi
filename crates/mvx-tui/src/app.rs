use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::Result;
use mvx_core::{
    clone::{CloneStatus, VoiceCloneSession},
    ConfigResetTarget, FilterConfig, Preset, Snapshot,
};
use mvx_ipc::{Client, Request, Response};
use ratatui::crossterm::event::{
    self, Event, KeyCode, KeyEventKind, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;

use crate::daemon::{connect_or_start, start_tray};
use crate::enable_mouse_capture;
use crate::types::{Action, Drag, Hitbox, Modal, SliderKind, Tab};

pub(crate) struct App {
    pub(crate) client: Option<Client>,
    pub(crate) state: Snapshot,
    pub(crate) selected_preset: String,
    pub(crate) draft: Option<Preset>,
    pub(crate) needs_send: bool,
    pub(crate) last_send: Instant,
    pub(crate) master_edit: f32,
    pub(crate) master_dirty: bool,
    pub(crate) tab: Tab,
    pub(crate) selected_device: usize,
    pub(crate) status: String,
    pub(crate) last_poll: Instant,
    pub(crate) last_start: Instant,
    pub(crate) last_edit: Instant,
    pub(crate) quit: bool,
    pub(crate) tray_checked: bool,
    pub(crate) hitboxes: Vec<Hitbox>,
    pub(crate) drag: Option<Drag>,
    pub(crate) hover: Option<Rect>,
    pub(crate) mouse_active: bool,
    pub(crate) modal: Option<Modal>,
    pub(crate) clone_session: VoiceCloneSession,
}

impl App {
    pub(crate) fn new() -> Self {
        Self {
            client: None,
            state: Snapshot::initial(),
            selected_preset: "natural".into(),
            draft: None,
            needs_send: false,
            last_send: Instant::now() - Duration::from_secs(5),
            master_edit: 0.0,
            master_dirty: false,
            tab: Tab::Perfiles,
            selected_device: 0,
            status: "Conectando al daemon PipeWire...".into(),
            last_poll: Instant::now() - Duration::from_secs(10),
            last_start: Instant::now() - Duration::from_secs(10),
            last_edit: Instant::now() - Duration::from_secs(5),
            quit: false,
            tray_checked: false,
            hitboxes: Vec::new(),
            drag: None,
            hover: None,
            mouse_active: false,
            modal: None,
            clone_session: VoiceCloneSession::default(),
        }
    }

    pub(crate) fn run(&mut self, terminal: &mut ratatui::DefaultTerminal) -> Result<()> {
        self.ensure_client();
        let mut last_mouse_reassert = Instant::now();
        while !self.quit {
            if self.mouse_active && last_mouse_reassert.elapsed() >= Duration::from_secs(5) {
                last_mouse_reassert = Instant::now();
                self.reassert_mouse();
            }
            if self.last_poll.elapsed() > Duration::from_millis(120) {
                self.poll();
                self.last_poll = Instant::now();
            }
            self.flush_edits(false);
            terminal.draw(|frame| self.draw(frame))?;

            if event::poll(Duration::from_millis(30))? {
                match event::read()? {
                    Event::Key(key) if key.kind == KeyEventKind::Press => {
                        self.handle_key(key.code);
                        self.flush_edits(true);
                    }
                    Event::Mouse(mouse) => {
                        self.handle_mouse(mouse);
                        self.flush_edits(false);
                    }
                    Event::FocusGained | Event::Resize(_, _) => {
                        last_mouse_reassert = Instant::now();
                        self.reassert_mouse();
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn reassert_mouse(&mut self) {
        match enable_mouse_capture() {
            Ok(()) => {
                self.mouse_active = true;
            }
            Err(err) => {
                self.mouse_active = false;
                self.status = format!("Raton no disponible ({err}); navegacion por teclado");
            }
        }
    }

    fn ensure_client(&mut self) {
        if self.client.is_some() {
            return;
        }
        if self.last_start.elapsed() < Duration::from_secs(4) {
            return;
        }
        self.last_start = Instant::now();
        match connect_or_start() {
            Ok(mut client) => {
                if let Ok(state) = client.state() {
                    self.selected_preset = state.active_preset.clone();
                    self.selected_device = state
                        .devices
                        .iter()
                        .position(|d| Some(d.name.as_str()) == state.selected_input.as_deref())
                        .unwrap_or(0);
                    self.master_edit = state.gain_db;
                    self.clone_session = state.clone_session.clone();
                    self.state = state;
                }
                self.status = "Conectado a mvxd (PipeWire nativo)".into();
                self.client = Some(client);
                self.ensure_tray();
            }
            Err(err) => {
                self.status = format!("Esperando daemon: {err}");
            }
        }
    }

    fn ensure_tray(&mut self) {
        if self.tray_checked || self.client.is_none() {
            return;
        }
        self.tray_checked = true;
        if let Err(err) = start_tray() {
            self.status = format!("Tray: {err}");
        }
    }

    fn poll(&mut self) {
        if self.client.is_none() {
            self.ensure_client();
            return;
        }
        let Some(client) = self.client.as_mut() else {
            return;
        };
        match client.state() {
            Ok(state) => {
                self.state = state;
                if self.state.error.is_some() {
                    self.status = self.state.error.clone().unwrap_or_default();
                }
                if self.selected_device >= self.state.devices.len() {
                    self.selected_device = self.state.devices.len().saturating_sub(1);
                }
                if !self.master_dirty {
                    self.master_edit = self.state.gain_db;
                }
                if self.draft.is_none()
                    || !self
                        .state
                        .presets
                        .iter()
                        .any(|preset| preset.id == self.selected_preset)
                {
                    self.selected_preset = self.state.active_preset.clone();
                    self.draft = self
                        .state
                        .presets
                        .iter()
                        .find(|preset| preset.id == self.selected_preset)
                        .cloned();
                } else if !self.needs_send && self.last_edit.elapsed() > Duration::from_millis(450)
                {
                    if let Some(current) = self
                        .state
                        .presets
                        .iter()
                        .find(|preset| preset.id == self.selected_preset)
                        .cloned()
                    {
                        self.draft = Some(current);
                    }
                }
            }
            Err(err) => {
                self.client = None;
                self.status = format!("Daemon desconectado: {err}");
            }
        }
    }

    pub(crate) fn selected(&self) -> Option<&Preset> {
        self.draft
            .as_ref()
            .filter(|preset| preset.id == self.selected_preset)
            .or_else(|| {
                self.state
                    .presets
                    .iter()
                    .find(|preset| preset.id == self.selected_preset)
            })
    }

    pub(crate) fn selected_or_active(&self) -> Option<&Preset> {
        self.selected().or_else(|| {
            self.state
                .presets
                .iter()
                .find(|preset| preset.id == self.state.active_preset)
        })
    }

    fn ensure_draft(&mut self) -> Option<&mut Preset> {
        let needs_clone = self
            .draft
            .as_ref()
            .map(|preset| preset.id != self.selected_preset)
            .unwrap_or(true);
        if needs_clone {
            let found = self
                .state
                .presets
                .iter()
                .find(|preset| preset.id == self.selected_preset)
                .cloned();
            self.draft = found;
        }
        self.draft
            .as_mut()
            .filter(|preset| preset.id == self.selected_preset)
    }

    fn edit_selected<F: FnOnce(&mut Preset)>(&mut self, edit: F) {
        if let Some(preset) = self.ensure_draft() {
            edit(preset);
            preset.normalize();
            self.needs_send = true;
            self.last_edit = Instant::now();
        }
    }

    fn flush_edits(&mut self, force: bool) {
        if self.master_dirty {
            self.master_dirty = false;
            self.send(Request::SetGain {
                gain_db: self.master_edit,
            });
        }
        if !self.needs_send {
            return;
        }
        let throttle = if self.drag.is_some() {
            Duration::from_millis(60)
        } else {
            Duration::from_millis(45)
        };
        if !force && self.last_send.elapsed() < throttle {
            return;
        }
        let Some(preset) = self.selected().cloned() else {
            return;
        };
        self.last_send = Instant::now();
        self.needs_send = false;
        self.send(Request::UpsertPreset {
            preset,
            activate: true,
        });
    }

    fn send(&mut self, request: Request) {
        let Some(client) = self.client.as_mut() else {
            self.status = "Sin daemon".into();
            return;
        };
        match client.request(&request) {
            Ok(Response::Error { message }) => self.status = message,
            Ok(_) => {}
            Err(err) => {
                self.client = None;
                self.status = format!("Error IPC: {err}");
            }
        }
    }

    fn handle_key(&mut self, code: KeyCode) {
        if self.modal.is_some() {
            self.handle_modal_key(code);
            return;
        }
        match code {
            KeyCode::Char('q') | KeyCode::Esc => self.quit = true,
            KeyCode::Tab => {
                self.tab = match self.tab {
                    Tab::Perfiles => Tab::Filtros,
                    Tab::Filtros => Tab::Dispositivos,
                    Tab::Dispositivos => Tab::Clonacion,
                    Tab::Clonacion => Tab::Ajustes,
                    Tab::Ajustes => Tab::Perfiles,
                };
            }
            KeyCode::BackTab => {
                self.tab = match self.tab {
                    Tab::Perfiles => Tab::Ajustes,
                    Tab::Filtros => Tab::Perfiles,
                    Tab::Dispositivos => Tab::Filtros,
                    Tab::Clonacion => Tab::Dispositivos,
                    Tab::Ajustes => Tab::Clonacion,
                };
            }
            KeyCode::F(1) | KeyCode::Char('1') => self.tab = Tab::Perfiles,
            KeyCode::F(2) | KeyCode::Char('2') => self.tab = Tab::Filtros,
            KeyCode::F(3) | KeyCode::Char('3') => self.tab = Tab::Dispositivos,
            KeyCode::F(4) | KeyCode::Char('4') => self.tab = Tab::Clonacion,
            KeyCode::F(5) | KeyCode::Char('5') => self.tab = Tab::Ajustes,

            KeyCode::Up | KeyCode::Char('k') => match self.tab {
                Tab::Perfiles | Tab::Filtros => self.move_preset(-1),
                Tab::Dispositivos => {
                    self.selected_device = self.selected_device.saturating_sub(1);
                }
                _ => {}
            },
            KeyCode::Down | KeyCode::Char('j') => match self.tab {
                Tab::Perfiles | Tab::Filtros => self.move_preset(1),
                Tab::Dispositivos if !self.state.devices.is_empty() => {
                    self.selected_device =
                        (self.selected_device + 1).min(self.state.devices.len() - 1);
                }
                _ => {}
            },
            KeyCode::Enter => match self.tab {
                Tab::Perfiles | Tab::Filtros => self.apply_selected(),
                Tab::Dispositivos => self.select_device(self.selected_device),
                _ => {}
            },
            KeyCode::Char('s') => self.toggle_monitor(),
            KeyCode::Char('m') => self.toggle_mute(),
            KeyCode::Char('b') => self.toggle_bypass(),
            KeyCode::Char('l') => self.toggle_loop_test(),
            KeyCode::Char('n') => self.open_new_preset(),
            KeyCode::Char('r') => self.reset_selected(),
            KeyCode::Char('d') => self.delete_selected(),
            KeyCode::Char('e') => self.open_enroll(),
            KeyCode::Char('i') => self.install_models(),
            KeyCode::Char('+') | KeyCode::Char('=') => self.bump_master(1.0),
            KeyCode::Char('-') | KeyCode::Char('_') => self.bump_master(-1.0),
            KeyCode::Char(']') => self.bump_pitch(0.5),
            KeyCode::Char('[') => self.bump_pitch(-0.5),
            _ => {}
        }
    }

    fn handle_modal_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc => self.modal = None,
            KeyCode::Enter => self.submit_modal(),
            KeyCode::Backspace => {
                if let Some(modal) = self.modal.as_mut() {
                    if let Some(val) = modal.value_mut() {
                        val.pop();
                    }
                }
            }
            KeyCode::Char(c) => {
                if let Some(modal) = self.modal.as_mut() {
                    if let Some(val) = modal.value_mut() {
                        if val.len() < 128 {
                            val.push(c);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn submit_modal(&mut self) {
        let Some(modal) = self.modal.take() else {
            return;
        };
        match modal {
            Modal::NewPreset { value } => {
                let val = value.trim();
                if val.is_empty() {
                    self.status = "Nombre vacio".into();
                    return;
                }
                let base = self
                    .selected_or_active()
                    .cloned()
                    .unwrap_or_else(|| self.state.presets[0].clone());
                let id = self.next_custom_id();
                let mut preset = base;
                preset.id = id;
                preset.name = val.to_string();
                preset.builtin = false;
                if !preset
                    .filters
                    .iter()
                    .any(|f| matches!(f, FilterConfig::NoiseReduction { .. }))
                {
                    preset.filters.insert(
                        0,
                        FilterConfig::NoiseReduction {
                            enabled: true,
                            strength: mvx_core::presets::DEFAULT_NOISE_STRENGTH,
                        },
                    );
                }
                self.selected_preset = preset.id.clone();
                self.draft = Some(preset.clone());
                self.needs_send = false;
                self.send(Request::UpsertPreset {
                    preset,
                    activate: true,
                });
                self.status = format!("Perfil creado: {val}");
            }
            Modal::EnrollVoice { value } => {
                let val = value.trim();
                if val.is_empty() {
                    self.status = "Nombre vacio".into();
                    return;
                }
                if let Err(err) = mvx_core::validate_profile_name(val) {
                    self.status = format!("Invalido: {err}");
                    return;
                }
                let Some(mut preset) = self.selected_or_active().cloned() else {
                    return;
                };
                if !preset.has_filter("speaker_lock") {
                    preset.add_filter("speaker_lock");
                }
                preset.filters.iter_mut().for_each(|filter| {
                    if let FilterConfig::SpeakerLock {
                        enabled, profile, ..
                    } = filter
                    {
                        *enabled = true;
                        *profile = val.to_string();
                    }
                });
                self.selected_preset = preset.id.clone();
                self.draft = Some(preset.clone());
                self.needs_send = false;
                self.send(Request::UpsertPreset {
                    preset,
                    activate: true,
                });
                self.send(Request::EnrollVoice {
                    name: val.to_string(),
                    seconds: 10,
                });
                self.status = format!("Enrolando 10s: {val}");
            }
            Modal::ConfirmReset { target } => {
                self.execute_reset(target);
            }
            Modal::CloneFileInput { path } => {
                let p = PathBuf::from(path.trim());
                if let Err(err) = self.clone_session.validate_source(&p) {
                    self.status = format!("Error archivo: {err}");
                } else {
                    self.status = format!("Muestra: {}", p.display());
                    if let Some(client) = self.client.as_mut() {
                        let _ = client.clone_voice_validate(p.to_string_lossy().to_string());
                    }
                }
            }
            Modal::CloneSaveName { name } => {
                let val = name.trim();
                if val.is_empty() {
                    self.status = "Nombre vacio".into();
                    return;
                }
                self.clone_session.name = val.to_string();
                let preset = self.clone_session.to_preset();
                let session = self.clone_session.clone();
                self.selected_preset = preset.id.clone();
                self.draft = Some(preset.clone());
                self.send(Request::UpsertPreset {
                    preset,
                    activate: true,
                });
                if let Some(client) = self.client.as_mut() {
                    let _ = client.clone_voice_save(session);
                }
                self.status = format!("Guardado: {val}");
            }
        }
    }

    fn next_custom_id(&self) -> String {
        let mut n = 1;
        loop {
            let id = format!("custom_{n}");
            if !self.state.presets.iter().any(|preset| preset.id == id) {
                return id;
            }
            n += 1;
        }
    }

    fn handle_mouse(&mut self, mouse: MouseEvent) {
        let point = Rect::new(mouse.column, mouse.row, 1, 1);
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if let Some(hit) = self.hit_at(point) {
                    if self.modal.is_some()
                        && !matches!(hit.action, Action::ModalSubmit | Action::ModalCancel)
                    {
                        return;
                    }
                    if let Action::Slider(kind) = hit.action {
                        self.drag = Some(Drag {
                            kind,
                            rect: hit.rect,
                        });
                        self.apply_slider(kind, hit.rect, mouse.column);
                    } else {
                        self.perform(hit.action);
                    }
                }
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                if let Some(drag) = self.drag.clone() {
                    self.apply_slider(drag.kind, drag.rect, mouse.column);
                }
            }
            MouseEventKind::Up(MouseButton::Left) => {
                self.drag = None;
                self.flush_edits(true);
            }
            MouseEventKind::Moved => {
                self.hover = self.hit_at(point).map(|hit| hit.rect);
            }
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                if let Some(hit) = self.hit_at(point) {
                    if let Action::Slider(kind) = hit.action {
                        let delta = if mouse.kind == MouseEventKind::ScrollUp {
                            1.0
                        } else {
                            -1.0
                        };
                        self.adjust_slider(kind, delta);
                    } else if matches!(self.tab, Tab::Perfiles | Tab::Filtros) {
                        self.move_preset(if mouse.kind == MouseEventKind::ScrollUp {
                            -1
                        } else {
                            1
                        });
                    }
                }
            }
            _ => {}
        }
    }

    fn hit_at(&self, point: Rect) -> Option<Hitbox> {
        self.hitboxes
            .iter()
            .rev()
            .find(|hit| hit.rect.contains(point.into()))
            .cloned()
    }

    pub(crate) fn register(&mut self, rect: Rect, action: Action) {
        self.hitboxes.push(Hitbox { rect, action });
    }

    fn perform(&mut self, action: Action) {
        match action {
            Action::Tab(tab) => self.tab = tab,
            Action::SelectPreset(id) => {
                self.flush_edits(true);
                self.selected_preset = id.clone();
                self.draft = self
                    .state
                    .presets
                    .iter()
                    .find(|preset| preset.id == id)
                    .cloned();
                self.needs_send = false;
                self.send(Request::ApplyPreset { id: id.clone() });
                self.status = format!("Perfil: {id}");
            }
            Action::ApplyPreset => self.apply_selected(),
            Action::NewPreset => {
                self.flush_edits(true);
                self.open_new_preset();
            }
            Action::ResetPreset => {
                self.flush_edits(true);
                self.reset_selected();
            }
            Action::DeletePreset => {
                self.flush_edits(true);
                self.delete_selected();
            }
            Action::ToggleMute => self.toggle_mute(),
            Action::ToggleBypass => self.toggle_bypass(),
            Action::ToggleMonitor => self.toggle_monitor(),
            Action::ToggleLoopRecord => self.toggle_loop_test(),
            Action::Slider(kind) => {
                self.adjust_slider(kind, 0.0);
            }
            Action::Quality(quality) => {
                self.edit_selected(|preset| preset.quality = quality);
                self.status = format!("Calidad DSP: {}", quality.label());
            }
            Action::ToggleFilter(kind) => {
                self.edit_selected(|preset| {
                    let was_present = preset.has_filter(kind);
                    if !was_present {
                        preset.add_filter(kind);
                    } else {
                        preset.filters.iter_mut().for_each(|f| {
                            if f.kind() == kind {
                                f.set_enabled(!f.enabled());
                            }
                        });
                    }
                });
            }
            Action::ToggleNoise => self.toggle_noise(),
            Action::ToggleSpeaker => self.toggle_speaker(),
            Action::CycleProfile => self.cycle_profile(),
            Action::DeleteVoice => self.delete_profile(),
            Action::EnrollVoice => self.open_enroll(),
            Action::InstallModels => self.install_models(),
            Action::Rescan => {
                self.send(Request::GetState);
                self.status = "Dispositivos actualizados".into();
            }
            Action::ReloadAudio => {
                self.send(Request::ReloadAudio);
                self.status = "Ruta de audio recargada".into();
            }
            Action::SelectDevice(index) => self.select_device(index),
            Action::OpenResetConfirm(target) => {
                self.modal = Some(Modal::ConfirmReset { target });
            }
            Action::OpenCloneFileInput => {
                self.modal = Some(Modal::CloneFileInput {
                    path: String::new(),
                });
            }
            Action::StartCloneRecording => {
                self.send(Request::StartLoopRecord);
                self.clone_session.status = CloneStatus::Validating;
                self.clone_session.status_message = "Grabando muestra...".into();
                self.status = "Grabando muestra (8s)...".into();
            }
            Action::TestCloneVoice => {
                let mut temp = self.clone_session.to_preset();
                temp.id = "temp_clone_test".into();
                temp.name = "Test Clonacion".into();
                self.send(Request::UpsertPreset {
                    preset: temp,
                    activate: true,
                });
                self.send(Request::StartLoopRecord);
                self.status = "Reproduciendo muestra clonada".into();
            }
            Action::OpenCloneSaveModal => {
                self.modal = Some(Modal::CloneSaveName {
                    name: self.clone_session.name.clone(),
                });
            }
            Action::DiscardCloneSession => {
                self.clone_session = VoiceCloneSession::default();
                self.status = "Sesion descartada".into();
            }
            Action::ModalSubmit => self.submit_modal(),
            Action::ModalCancel => self.modal = None,
        }
    }

    fn execute_reset(&mut self, target: ConfigResetTarget) {
        if let Some(client) = self.client.as_mut() {
            let _ = client.reset_config(target);
        }
        self.draft = None;
        self.status = match target {
            ConfigResetTarget::All => "Configuracion completa restablecida".into(),
            ConfigResetTarget::Audio => "Audio restablecido".into(),
            ConfigResetTarget::Presets => "Presets restaurados".into(),
            ConfigResetTarget::Dsp => "DSP restablecido".into(),
        };
    }

    fn apply_slider(&mut self, kind: SliderKind, rect: Rect, x: u16) {
        let width = rect.width.saturating_sub(2).max(1);
        let rel = x.saturating_sub(rect.x + 1).min(width) as f32 / width as f32;
        match kind {
            SliderKind::Master => {
                let value = -24.0 + rel * 48.0;
                self.set_master(value.round());
            }
            SliderKind::PresetGain => {
                let value = -24.0 + rel * 48.0;
                self.edit_selected(|preset| {
                    if !preset.has_filter("gain") {
                        preset.add_filter("gain");
                    }
                    preset.filters.iter_mut().for_each(|filter| {
                        if let FilterConfig::Gain { enabled, gain_db } = filter {
                            *enabled = true;
                            *gain_db = value.round();
                        }
                    });
                });
            }
            SliderKind::MonitorGain => {
                let value = -24.0 + rel * 36.0;
                let val = value.round();
                let enabled = self.state.monitor_enabled;
                self.send(Request::SetMonitor {
                    enabled,
                    gain_db: val,
                });
            }
            SliderKind::Noise => {
                let value = rel;
                self.edit_selected(|preset| {
                    if !preset.has_filter("noise_reduction") {
                        preset.add_filter("noise_reduction");
                    }
                    preset.filters.iter_mut().for_each(|filter| {
                        if let FilterConfig::NoiseReduction { enabled, strength } = filter {
                            *enabled = true;
                            *strength = value;
                        }
                    });
                });
            }
            SliderKind::Threshold => {
                let value = 0.50 + rel * 0.45;
                self.edit_selected(|preset| {
                    if !preset.has_filter("speaker_lock") {
                        preset.add_filter("speaker_lock");
                    }
                    preset.filters.iter_mut().for_each(|filter| {
                        if let FilterConfig::SpeakerLock { threshold, .. } = filter {
                            *threshold = value;
                        }
                    });
                });
            }
            SliderKind::Hold => {
                let value = 50.0 + rel * 1_450.0;
                self.edit_selected(|preset| {
                    if !preset.has_filter("speaker_lock") {
                        preset.add_filter("speaker_lock");
                    }
                    preset.filters.iter_mut().for_each(|filter| {
                        if let FilterConfig::SpeakerLock { hold_ms, .. } = filter {
                            *hold_ms = (value / 50.0).round() as u32 * 50;
                        }
                    });
                });
            }
            SliderKind::Lookahead => {
                let value = rel * 300.0;
                self.edit_selected(|preset| {
                    if !preset.has_filter("speaker_lock") {
                        preset.add_filter("speaker_lock");
                    }
                    preset.filters.iter_mut().for_each(|filter| {
                        if let FilterConfig::SpeakerLock { lookahead_ms, .. } = filter {
                            *lookahead_ms = (value / 25.0).round() as u32 * 25;
                        }
                    });
                });
            }
            SliderKind::Pitch => {
                let value = -12.0 + rel * 24.0;
                self.edit_selected(|preset| preset.pitch_semitones = (value * 10.0).round() / 10.0);
            }
            SliderKind::Formant => {
                let value = -12.0 + rel * 24.0;
                self.edit_selected(|preset| {
                    preset.formant_semitones = (value * 10.0).round() / 10.0
                });
            }
            SliderKind::HpfCutoff => {
                let value = 20.0 + rel * 280.0;
                self.edit_selected(|preset| {
                    if !preset.has_filter("high_pass") {
                        preset.add_filter("high_pass");
                    }
                    preset.filters.iter_mut().for_each(|f| {
                        if let FilterConfig::HighPass {
                            cutoff_hz, enabled, ..
                        } = f
                        {
                            *enabled = true;
                            *cutoff_hz = (value / 5.0).round() * 5.0;
                        }
                    });
                });
            }
            SliderKind::GateThreshold => {
                let value = -60.0 + rel * 60.0;
                self.edit_selected(|preset| {
                    if !preset.has_filter("noise_gate") {
                        preset.add_filter("noise_gate");
                    }
                    preset.filters.iter_mut().for_each(|f| {
                        if let FilterConfig::NoiseGate {
                            threshold_db,
                            enabled,
                            ..
                        } = f
                        {
                            *enabled = true;
                            *threshold_db = value.round();
                        }
                    });
                });
            }
            SliderKind::EqLow => {
                let value = -15.0 + rel * 30.0;
                self.edit_selected(|preset| {
                    if !preset.has_filter("equalizer") {
                        preset.add_filter("equalizer");
                    }
                    preset.filters.iter_mut().for_each(|f| {
                        if let FilterConfig::Equalizer {
                            low_db, enabled, ..
                        } = f
                        {
                            *enabled = true;
                            *low_db = value.round();
                        }
                    });
                });
            }
            SliderKind::EqMid => {
                let value = -15.0 + rel * 30.0;
                self.edit_selected(|preset| {
                    if !preset.has_filter("equalizer") {
                        preset.add_filter("equalizer");
                    }
                    preset.filters.iter_mut().for_each(|f| {
                        if let FilterConfig::Equalizer {
                            mid_db, enabled, ..
                        } = f
                        {
                            *enabled = true;
                            *mid_db = value.round();
                        }
                    });
                });
            }
            SliderKind::EqHigh => {
                let value = -15.0 + rel * 30.0;
                self.edit_selected(|preset| {
                    if !preset.has_filter("equalizer") {
                        preset.add_filter("equalizer");
                    }
                    preset.filters.iter_mut().for_each(|f| {
                        if let FilterConfig::Equalizer {
                            high_db, enabled, ..
                        } = f
                        {
                            *enabled = true;
                            *high_db = value.round();
                        }
                    });
                });
            }
            SliderKind::CompThreshold => {
                let value = -40.0 + rel * 40.0;
                self.edit_selected(|preset| {
                    if !preset.has_filter("compressor") {
                        preset.add_filter("compressor");
                    }
                    preset.filters.iter_mut().for_each(|f| {
                        if let FilterConfig::Compressor {
                            threshold_db,
                            enabled,
                            ..
                        } = f
                        {
                            *enabled = true;
                            *threshold_db = value.round();
                        }
                    });
                });
            }
            SliderKind::CompRatio => {
                let value = 1.0 + rel * 9.0;
                self.edit_selected(|preset| {
                    if !preset.has_filter("compressor") {
                        preset.add_filter("compressor");
                    }
                    preset.filters.iter_mut().for_each(|f| {
                        if let FilterConfig::Compressor { ratio, enabled, .. } = f {
                            *enabled = true;
                            *ratio = (value * 10.0).round() / 10.0;
                        }
                    });
                });
            }
            SliderKind::CompMakeup => {
                let value = rel * 24.0;
                self.edit_selected(|preset| {
                    if !preset.has_filter("compressor") {
                        preset.add_filter("compressor");
                    }
                    preset.filters.iter_mut().for_each(|f| {
                        if let FilterConfig::Compressor {
                            makeup_db, enabled, ..
                        } = f
                        {
                            *enabled = true;
                            *makeup_db = value.round();
                        }
                    });
                });
            }
            SliderKind::ChorusMix => {
                let value = rel;
                self.edit_selected(|preset| {
                    if !preset.has_filter("chorus") {
                        preset.add_filter("chorus");
                    }
                    preset.filters.iter_mut().for_each(|f| {
                        if let FilterConfig::Chorus { mix, enabled, .. } = f {
                            *enabled = true;
                            *mix = (value * 100.0).round() / 100.0;
                        }
                    });
                });
            }
            SliderKind::RobotFreq => {
                let value = 20.0 + rel * 480.0;
                self.edit_selected(|preset| {
                    if !preset.has_filter("robotizer") {
                        preset.add_filter("robotizer");
                    }
                    preset.filters.iter_mut().for_each(|f| {
                        if let FilterConfig::Robotizer {
                            frequency_hz,
                            enabled,
                            ..
                        } = f
                        {
                            *enabled = true;
                            *frequency_hz = (value / 5.0).round() * 5.0;
                        }
                    });
                });
            }
            SliderKind::RobotMix => {
                let value = rel;
                self.edit_selected(|preset| {
                    if !preset.has_filter("robotizer") {
                        preset.add_filter("robotizer");
                    }
                    preset.filters.iter_mut().for_each(|f| {
                        if let FilterConfig::Robotizer { mix, enabled, .. } = f {
                            *enabled = true;
                            *mix = (value * 100.0).round() / 100.0;
                        }
                    });
                });
            }
            SliderKind::RingFreq => {
                let value = 50.0 + rel * 1950.0;
                self.edit_selected(|preset| {
                    if !preset.has_filter("ring_mod") {
                        preset.add_filter("ring_mod");
                    }
                    preset.filters.iter_mut().for_each(|f| {
                        if let FilterConfig::RingMod {
                            frequency_hz,
                            enabled,
                            ..
                        } = f
                        {
                            *enabled = true;
                            *frequency_hz = (value / 10.0).round() * 10.0;
                        }
                    });
                });
            }
            SliderKind::RingMix => {
                let value = rel;
                self.edit_selected(|preset| {
                    if !preset.has_filter("ring_mod") {
                        preset.add_filter("ring_mod");
                    }
                    preset.filters.iter_mut().for_each(|f| {
                        if let FilterConfig::RingMod { mix, enabled, .. } = f {
                            *enabled = true;
                            *mix = (value * 100.0).round() / 100.0;
                        }
                    });
                });
            }
            SliderKind::DistDrive => {
                let value = rel * 24.0;
                self.edit_selected(|preset| {
                    if !preset.has_filter("distortion") {
                        preset.add_filter("distortion");
                    }
                    preset.filters.iter_mut().for_each(|f| {
                        if let FilterConfig::Distortion { drive, enabled, .. } = f {
                            *enabled = true;
                            *drive = value.round();
                        }
                    });
                });
            }
            SliderKind::DistMix => {
                let value = rel;
                self.edit_selected(|preset| {
                    if !preset.has_filter("distortion") {
                        preset.add_filter("distortion");
                    }
                    preset.filters.iter_mut().for_each(|f| {
                        if let FilterConfig::Distortion { mix, enabled, .. } = f {
                            *enabled = true;
                            *mix = (value * 100.0).round() / 100.0;
                        }
                    });
                });
            }
            SliderKind::ReverbRoom => {
                let value = rel;
                self.edit_selected(|preset| {
                    if !preset.has_filter("reverb") {
                        preset.add_filter("reverb");
                    }
                    preset.filters.iter_mut().for_each(|f| {
                        if let FilterConfig::Reverb {
                            room_size, enabled, ..
                        } = f
                        {
                            *enabled = true;
                            *room_size = (value * 100.0).round() / 100.0;
                        }
                    });
                });
            }
            SliderKind::ReverbMix => {
                let value = rel;
                self.edit_selected(|preset| {
                    if !preset.has_filter("reverb") {
                        preset.add_filter("reverb");
                    }
                    preset.filters.iter_mut().for_each(|f| {
                        if let FilterConfig::Reverb { mix, enabled, .. } = f {
                            *enabled = true;
                            *mix = (value * 100.0).round() / 100.0;
                        }
                    });
                });
            }
            SliderKind::ClonePitch => {
                self.clone_session.pitch_offset = (-12.0 + rel * 24.0).clamp(-12.0, 12.0);
            }
            SliderKind::CloneFormant => {
                self.clone_session.formant_offset = (-12.0 + rel * 24.0).clamp(-12.0, 12.0);
            }
            SliderKind::CloneBlend => {
                self.clone_session.similarity_blend = rel.clamp(0.0, 1.0);
            }
            SliderKind::CloneDenoise => {
                self.clone_session.denoise_strength = rel.clamp(0.0, 1.0);
            }
        }
    }

    fn adjust_slider(&mut self, kind: SliderKind, delta: f32) {
        match kind {
            SliderKind::Master => self.bump_master(delta),
            SliderKind::PresetGain => self.bump_preset_gain(delta),
            SliderKind::MonitorGain => {
                let cur = self.state.monitor_gain_db;
                let val = (cur + delta).clamp(-24.0, 12.0);
                let enabled = self.state.monitor_enabled;
                self.send(Request::SetMonitor {
                    enabled,
                    gain_db: val,
                });
            }
            SliderKind::Pitch => self.bump_pitch(delta * 0.5),
            SliderKind::Formant => self.bump_formant(delta * 0.5),
            SliderKind::ClonePitch => {
                self.clone_session.pitch_offset =
                    (self.clone_session.pitch_offset + delta * 0.5).clamp(-12.0, 12.0);
            }
            SliderKind::CloneFormant => {
                self.clone_session.formant_offset =
                    (self.clone_session.formant_offset + delta * 0.5).clamp(-12.0, 12.0);
            }
            SliderKind::CloneBlend => {
                self.clone_session.similarity_blend =
                    (self.clone_session.similarity_blend + delta * 0.05).clamp(0.0, 1.0);
            }
            SliderKind::CloneDenoise => {
                self.clone_session.denoise_strength =
                    (self.clone_session.denoise_strength + delta * 0.05).clamp(0.0, 1.0);
            }
            _ => {}
        }
    }

    fn set_master(&mut self, value: f32) {
        self.master_edit = value.clamp(-24.0, 24.0);
        self.master_dirty = true;
    }

    fn bump_master(&mut self, delta: f32) {
        self.set_master(self.master_edit + delta);
    }

    fn bump_preset_gain(&mut self, delta: f32) {
        self.edit_selected(|preset| {
            if !preset.has_filter("gain") {
                preset.add_filter("gain");
            }
            preset.filters.iter_mut().for_each(|filter| {
                if let FilterConfig::Gain {
                    ref mut enabled,
                    ref mut gain_db,
                } = filter
                {
                    *enabled = true;
                    *gain_db = (*gain_db + delta).clamp(-24.0, 24.0);
                }
            });
        });
    }

    fn bump_pitch(&mut self, delta: f32) {
        self.edit_selected(|preset| {
            preset.pitch_semitones = (preset.pitch_semitones + delta).clamp(-12.0, 12.0);
        });
    }

    fn bump_formant(&mut self, delta: f32) {
        self.edit_selected(|preset| {
            preset.formant_semitones = (preset.formant_semitones + delta).clamp(-12.0, 12.0);
        });
    }

    fn move_preset(&mut self, delta: i32) {
        self.flush_edits(true);
        if self.state.presets.is_empty() {
            return;
        }
        let index = self
            .state
            .presets
            .iter()
            .position(|preset| preset.id == self.selected_preset)
            .unwrap_or(0) as i32;
        let next = (index + delta).clamp(0, self.state.presets.len() as i32 - 1) as usize;
        let id = self.state.presets[next].id.clone();
        self.selected_preset = id;
        self.draft = Some(self.state.presets[next].clone());
        self.needs_send = false;
    }

    fn apply_selected(&mut self) {
        let id = self.selected_preset.clone();
        self.send(Request::ApplyPreset { id });
        self.status = "Perfil aplicado a PipeWire".into();
    }

    fn open_new_preset(&mut self) {
        self.flush_edits(true);
        self.modal = Some(Modal::NewPreset {
            value: String::new(),
        });
    }

    fn open_enroll(&mut self) {
        self.flush_edits(true);
        if !self.state.models_installed {
            self.status = "Instala primero los modelos con 'i'".into();
            return;
        }
        self.modal = Some(Modal::EnrollVoice {
            value: "mi_voz".into(),
        });
    }

    fn reset_selected(&mut self) {
        let Some(preset) = self.selected() else {
            return;
        };
        if !preset.builtin {
            self.status = "Solo los perfiles del sistema [SYS] se restauran".into();
            return;
        }
        let id = preset.id.clone();
        self.send(Request::ResetPreset { id });
        self.draft = None;
        self.status = "Perfil restaurado".into();
    }

    fn delete_selected(&mut self) {
        let Some(preset) = self.selected() else {
            return;
        };
        if preset.builtin {
            self.status = "Un perfil [SYS] no se puede borrar".into();
            return;
        }
        let id = preset.id.clone();
        self.send(Request::DeletePreset { id });
        self.selected_preset = self.state.active_preset.clone();
        self.draft = None;
        self.status = "Perfil eliminado".into();
    }

    fn toggle_mute(&mut self) {
        let mute = !self.state.muted;
        self.send(Request::SetMute { mute });
        self.status = if mute { "MUTE: ON" } else { "MUTE: OFF" }.into();
    }

    fn toggle_bypass(&mut self) {
        let bypass = !self.state.bypass;
        self.send(Request::SetBypass { bypass });
        self.status = if bypass { "BYPASS: ON" } else { "BYPASS: OFF" }.into();
    }

    fn toggle_monitor(&mut self) {
        let enabled = !self.state.monitor_enabled;
        self.send(Request::SetMonitor {
            enabled,
            gain_db: self.state.monitor_gain_db,
        });
        self.status = if enabled {
            "MONITOR: ON"
        } else {
            "MONITOR: OFF"
        }
        .into();
    }

    fn toggle_loop_test(&mut self) {
        if self.state.loop_test_state == "idle" {
            self.send(Request::StartLoopRecord);
            self.status = "Grabando bucle 8s...".into();
        } else {
            self.send(Request::StopLoopTest);
            self.status = "Bucle detenido".into();
        }
    }

    fn toggle_noise(&mut self) {
        self.edit_selected(|preset| {
            let was_present = preset.has_filter("noise_reduction");
            if !was_present {
                preset.add_filter("noise_reduction");
            } else {
                preset.filters.iter_mut().for_each(|filter| {
                    if let FilterConfig::NoiseReduction { enabled, .. } = filter {
                        *enabled = !*enabled;
                    }
                });
            }
        });
    }

    fn toggle_speaker(&mut self) {
        if !self.state.models_installed {
            self.status = "Faltan modelos. Presiona 'i' para descargar".into();
            return;
        }
        self.edit_selected(|preset| {
            let was_present = preset.has_filter("speaker_lock");
            if !was_present {
                preset.add_filter("speaker_lock");
            } else {
                preset.filters.iter_mut().for_each(|filter| {
                    if let FilterConfig::SpeakerLock { enabled, .. } = filter {
                        *enabled = !*enabled;
                    }
                });
            }
        });
    }

    fn cycle_profile(&mut self) {
        if self.state.voice_profiles.is_empty() {
            self.status = "Sin perfiles de voz. Usa Enrolar".into();
            return;
        }
        let current = self
            .selected()
            .and_then(|p| p.speaker_lock())
            .map(|l| l.profile)
            .unwrap_or_default();
        let idx = self
            .state
            .voice_profiles
            .iter()
            .position(|p| p == &current)
            .map(|i| (i + 1) % self.state.voice_profiles.len())
            .unwrap_or(0);
        let next_profile = self.state.voice_profiles[idx].clone();
        self.edit_selected(|preset| {
            if !preset.has_filter("speaker_lock") {
                preset.add_filter("speaker_lock");
            }
            preset.filters.iter_mut().for_each(|f| {
                if let FilterConfig::SpeakerLock {
                    profile, enabled, ..
                } = f
                {
                    *enabled = true;
                    *profile = next_profile.clone();
                }
            });
        });
        self.status = format!("Perfil de voz: {next_profile}");
    }

    fn delete_profile(&mut self) {
        let current = self
            .selected()
            .and_then(|p| p.speaker_lock())
            .map(|l| l.profile)
            .unwrap_or_default();
        if current.is_empty() {
            return;
        }
        self.send(Request::DeleteVoice {
            name: current.clone(),
        });
        self.edit_selected(|preset| {
            preset.filters.iter_mut().for_each(|f| {
                if let FilterConfig::SpeakerLock { profile, .. } = f {
                    profile.clear();
                }
            });
        });
        self.status = format!("Voz eliminada: {current}");
    }

    fn install_models(&mut self) {
        self.send(Request::InstallModels);
        self.status = "Descargando modelos neuronales CAM++...".into();
    }

    fn select_device(&mut self, index: usize) {
        if let Some(device) = self.state.devices.get(index) {
            let name = device.name.clone();
            let desc = device.description.clone();
            self.send(Request::SetInput { name });
            self.status = format!("Entrada: {desc}");
        }
    }


}
