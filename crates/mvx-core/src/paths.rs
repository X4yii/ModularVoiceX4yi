use std::fs;
use std::path::{Path, PathBuf};

pub const SOCKET_NAME: &str = "mvxd.sock";

pub fn backup_unreadable_file(path: &Path) {
    let bak = path.with_extension("toml.bak");
    if let Err(err) = fs::copy(path, &bak) {
        eprintln!(
            "mvx: no se pudo respaldar {} en {}: {err}",
            path.display(),
            bak.display()
        );
    } else {
        eprintln!(
            "mvx: respaldo guardado en {} antes de usar valores por defecto",
            bak.display()
        );
    }
}

pub fn config_dir() -> PathBuf {
    directories::ProjectDirs::from("", "", "mvx")
        .map(|d| d.config_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from(".").join(".config/mvx"))
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.toml")
}

pub fn presets_path() -> PathBuf {
    config_dir().join("presets.toml")
}

pub fn runtime_dir() -> PathBuf {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    base.join("mvx")
}

pub fn socket_path() -> PathBuf {
    runtime_dir().join(SOCKET_NAME)
}

pub fn ensure_runtime_dir() -> std::io::Result<PathBuf> {
    let dir = runtime_dir();
    fs::create_dir_all(&dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
    }
    Ok(dir)
}

pub fn data_dir() -> PathBuf {
    directories::ProjectDirs::from("", "", "mvx")
        .map(|d| d.data_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from(".").join(".local/share/mvx"))
}

pub fn state_dir() -> PathBuf {
    directories::ProjectDirs::from("", "", "mvx")
        .and_then(|d| d.state_dir().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from(".").join(".local/state/mvx"))
}

/// Directorio de modelos. Se puede sobrescribir con `MVX_MODELS_DIR`.
pub fn models_dir() -> PathBuf {
    match std::env::var_os("MVX_MODELS_DIR") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => data_dir().join("models"),
    }
}

/// Directorio de los modelos OpenVoice V2 (clonacion de voz, ALPHA).
pub fn openvoice_dir() -> PathBuf {
    models_dir().join("openvoice")
}

/// Verdadero si los modelos ONNX de OpenVoice V2 estan instalados.
pub fn openvoice_models_ready() -> bool {
    let dir = openvoice_dir();
    dir.join("tone_extract.onnx").is_file() && dir.join("tone_color.onnx").is_file()
}

pub fn speaker_model_path() -> PathBuf {
    models_dir().join("3dspeaker_campplus_zh_en.onnx")
}

pub fn vad_model_path() -> PathBuf {
    models_dir().join("silero_vad.onnx")
}

pub fn voices_dir() -> PathBuf {
    data_dir().join("voices")
}

pub fn sounds_dir() -> PathBuf {
    data_dir().join("sounds")
}

pub fn profile_path(name: &str) -> PathBuf {
    voices_dir().join(format!("{name}.json"))
}

pub fn list_voice_profiles() -> Vec<String> {
    let mut profiles = Vec::new();
    if let Ok(entries) = fs::read_dir(voices_dir()) {
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str() {
                if let Some(name) = name.strip_suffix(".json") {
                    profiles.push(name.to_string());
                }
            }
        }
    }
    profiles.sort();
    profiles
}

/// Valida un nombre de perfil de voz permitiendo letras UTF-8 (incluyendo
/// tildes y `ñ`), dígitos, `_` y `-`, e impidiendo `path traversal` al
/// construir rutas bajo `voices_dir()`.
pub fn validate_profile_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("el nombre del perfil no puede estar vacío".to_string());
    }
    if name.starts_with('.') || name.contains("..") {
        return Err("el nombre del perfil no puede contener '.'".to_string());
    }
    if !name
        .chars()
        .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
    {
        return Err(
            "el nombre del perfil solo puede contener letras, dígitos, '_' y '-'"
                .to_string(),
        );
    }
    if name.chars().count() > 64 {
        return Err("el nombre del perfil es demasiado largo (máximo 64 caracteres)".to_string());
    }
    Ok(())
}

pub fn maybe_remove_stale_socket(path: &Path) {
    if path.exists() {
        let _ = fs::remove_file(path);
    }
}

