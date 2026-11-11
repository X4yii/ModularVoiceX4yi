//! Shared state, configuration and types used by the MVX daemon, audio engine and clients.

pub mod clone;
pub mod config;
pub mod female_embedding;
pub mod lock;
pub mod math;
pub mod paths;
pub mod presets;
pub mod quality;
pub mod soundboard;
pub mod state;

pub use clone::{CloneStatus, VoiceCloneSession};
pub use config::{
    AudioConfig, Config, ConfigResetTarget, DspConfig, PresetConfig, UiConfig, CONFIG_VERSION,
};
pub use female_embedding::FEMALE_VOICE_EMBEDDING;
pub use lock::{acquire_instance_lock, is_instance_locked, InstanceLock};
pub use math::{db_to_linear, linear_to_db};
pub use paths::{
    backup_unreadable_file, config_dir, config_path, data_dir, ensure_runtime_dir,
    list_voice_profiles, maybe_remove_stale_socket, models_dir, openvoice_dir,
    openvoice_models_ready, presets_path, profile_path, runtime_dir, socket_path,
    sounds_dir, speaker_model_path, vad_model_path, validate_profile_name, voices_dir,
    SOCKET_NAME,
};
pub use presets::{
    builtin_presets, ChorusConfig, CompressorConfig, DistortionConfig, FilterConfig,
    NeuralVoiceConfig, NoiseGateConfig, Preset, PresetStore, ReverbConfig, SpeakerLockConfig,
    PRESETS_VERSION, PRESET_ALIEN, PRESET_ANONYMOUS, PRESET_ARDILLA, PRESET_BROADCAST, PRESET_CAVE,
    PRESET_CYBORG, PRESET_FEMALE, PRESET_GRAVE, PRESET_HELIUM, PRESET_MEGAPHONE, PRESET_NATURAL,
    PRESET_POLICE, PRESET_RADIO_DEMON, PRESET_TELEPHONE, PRESET_TITAN,
};
pub use quality::Quality;
pub use soundboard::{decode_wav, encode_wav_i16, load_all_sounds, LoadedSound};
pub use state::{
    DeviceInfo, SharedState, Snapshot, SoundClipInfo, SpeakerGate, PROTOCOL_VERSION,
    SPECTRUM_BANDS, VERSION,
};
