use crate::dsp::biquad::Biquad;
use crate::dsp::utils::SAMPLE_RATE;

/// Non-linear formant and female vocal tract shaper (~25-year-old soft timbre).
/// Models the spectral tilt and anatomical resonances of a shorter female vocal
/// tract (~14.3 cm) with gentle glottal closure (H1 warmth > H2 chest buzz),
/// removing residual male pharyngeal boxiness and STFT phase-vocoder harshness
/// without introducing synthetic oscillators or latency.
pub struct FeminineTractShaper {
    sub_cut: Biquad,     // Attenuates residual male chest fundamentals (< 135 Hz)
    h1_warmth: Biquad,   // Enhances soft female H1 fundamental warmth (225 Hz)
    pharynx_cut: Biquad, // Cuts shifted male pharyngeal boxiness (490 Hz)
    nasal_cut: Biquad,   // Reduces phase-vocoder modulator honk (1150 Hz)
    f2_boost: Biquad,    // Boosts female F2 lingual articulation (2050 Hz)
    f3_clarity: Biquad,  // Enhances female F3 tract brightness (3300 Hz)
    fft_deharsh: Biquad, // Softens metallic STFT upper-mid harshness (6200 Hz)
    air_sheen: Biquad,   // Gentle high-frequency breath air (9500 Hz)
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
            sub_cut: Biquad::high_pass(135.0, SAMPLE_RATE, 0.707),
            h1_warmth: Biquad::peaking_eq(225.0, SAMPLE_RATE, 2.0, 1.1),
            pharynx_cut: Biquad::peaking_eq(490.0, SAMPLE_RATE, -3.5, 1.1),
            nasal_cut: Biquad::peaking_eq(1150.0, SAMPLE_RATE, -1.8, 1.3),
            f2_boost: Biquad::peaking_eq(2050.0, SAMPLE_RATE, 2.0, 1.1),
            f3_clarity: Biquad::peaking_eq(3300.0, SAMPLE_RATE, 2.2, 1.1),
            fft_deharsh: Biquad::peaking_eq(6200.0, SAMPLE_RATE, -2.0, 1.0),
            air_sheen: Biquad::high_shelf(9500.0, SAMPLE_RATE, 1.2),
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
        let s = self.sub_cut.process(sample);
        let s = self.h1_warmth.process(s);
        let s = self.pharynx_cut.process(s);
        let s = self.nasal_cut.process(s);
        let s = self.f2_boost.process(s);
        let s = self.f3_clarity.process(s);
        let s = self.fft_deharsh.process(s);
        self.air_sheen.process(s)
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
