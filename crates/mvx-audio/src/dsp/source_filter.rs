use crate::dsp::utils::SAMPLE_RATE;

const LPC_ORDER: usize = 16;
const WINDOW_SIZE: usize = 512;
const HOP_SIZE: usize = 128;

/// Source-Filter speech vocoder using Linear Predictive Coding (LPC)
/// and Liljencrants-Fant feminine glottal pulse replacement.
pub struct SourceFilterVocoder {
    lpc_coeffs: [f32; LPC_ORDER + 1],
    target_lpc_coeffs: [f32; LPC_ORDER + 1],
    history: [f32; LPC_ORDER],
    synth_history: [f32; LPC_ORDER],
    analysis_buf: Vec<f32>,
    hop_counter: usize,
    glottal_phase: f32,
    glottal_freq: f32,
    noise_seed: u32,
    aspiration_level: f32,
    glottal_blend: f32,
}

impl Default for SourceFilterVocoder {
    fn default() -> Self {
        Self::new()
    }
}

impl SourceFilterVocoder {
    pub fn new() -> Self {
        let mut lpc = [0.0f32; LPC_ORDER + 1];
        lpc[0] = 1.0;
        Self {
            lpc_coeffs: lpc,
            target_lpc_coeffs: lpc,
            history: [0.0; LPC_ORDER],
            synth_history: [0.0; LPC_ORDER],
            analysis_buf: Vec::with_capacity(WINDOW_SIZE * 2),
            hop_counter: 0,
            glottal_phase: 0.0,
            glottal_freq: 215.0, // target female F0 (A3)
            noise_seed: 1234567,
            aspiration_level: 0.045, // feminine soft breathiness
            glottal_blend: 0.70,     // 70% soft feminine pulse, 30% original dynamics
        }
    }

    pub fn set_target_pitch(&mut self, pitch_hz: f32) {
        self.glottal_freq = pitch_hz.clamp(140.0, 380.0);
    }

    #[allow(dead_code)]
    pub fn set_aspiration(&mut self, level: f32) {
        self.aspiration_level = level.clamp(0.0, 0.20);
    }

    #[allow(dead_code)]
    pub fn set_glottal_blend(&mut self, blend: f32) {
        self.glottal_blend = blend.clamp(0.0, 1.0);
    }

