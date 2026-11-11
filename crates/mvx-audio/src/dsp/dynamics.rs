use crate::dsp::utils::{LN10_OVER_20, TWENTY_OVER_LN10};

pub struct NoiseGate {
    threshold_linear: f32,
    attack_coeff: f32,
    release_coeff: f32,
    env: f32,
    gain: f32,
}

impl NoiseGate {
    pub fn new(threshold_db: f32, attack_ms: f32, release_ms: f32, sample_rate: f32) -> Self {
        let threshold_linear = 10f32.powf(threshold_db / 20.0);
        let attack_coeff = 1.0 - (-1.0 / (attack_ms.max(0.1) * 0.001 * sample_rate)).exp();
        let release_coeff = 1.0 - (-1.0 / (release_ms.max(1.0) * 0.001 * sample_rate)).exp();
        Self {
            threshold_linear,
            attack_coeff,
            release_coeff,
            env: 0.0,
            gain: 0.0,
        }
    }

    #[inline(always)]
    pub fn process_sample(&mut self, sample: f32) -> (f32, f32) {
        let abs = sample.abs();
        let coeff = if abs > self.env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env += (abs - self.env) * coeff;

        let close_threshold = self.threshold_linear * 0.707;
        let target_gain = if self.env > self.threshold_linear {
            1.0
        } else if self.env < close_threshold {
            0.0
        } else {
            self.gain
        };

        let g_coeff = if target_gain > self.gain {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.gain += (target_gain - self.gain) * g_coeff;

        let reduction_db = if self.gain < 0.999 {
            (-TWENTY_OVER_LN10 * self.gain.max(1e-4).ln()).max(0.0)
        } else {
            0.0
        };

        (sample * self.gain, reduction_db)
    }
}

/// Downward expander for smooth, natural noise-floor suppression.
/// Unlike a hard gate, it attenuates progressively below threshold without clicks or clipping words.
pub struct DownwardExpander {
    threshold_db: f32,
    threshold_linear: f32,
    ratio: f32,
    attack_coeff: f32,
    release_coeff: f32,
    max_attenuation_db: f32,
    env: f32,
    gain: f32,
}

impl DownwardExpander {
    pub fn new(
        threshold_db: f32,
        ratio: f32,
        attack_ms: f32,
        release_ms: f32,
        max_attenuation_db: f32,
        sample_rate: f32,
    ) -> Self {
        let attack_coeff = 1.0 - (-1.0 / (attack_ms.max(0.1) * 0.001 * sample_rate)).exp();
        let release_coeff = 1.0 - (-1.0 / (release_ms.max(1.0) * 0.001 * sample_rate)).exp();
        let threshold_linear = (threshold_db * LN10_OVER_20).exp();
        Self {
            threshold_db,
            threshold_linear,
            ratio: ratio.max(1.0),
            attack_coeff,
            release_coeff,
            max_attenuation_db: max_attenuation_db.abs(),
            env: 0.0,
            gain: 1.0,
        }
    }

    #[inline(always)]
    pub fn process_sample(&mut self, sample: f32) -> (f32, f32) {
        let abs = sample.abs();
        let coeff = if abs > self.env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env += (abs - self.env) * coeff;

        let target_gain = if self.env < self.threshold_linear {
            let env_db = TWENTY_OVER_LN10 * self.env.max(1e-5).ln();
            let under_db = (self.threshold_db - env_db).max(0.0);
            let atten_db = (under_db * (self.ratio - 1.0)).min(self.max_attenuation_db);
            (-atten_db * LN10_OVER_20).exp()
        } else {
            1.0
        };

        let g_coeff = if target_gain > self.gain {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.gain += (target_gain - self.gain) * g_coeff;

        let reduction_db = if self.gain < 0.999 {
            (-TWENTY_OVER_LN10 * self.gain.max(1e-4).ln()).max(0.0)
        } else {
            0.0
        };
        (sample * self.gain, reduction_db)
    }
}

pub struct Compressor {
    threshold_db: f32,
    threshold_linear: f32,
    slope: f32,
    attack_coeff: f32,
    release_coeff: f32,
    makeup_linear: f32,
    env: f32,
    gain_linear: f32,
}

impl Compressor {
    pub fn new(
        threshold_db: f32,
        ratio: f32,
        attack_ms: f32,
        release_ms: f32,
        makeup_db: f32,
        sample_rate: f32,
    ) -> Self {
        let attack_coeff = 1.0 - (-1.0 / (attack_ms.max(0.1) * 0.001 * sample_rate)).exp();
        let release_coeff = 1.0 - (-1.0 / (release_ms.max(1.0) * 0.001 * sample_rate)).exp();
        let makeup_linear = (makeup_db * LN10_OVER_20).exp();
        let threshold_linear = (threshold_db * LN10_OVER_20).exp();
        let r = ratio.max(1.0);
        Self {
            threshold_db,
            threshold_linear,
            slope: 1.0 - 1.0 / r,
            attack_coeff,
            release_coeff,
            makeup_linear,
            env: 0.0,
            gain_linear: 1.0,
        }
    }

    #[inline(always)]
    pub fn process_sample(&mut self, sample: f32) -> (f32, f32) {
        let abs = sample.abs();
        let coeff = if abs > self.env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env += (abs - self.env) * coeff;

        let (target_gain, target_reduction_db) = if self.env > self.threshold_linear {
            let env_db = TWENTY_OVER_LN10 * self.env.max(1e-5).ln();
            let red_db = ((env_db - self.threshold_db) * self.slope).max(0.0);
            ((-red_db * LN10_OVER_20).exp(), red_db)
        } else {
            (1.0, 0.0)
        };

        let g_coeff = if target_gain < self.gain_linear {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.gain_linear += (target_gain - self.gain_linear) * g_coeff;

        let out = sample * self.gain_linear * self.makeup_linear;
        (out, target_reduction_db)
    }
}

