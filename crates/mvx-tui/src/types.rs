use ratatui::layout::Rect;

use mvx_core::{ConfigResetTarget, Quality};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Perfiles,
    Filtros,
    Dispositivos,
    Clonacion,
    Ajustes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SliderKind {
    Master,
    PresetGain,
    MonitorGain,
    Noise,
    Threshold,
    #[allow(dead_code)]
    Hold,
    #[allow(dead_code)]
    Lookahead,
    Pitch,
    Formant,
    HpfCutoff,
    GateThreshold,
    EqLow,
    EqMid,
    EqHigh,
    CompThreshold,
    CompRatio,
    CompMakeup,
    ChorusMix,
    RobotFreq,
    RobotMix,
    RingFreq,
    RingMix,
    DistDrive,
    DistMix,
    ReverbRoom,
    ReverbMix,
    ClonePitch,
    CloneFormant,
    CloneBlend,
    CloneDenoise,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Tab(Tab),
    SelectPreset(String),
    ApplyPreset,
    NewPreset,
    ResetPreset,
    DeletePreset,
    ToggleMute,
    ToggleBypass,
    ToggleMonitor,
    ToggleLoopRecord,
    Slider(SliderKind),
    Quality(Quality),
    ToggleFilter(&'static str),
    ToggleNoise,
    ToggleSpeaker,
    CycleProfile,
    DeleteVoice,
    EnrollVoice,
    InstallModels,
    Rescan,
    ReloadAudio,
    SelectDevice(usize),
    OpenResetConfirm(ConfigResetTarget),
    OpenCloneFileInput,
    StartCloneRecording,
    TestCloneVoice,
    OpenCloneSaveModal,
    DiscardCloneSession,
    ModalSubmit,
    ModalCancel,
}

#[derive(Clone, Debug)]
pub struct Hitbox {
    pub rect: Rect,
    pub action: Action,
}

#[derive(Clone, Debug)]
pub struct Drag {
    pub kind: SliderKind,
    pub rect: Rect,
}

#[derive(Clone, Debug)]
pub enum Modal {
    NewPreset { value: String },
    EnrollVoice { value: String },
    ConfirmReset { target: ConfigResetTarget },
    CloneFileInput { path: String },
    CloneSaveName { name: String },
}

impl Modal {
    pub fn value(&self) -> &str {
        match self {
            Self::NewPreset { value } | Self::EnrollVoice { value } => value,
            Self::CloneFileInput { path } => path,
            Self::CloneSaveName { name } => name,
            Self::ConfirmReset { .. } => "",
        }
    }

    pub fn value_mut(&mut self) -> Option<&mut String> {
        match self {
            Self::NewPreset { value } | Self::EnrollVoice { value } => Some(value),
            Self::CloneFileInput { path } => Some(path),
            Self::CloneSaveName { name } => Some(name),
            Self::ConfirmReset { .. } => None,
        }
    }

    pub fn title(&self) -> &'static str {
        match self {
            Self::NewPreset { .. } => "NUEVO PERFIL",
            Self::EnrollVoice { .. } => "ENROLAR VOZ (CAM++)",
            Self::ConfirmReset { .. } => "CONFIRMAR RESTABLECIMIENTO",
            Self::CloneFileInput { .. } => "CARGAR ARCHIVO DE AUDIO",
            Self::CloneSaveName { .. } => "GUARDAR PERFIL CLONADO",
        }
    }

    pub fn hint(&self) -> &'static str {
        match self {
            Self::NewPreset { .. } => "Nombre del nuevo perfil:",
            Self::EnrollVoice { .. } => "Nombre del perfil (habla 10s al confirmar):",
            Self::ConfirmReset { target } => match target {
                ConfigResetTarget::All => {
                    "Restablecer configuracion completa a valores de fabrica?"
                }
                ConfigResetTarget::Audio => "Restablecer audio y PipeWire a valores por defecto?",
                ConfigResetTarget::Presets => "Restablecer todos los presets a valores de fabrica?",
                ConfigResetTarget::Dsp => "Restablecer cadena DSP y filtros por defecto?",
            },
            Self::CloneFileInput { .. } => "Ruta del archivo (WAV, MP3, OGG, FLAC):",
            Self::CloneSaveName { .. } => "Nombre para guardar el preset clonado:",
        }
    }
}

