use crate::dsp::biquad::Biquad;

pub struct SpectrumAnalyzer {
    filters: [Biquad; 8],
    envelopes: [f32; 8],
}

impl SpectrumAnalyzer {
    pub fn new(sample_rate: f32) -> Self {
        let freqs = [60.0, 150.0, 400.0, 1000.0, 2400.0, 5000.0, 9000.0, 15000.0];
        let filters = std::array::from_fn(|i| Biquad::band_pass(freqs[i], sample_rate, 1.4));
        Self {
            filters,
            envelopes: [-60.0; 8],
        }
    }

    pub fn process_block(&mut self, samples: &[f32]) -> [f32; 8] {
        if samples.is_empty() {
            return self.envelopes;
        }
        let mut powers = [0.0f32; 8];
        for &s in samples {
            for i in 0..8 {
                let bp = self.filters[i].process(s);
                powers[i] += bp * bp;
            }
        }
        let inv_len = 1.0 / samples.len() as f32;
        let smooth = 0.35f32;
        for i in 0..8 {
            let rms = (powers[i] * inv_len).sqrt();
            let db = if rms > 1e-4 {
                (20.0 * rms.log10()).clamp(-60.0, 0.0)
            } else {
                -60.0
            };
            self.envelopes[i] = self.envelopes[i] * (1.0 - smooth) + db * smooth;
        }
        self.envelopes
    }
}

