use crate::dsp::biquad::Biquad;
use crate::dsp::utils::SAMPLE_RATE;

/// Non-linear formant and female vocal tract shaper.
/// Unlike uniform pitch-shifters, the human vocal tract has different area ratios
/// across the pharynx, oral cavity and lips:
/// - F1 (vowel height, 300-800 Hz) shifts ~12%
/// - F2 (tongue position, 800-2200 Hz) shifts ~20%
/// - F3 & F4 (identity & female brightness, 2500-5000 Hz) shift ~30%
pub struct FeminineTractShaper {
    pharynx_cut: Biquad,   // Attenuates male deep pharyngeal resonance (450-650 Hz)
    f2_boost: Biquad,      // Boosts female F2 presence (1600-2000 Hz)
    f3_f4_clarity: Biquad, // Female vocal tract brightness (3200 Hz, Q=1.2)
    air_sheen: Biquad,     // Soft feminine breath air (8500 Hz high shelf)
    enabled: bool,
}

impl Default for FeminineTractShaper {
    fn default() -> Self {
        Self::new()
    }
}

impl FeminineTractShaper {
    pub fn new() -> Self {
        Self {
            // Cut 550 Hz male hollow boxiness by 2.5 dB
            pharynx_cut: Biquad::peaking_eq(550.0, SAMPLE_RATE, -2.5, 1.4),
            // Boost female F2 resonance (1800 Hz) by 1.8 dB
            f2_boost: Biquad::peaking_eq(1800.0, SAMPLE_RATE, 1.8, 1.2),
            // Enhance female vocal tract F3/F4 articulation (3400 Hz) by 2.2 dB
            f3_f4_clarity: Biquad::peaking_eq(3400.0, SAMPLE_RATE, 2.2, 1.1),
            // Soft high-frequency air sheen at 9 kHz (+1.5 dB)
            air_sheen: Biquad::high_shelf(9000.0, SAMPLE_RATE, 1.5),
            enabled: true,
        }
    }

    #[allow(dead_code)]
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    #[inline(always)]
    pub fn process_sample(&mut self, sample: f32) -> f32 {
        if !self.enabled {
            return sample;
        }
        let s1 = self.pharynx_cut.process(sample);
        let s2 = self.f2_boost.process(s1);
        let s3 = self.f3_f4_clarity.process(s2);
        self.air_sheen.process(s3)
    }

    pub fn process_buffer(&mut self, samples: &mut [f32]) {
        if !self.enabled {
            return;
        }
        for s in samples.iter_mut() {
            *s = self.process_sample(*s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_feminine_tract_shaper_stability() {
        let mut shaper = FeminineTractShaper::new();
        let mut buffer = vec![0.5f32; 256];
        shaper.process_buffer(&mut buffer);
        for &s in &buffer {
            assert!(s.is_finite());
        }
    }
}

