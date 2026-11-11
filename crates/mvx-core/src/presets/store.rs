use serde::{Deserialize, Serialize};

use crate::paths::{backup_unreadable_file, presets_path};
use crate::presets::defaults::{builtin_presets, PRESET_NATURAL};
use crate::presets::migrations::migrate_presets;
use crate::presets::types::Preset;

pub const PRESETS_VERSION: u32 = 6;

pub(crate) fn default_presets_version() -> u32 {
    PRESETS_VERSION
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PresetStore {
    #[serde(default = "default_presets_version")]
    pub version: u32,
    #[serde(default)]
    pub presets: Vec<Preset>,
}

impl Default for PresetStore {
    fn default() -> Self {
        Self {
            version: PRESETS_VERSION,
            presets: builtin_presets(),
        }
    }
}

impl PresetStore {
    pub fn load() -> Self {
        Self::load_with_status().0
    }

    pub fn load_with_status() -> (Self, bool) {
        let path = presets_path();
        match std::fs::read_to_string(&path) {
            Ok(text) => match toml::from_str::<Self>(&text) {
                Ok(mut store) => {
                    if store.version < PRESETS_VERSION {
                        store.migrate(store.version);
                    }
                    store.version = PRESETS_VERSION;
                    store.ensure_builtins();
                    (store, false)
                }
                Err(err) => {
                    backup_unreadable_file(&path);
                    eprintln!("mvx: no se pudo parsear {}: {err}", path.display());
                    (Self::default(), true)
                }
            },
            Err(_) => (Self::default(), false),
        }
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let path = presets_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = toml::to_string_pretty(self)?;
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }

    pub fn find(&self, id: &str) -> Option<&Preset> {
        self.presets.iter().find(|preset| preset.id == id)
    }

    pub fn find_mut(&mut self, id: &str) -> Option<&mut Preset> {
        self.presets.iter_mut().find(|preset| preset.id == id)
    }

    pub fn active(&self, id: &str) -> Option<&Preset> {
        self.find(id).or_else(|| self.find(PRESET_NATURAL))
    }

    pub fn upsert(&mut self, mut preset: Preset) -> anyhow::Result<()> {
        preset.normalize();
        if preset.id.trim().is_empty() {
            anyhow::bail!("el preset necesita un id");
        }
        if preset.name.trim().is_empty() {
            anyhow::bail!("el preset necesita un nombre");
        }
        if let Some(existing) = self.find_mut(&preset.id) {
            preset.builtin = existing.builtin;
            *existing = preset;
        } else {
            preset.builtin = false;
            self.presets.push(preset);
        }
        Ok(())
    }

    pub fn remove(&mut self, id: &str) -> anyhow::Result<bool> {
        let Some(preset) = self.find(id) else {
            return Ok(false);
        };
        if preset.builtin {
            anyhow::bail!("los presets built-in no se pueden borrar; usá Restaurar");
        }
        self.presets.retain(|preset| preset.id != id);
        Ok(true)
    }

    pub fn reset_builtin(&mut self, id: &str) -> anyhow::Result<bool> {
        let Some(default) = builtin_presets().into_iter().find(|preset| preset.id == id) else {
            return Ok(false);
        };
        match self.find_mut(id) {
            Some(existing) if existing.builtin => {
                *existing = default;
            }
            _ => {
                self.presets.push(default);
            }
        }
        Ok(true)
    }

    pub fn migrate(&mut self, from: u32) {
        migrate_presets(self, from);
    }

    pub fn ensure_builtins(&mut self) {
        for default in builtin_presets() {
            if !self.presets.iter().any(|preset| preset.id == default.id) {
                self.presets.push(default);
            }
        }
        // A malformed custom entry should not take down the daemon.
        let count = self.presets.len();
        for (index, preset) in self.presets.iter_mut().enumerate() {
            preset.normalize();
            if preset.id.trim().is_empty() {
                preset.id = format!("custom_{}", count + index);
            }
            if preset.name.trim().is_empty() {
                preset.name = preset.id.clone();
            }
        }
    }

    pub fn next_custom_id(&self) -> String {
        let mut n = 1;
        loop {
            let id = format!("custom_{n}");
            if self.find(&id).is_none() {
                return id;
            }
            n += 1;
        }
    }
}

