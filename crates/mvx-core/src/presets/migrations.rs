use crate::presets::defaults::*;
use crate::presets::filter_config::*;
use crate::presets::store::{PresetStore, PRESETS_VERSION};
use crate::quality::Quality;

pub fn migrate_presets(store: &mut PresetStore, from: u32) {
    if from >= PRESETS_VERSION {
        return;
    }

    if from < 2 {
        for preset in &mut store.presets {
            // The old quality labels used 512/1024/2048-sample windows.
            // The new labels use 1024/2048/4096, so remap existing
            // presets to keep the same effective block size and latency.
            preset.quality = match preset.quality {
                Quality::Balanced => Quality::Ultra,
                Quality::High => Quality::Balanced,
                Quality::Ultra => Quality::Ultra,
            };

            // The first squirrel preset shifted the formants only half as
            // far as the pitch. That sounds like a pitch-shifted voice,
            // not like Alvin. Follow the pitch with the formants.
            if preset.id == PRESET_ARDILLA && (preset.formant_semitones - 3.0).abs() < 0.001 {
                preset.formant_semitones = 6.0;
            }

            // Built-in modulation presets must start from a clean analysis
            // window; the old `ultra` default caused warbling and clicks.
            if preset.builtin && (preset.id == PRESET_ARDILLA || preset.id == PRESET_GRAVE) {
                preset.quality = Quality::Balanced;
            }
        }
    }

    if from < 4 {
        let refreshed = builtin_presets();
        for preset in &mut store.presets {
            if preset.builtin
                && matches!(
                    preset.id.as_str(),
                    PRESET_ARDILLA
                        | PRESET_GRAVE
                        | PRESET_TITAN
                        | PRESET_HELIUM
                        | PRESET_ANONYMOUS
                        | PRESET_ALIEN
                        | PRESET_RADIO_DEMON
                )
            {
                if let Some(updated) = refreshed.iter().find(|p| p.id == preset.id) {
                    *preset = updated.clone();
                }
            }

            if !preset
                .filters
                .iter()
                .any(|f| matches!(f, FilterConfig::NoiseReduction { .. }))
            {
                preset.filters.insert(
                    0,
                    FilterConfig::NoiseReduction {
                        enabled: true,
                        strength: DEFAULT_NOISE_STRENGTH,
                    },
                );
            }
        }
    }

    if from < 9 {
        let refreshed = builtin_presets();
        for preset in &mut store.presets {
            if preset.builtin && preset.id == PRESET_FEMALE {
                if let Some(updated) = refreshed.iter().find(|p| p.id == preset.id) {
                    *preset = updated.clone();
                }
            }
        }
    }
}

