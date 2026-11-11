pub const SAMPLE_RATE: f32 = 48_000.0;
pub const MAX_CHUNK: usize = 8_192;
pub const CONTROL_SMOOTH_SECONDS: f32 = 0.025;
pub const GAIN_SMOOTH_SECONDS: f32 = 0.020;
pub const TONALITY_LIMIT: f32 = 4_800.0 / 48_000.0;
pub const LN10_OVER_20: f32 = std::f32::consts::LN_10 / 20.0;
pub const TWENTY_OVER_LN10: f32 = 20.0 / std::f32::consts::LN_10;

/// Move a control value toward its target with an exponential time constant.
/// Slider updates arrive in small steps; feeding those steps straight into the
/// phase vocoder causes audible zipper noise and warbling.
pub fn smooth_toward(current: &mut f32, target: f32, frames: usize, seconds: f32) {
    if frames == 0 || (*current - target).abs() <= f32::EPSILON {
        *current = target;
        return;
    }
    let coeff = 1.0 - (-(frames as f32) / (seconds * SAMPLE_RATE)).exp();
    *current += (target - *current) * coeff;
    if (target - *current).abs() < 0.0001 {
        *current = target;
    }
}

/// Linear below 0.95, then a smooth knee up to 1.0. This is deliberately
/// cheap: it is a safety net, not a loudness maximizer.
pub fn soft_limit(sample: f32) -> f32 {
    let abs = sample.abs();
    if abs <= 0.95 {
        sample
    } else {
        let sign = sample.signum();
        let knee = (abs - 0.95) / 0.05;
        sign * (0.95 + 0.05 * (knee / (1.0 + knee)))
    }
}