    /// Linear congruential PRNG for fast, deterministic aspiration noise.
    #[inline(always)]
    fn next_noise(&mut self) -> f32 {
        self.noise_seed = self.noise_seed.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.noise_seed >> 9) as f32 / 8388608.0) - 1.0
    }

    /// Liljencrants-Fant (LF) inspired smooth feminine glottal flow model.
    /// Female vocal folds have higher open quotient (Oq ~ 0.65) and soft return phase,
    /// creating a steeper high-frequency rolloff (-12 dB/oct) and gentle closure.
    #[inline(always)]
    fn feminine_glottal_pulse(phase: f32) -> f32 {
        let oq = 0.65; // Open quotient
        if phase < oq {
            let p = phase / oq;
            (p * std::f32::consts::PI).sin()
        } else {
            let p = (phase - oq) / (1.0 - oq);
            // Gentle exponential return phase without hard male closure spike
            (-p * 3.5).exp() - (-3.5f32).exp()
        }
    }

    /// Levinson-Durbin recursion for order-16 LPC.
    fn levinson_durbin(autocorr: &[f32; LPC_ORDER + 1], a: &mut [f32; LPC_ORDER + 1]) {
        a[0] = 1.0;
        if autocorr[0] <= 1e-9 {
            for x in a.iter_mut().skip(1) {
                *x = 0.0;
            }
            return;
        }

        let mut error = autocorr[0];
        let mut k_coeffs = [0.0f32; LPC_ORDER];

        for i in 1..=LPC_ORDER {
            let mut lambda = autocorr[i];
            for j in 1..i {
                lambda += a[j] * autocorr[i - j];
            }

            let k = -lambda / (error + 1e-12);
            k_coeffs[i - 1] = k;

            a[i] = k;
            let half = i / 2;
            for j in 1..=half {
                let aj = a[j];
                let a_opp = a[i - j];
                a[j] = aj + k * a_opp;
                if j != i - j {
                    a[i - j] = a_opp + k * aj;
                }
            }

            error *= 1.0 - k * k;
            if error <= 1e-9 {
                break;
            }
        }

        // Apply bandwidth expansion (spectral smoothing) for stable synthesis
        let gamma = 0.96f32;
        let mut g = gamma;
        for coeff in a.iter_mut().skip(1) {
            *coeff *= g;
            g *= gamma;
        }
    }

    /// Computes autocorrelation and updates LPC vocal tract filters.
    fn analyze(&mut self) {
        if self.analysis_buf.len() < WINDOW_SIZE {
            return;
        }
        let start = self.analysis_buf.len() - WINDOW_SIZE;
        let window = &self.analysis_buf[start..];

        let mut r = [0.0f32; LPC_ORDER + 1];
        for k in 0..=LPC_ORDER {
            let mut sum = 0.0f32;
            for i in 0..WINDOW_SIZE - k {
                // Hann windowed autocorrelation
                let w1 = 0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / WINDOW_SIZE as f32).cos());
                let w2 = 0.5 * (1.0 - (2.0 * std::f32::consts::PI * (i + k) as f32 / WINDOW_SIZE as f32).cos());
                sum += (window[i] * w1) * (window[i + k] * w2);
            }
            r[k] = sum;
        }

        Self::levinson_durbin(&r, &mut self.target_lpc_coeffs);
    }

    /// Processes an in-place buffer of speech samples:
    /// 1. Extracts LPC vocal tract coefficients
    /// 2. Deconvolves into excitation residual
    /// 3. Replaces male excitation pulse with soft feminine glottal pulse + breath
    /// 4. Re-synthesizes through the vocal tract filter
    pub fn process(&mut self, samples: &mut [f32]) {
        let phase_inc = self.glottal_freq / SAMPLE_RATE;

        for s in samples.iter_mut() {
            self.analysis_buf.push(*s);
            if self.analysis_buf.len() > WINDOW_SIZE * 2 {
                self.analysis_buf.drain(..WINDOW_SIZE);
            }

            self.hop_counter += 1;
            if self.hop_counter >= HOP_SIZE {
                self.hop_counter = 0;
                self.analyze();
            }

            // Smoothly interpolate LPC coefficients toward target
            for (c, &t) in self.lpc_coeffs.iter_mut().zip(&self.target_lpc_coeffs) {
                *c += 0.05 * (t - *c);
            }

            // Step 1: Inverse LPC filtering (extract excitation residual e[n])
            let mut residual = *s;
            for i in 1..=LPC_ORDER {
                residual += self.lpc_coeffs[i] * self.history[i - 1];
            }

            // Update analysis history
            for i in (1..LPC_ORDER).rev() {
                self.history[i] = self.history[i - 1];
            }
            self.history[0] = *s;

            // Step 2: Feminine Glottal Source Synthesis
            self.glottal_phase += phase_inc;
            if self.glottal_phase >= 1.0 {
                self.glottal_phase -= 1.0;
            }

            let feminine_pulse = Self::feminine_glottal_pulse(self.glottal_phase);
            let aspiration = self.next_noise() * self.aspiration_level;

            // Compute local excitation energy
            let res_energy = residual.abs().min(1.0);
            let feminine_excitation = (feminine_pulse * 0.85 + aspiration) * (res_energy * 1.2 + 0.02);

            // Blend synthetic feminine glottal source with residual envelope
            let excitation = residual * (1.0 - self.glottal_blend) + feminine_excitation * self.glottal_blend;

            // Step 3: All-pole synthesis filter
            let mut synth_sample = excitation;
            for i in 1..=LPC_ORDER {
                synth_sample -= self.lpc_coeffs[i] * self.synth_history[i - 1];
            }

            // Update synthesis history
            for i in (1..LPC_ORDER).rev() {
                self.synth_history[i] = self.synth_history[i - 1];
            }
            // Soft clipping on internal filter state for unconditional stability
            self.synth_history[0] = synth_sample.clamp(-1.5, 1.5);

            *s = synth_sample.clamp(-1.0, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_source_filter_vocoder_process_finite() {
        let mut vocoder = SourceFilterVocoder::new();
        let mut buffer = vec![0.1f32; 512];
        vocoder.process(&mut buffer);
        for &sample in &buffer {
            assert!(sample.is_finite());
            assert!((-1.0..=1.0).contains(&sample));
        }
    }
}
