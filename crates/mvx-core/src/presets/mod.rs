//! Voice presets and their optional filter chain.

pub mod defaults;
pub mod filter_config;
pub mod migrations;
pub mod store;
pub mod types;

pub use defaults::*;
pub use filter_config::*;
pub use store::*;
pub use types::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quality::Quality;

    fn preset(id: &str, builtin: bool, quality: Quality, formant_semitones: f32) -> Preset {
        Preset {
            id: id.into(),
            name: id.into(),
            builtin,
            pitch_semitones: 6.0,
            formant_semitones,
            quality,
            filters: Vec::new(),
        }
    }

    #[test]
    fn builtin_squirrel_tracks_pitch_with_formants() {
        let squirrel = builtin_presets()
            .into_iter()
            .find(|preset| preset.id == PRESET_ARDILLA)
            .unwrap();
        assert_eq!(squirrel.pitch_semitones, 7.5);
        assert_eq!(squirrel.formant_semitones, 3.8);
        assert_eq!(squirrel.quality, Quality::Balanced);
        assert_eq!(squirrel.noise_reduction(), Some(DEFAULT_NOISE_STRENGTH));
        assert!(squirrel.compressor().is_some());
    }

    #[test]
    fn migration_preserves_effective_quality_and_fixes_squirrel() {
        let mut store = PresetStore {
            version: 1,
            presets: vec![
                preset(PRESET_ARDILLA, true, Quality::High, 3.0),
                preset(PRESET_GRAVE, true, Quality::Ultra, -2.0),
                preset("custom_high", false, Quality::High, 0.0),
                preset("custom_balanced", false, Quality::Balanced, 0.0),
            ],
        };
        store.migrate(1);
        let squirrel = store.find(PRESET_ARDILLA).unwrap();
        assert_eq!(squirrel.pitch_semitones, 7.5);
        assert_eq!(squirrel.formant_semitones, 3.8);
        assert_eq!(squirrel.quality, Quality::Balanced);
        assert_eq!(store.find(PRESET_GRAVE).unwrap().quality, Quality::Balanced);
        // Old High meant 2048 samples, which is the new Balanced setting.
        assert_eq!(
            store.find("custom_high").unwrap().quality,
            Quality::Balanced
        );
        // Old Balanced meant 1024 samples, which is the new Ultra setting.
        assert_eq!(
            store.find("custom_balanced").unwrap().quality,
            Quality::Ultra
        );
        // All migrated presets have NoiseReduction enabled by default.
        for p in &store.presets {
            assert_eq!(p.noise_reduction(), Some(DEFAULT_NOISE_STRENGTH));
        }
    }

    #[test]
    fn builtin_presets_count_and_unique_ids() {
        let builtins = builtin_presets();
        assert!(
            builtins.len() >= 15,
            "should have at least 15 studio presets"
        );
        let mut ids = std::collections::HashSet::new();
        for p in &builtins {
            assert!(!p.id.is_empty());
            assert!(!p.name.is_empty());
            assert!(p.builtin);
            assert_eq!(
                p.noise_reduction(),
                Some(DEFAULT_NOISE_STRENGTH),
                "preset {} should have default noise reduction enabled",
                p.id
            );
            assert!(ids.insert(&p.id), "duplicate preset ID found: {}", p.id);
        }

        let female = builtins
            .iter()
            .find(|p| p.id == PRESET_FEMALE)
            .expect("female preset must exist");
        assert_eq!(female.pitch_semitones, 5.2);
        assert_eq!(female.formant_semitones, 2.6);
        let nv = female
            .neural_voice()
            .expect("female preset must have neural_voice enabled");
        assert_eq!(nv.embedding.len(), 256);
    }

    #[test]
    fn all_filter_kinds_supported() {
        let kinds = [
            "noise_reduction",
            "gain",
            "speaker_lock",
            "noise_gate",
            "high_pass",
            "equalizer",
            "compressor",
            "chorus",
            "robotizer",
            "ring_mod",
            "distortion",
            "reverb",
            "humanizer",
        ];
        let mut p = preset("test", false, Quality::Balanced, 0.0);
        for kind in kinds {
            p.add_filter(kind);
            assert!(p.has_filter(kind), "filter {kind} should be added");
        }
        assert_eq!(p.filters.len(), kinds.len());
    }

    #[test]
    fn backup_unreadable_file_creates_backup() {
        let temp_dir = std::env::temp_dir().join(format!("mvx_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);
        let corrupt_file = temp_dir.join("corrupt.toml");
        std::fs::write(&corrupt_file, "this is [not valid toml !!!").unwrap();
        crate::paths::backup_unreadable_file(&corrupt_file);

        let mut found_bak = false;
        if let Ok(entries) = std::fs::read_dir(&temp_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with("corrupt.toml.") && name.ends_with(".bak") {
                    found_bak = true;
                    break;
                }
            }
        }
        let _ = std::fs::remove_dir_all(&temp_dir);
        assert!(found_bak, "corrupted file backup should have been created");
    }
}

