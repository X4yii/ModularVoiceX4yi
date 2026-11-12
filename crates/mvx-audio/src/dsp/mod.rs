//! Real-time voice-processing chain.
//!
//! Everything in this module runs on the PipeWire capture thread. Buffers are
//! allocated when the path is rebuilt; `process` must not allocate, lock or log.

pub mod biquad;
pub mod chain;
pub mod deep_filter;
pub mod dynamics;
pub mod effects;
pub mod formant_warper;
pub mod spectrum;
pub mod utils;

#[allow(unused_imports)]
pub use biquad::Biquad;
#[allow(unused_imports)]
pub use chain::{DspChain, DspMetrics, DspParams};
#[allow(unused_imports)]
pub use deep_filter::DeepFilterReducer;
#[allow(unused_imports)]
pub use dynamics::{Compressor, DownwardExpander, NoiseGate};
#[allow(unused_imports)]
pub use effects::{Chorus, Distortion, Humanizer, Reverb, RingMod, Robotizer};
#[allow(unused_imports)]
pub use formant_warper::FeminineTractShaper;
#[allow(unused_imports)]
pub use spectrum::SpectrumAnalyzer;
#[allow(unused_imports)]
pub use utils::{
    smooth_toward, soft_limit, CONTROL_SMOOTH_SECONDS, GAIN_SMOOTH_SECONDS, LN10_OVER_20,
    MAX_CHUNK, SAMPLE_RATE, TONALITY_LIMIT, TWENTY_OVER_LN10,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::sync::Arc;
    use mvx_core::Quality;
    use crate::dsp::deep_filter::DF_HOP_SIZE;

    #[test]
    fn deep_filter_reducer_has_delay_latency_and_same_length() {
        let mut reducer = DeepFilterReducer::new(1.0, Arc::new(AtomicU32::new(1.0f32.to_bits())));
        let delay = reducer.delay_samples;
        let mut buffer = vec![0.25; DF_HOP_SIZE * 6];
        let orig_len = buffer.len();
        reducer.process_in_place(&mut buffer);
        assert_eq!(buffer.len(), orig_len);
        assert!(buffer[..delay].iter().all(|v| *v == 0.0));
        assert!(buffer[delay..].iter().any(|v| *v != 0.0));
    }

    #[test]
    fn limiter_never_exceeds_one() {
        for sample in [-8.0, -1.0, 0.0, 1.0, 8.0] {
            assert!(soft_limit(sample).abs() <= 1.0);
        }
    }

    #[test]
    fn bypass_without_pitch_or_formant_is_transparent() {
        let gain = std::sync::Arc::new(AtomicU32::new(0.0f32.to_bits()));
        let mute = std::sync::Arc::new(AtomicBool::new(false));
        let mut chain = DspChain::new(DspParams {
            pitch_semitones: 0.0,
            formant_semitones: 0.0,
            quality: Quality::Ultra,
            noise_reduction: None,
            speaker_gate: None,
            speaker_lookahead_ms: Arc::new(AtomicU32::new(0)),
            gain_db: gain,
            mute,
            pitch_control: Arc::new(AtomicU32::new(0.0f32.to_bits())),
            formant_control: Arc::new(AtomicU32::new(0.0f32.to_bits())),
            noise_strength: Arc::new(AtomicU32::new(0.75f32.to_bits())),
            noise_enabled: Arc::new(AtomicBool::new(false)),
            bypass: Arc::new(AtomicBool::new(false)),
            preset: None,
        })
        .unwrap();
        let input: Vec<f32> = (0..2048).map(|i| (i as f32 * 0.05).sin() * 0.2).collect();
        let mut output = vec![0.0; input.len()];
        chain.process(&input, &mut output);
        for (a, b) in input.iter().zip(output.iter()) {
            assert!((a - b).abs() < 1e-6);
        }
    }

    #[test]
    fn live_pitch_control_glides_instead_of_jumping() {
        let gain = Arc::new(AtomicU32::new(0.0f32.to_bits()));
        let mute = Arc::new(AtomicBool::new(false));
        let pitch = Arc::new(AtomicU32::new(6.0f32.to_bits()));
        let mut chain = DspChain::new(DspParams {
            pitch_semitones: 6.0,
            formant_semitones: 0.0,
            quality: Quality::Balanced,
            noise_reduction: None,
            speaker_gate: None,
            speaker_lookahead_ms: Arc::new(AtomicU32::new(0)),
            gain_db: gain,
            mute,
            pitch_control: pitch.clone(),
            formant_control: Arc::new(AtomicU32::new(0.0f32.to_bits())),
            noise_strength: Arc::new(AtomicU32::new(0.75f32.to_bits())),
            noise_enabled: Arc::new(AtomicBool::new(false)),
            bypass: Arc::new(AtomicBool::new(false)),
            preset: None,
        })
        .unwrap();
        let input = vec![0.0; 256];
        let mut output = vec![0.0; input.len()];

        pitch.store(0.0f32.to_bits(), Ordering::Relaxed);
        chain.process(&input, &mut output);
        assert!(chain.last_pitch > 0.0 && chain.last_pitch < 6.0);

        for _ in 0..40 {
            chain.process(&input, &mut output);
        }
        assert!(chain.last_pitch.abs() < 0.001);
    }

    #[test]
    fn gain_changes_are_smoothed() {
        let gain = Arc::new(AtomicU32::new(0.0f32.to_bits()));
        let mute = Arc::new(AtomicBool::new(false));
        let mut chain = DspChain::new(DspParams {
            pitch_semitones: 0.0,
            formant_semitones: 0.0,
            quality: Quality::Balanced,
            noise_reduction: None,
            speaker_gate: None,
            speaker_lookahead_ms: Arc::new(AtomicU32::new(0)),
            gain_db: gain.clone(),
            mute,
            pitch_control: Arc::new(AtomicU32::new(0.0f32.to_bits())),
            formant_control: Arc::new(AtomicU32::new(0.0f32.to_bits())),
            noise_strength: Arc::new(AtomicU32::new(0.75f32.to_bits())),
            noise_enabled: Arc::new(AtomicBool::new(false)),
            bypass: Arc::new(AtomicBool::new(false)),
            preset: None,
        })
        .unwrap();
        let input = vec![0.25; 256];
        let mut output = vec![0.0; input.len()];

        gain.store((-20.0f32).to_bits(), Ordering::Relaxed);
        chain.process(&input, &mut output);
        assert!(output[0] > 0.15, "first block should not jump to -20 dB");

        for _ in 0..40 {
            chain.process(&input, &mut output);
        }
        assert!((output[0] - 0.025).abs() < 0.002);
    }

    #[test]
    fn octave_up_shift_changes_sine_frequency() {
        let gain = std::sync::Arc::new(AtomicU32::new(0.0f32.to_bits()));
        let mute = std::sync::Arc::new(AtomicBool::new(false));
        let mut chain = DspChain::new(DspParams {
            pitch_semitones: 12.0,
            formant_semitones: 0.0,
            quality: Quality::Balanced,
            noise_reduction: None,
            speaker_gate: None,
            speaker_lookahead_ms: Arc::new(AtomicU32::new(0)),
            gain_db: gain,
            mute,
            pitch_control: Arc::new(AtomicU32::new(12.0f32.to_bits())),
            formant_control: Arc::new(AtomicU32::new(0.0f32.to_bits())),
            noise_strength: Arc::new(AtomicU32::new(0.75f32.to_bits())),
            noise_enabled: Arc::new(AtomicBool::new(false)),
            bypass: Arc::new(AtomicBool::new(false)),
            preset: None,
        })
        .unwrap();

        let freq = 440.0f32;
        let block_size = 512;
        let mut input = vec![0.0f32; block_size];
        let mut output = vec![0.0f32; block_size];

        for i in 0..block_size {
            input[i] = (2.0 * std::f32::consts::PI * freq * i as f32 / SAMPLE_RATE).sin();
        }

        // Prime the vocoder
        for _ in 0..8 {
            chain.process(&input, &mut output);
        }

        let mut zero_crossings_in = 0;
        let mut zero_crossings_out = 0;
        for i in 1..block_size {
            if (input[i - 1] < 0.0 && input[i] >= 0.0) || (input[i - 1] >= 0.0 && input[i] < 0.0) {
                zero_crossings_in += 1;
            }
            if (output[i - 1] < 0.0 && output[i] >= 0.0)
                || (output[i - 1] >= 0.0 && output[i] < 0.0)
            {
                zero_crossings_out += 1;
            }
        }

        assert!(
            zero_crossings_out > zero_crossings_in,
            "pitch-shifted output should have more zero crossings ({zero_crossings_out} vs {zero_crossings_in})"
        );
    }

    #[test]
    fn high_pass_filter_attenuates_low_frequencies() {
        let mut hpf = Biquad::high_pass(300.0, SAMPLE_RATE, 0.707);

        // 50 Hz should be heavily attenuated
        let mut low_peak = 0.0f32;
        for i in 0..1000 {
            let s = (2.0 * std::f32::consts::PI * 50.0 * i as f32 / SAMPLE_RATE).sin();
            let out = hpf.process(s);
            if i > 200 {
                low_peak = low_peak.max(out.abs());
            }
        }
        assert!(low_peak < 0.25, "50 Hz should be attenuated, got {low_peak}");

        // 1000 Hz should pass through nearly unattenuated
        let mut mid_peak = 0.0f32;
        for i in 0..1000 {
            let s = (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / SAMPLE_RATE).sin();
            let out = hpf.process(s);
            if i > 200 {
                mid_peak = mid_peak.max(out.abs());
            }
        }
        assert!(
            mid_peak > 0.9,
            "1000 Hz should pass through, got {mid_peak}"
        );
    }

    #[test]
    fn noise_gate_attenuates_silence() {
        let mut gate = NoiseGate::new(-30.0, 5.0, 50.0, SAMPLE_RATE);
        // Feed silence/noise at -50 dB (amplitude ~0.003)
        let mut out_val = 0.0;
        for _ in 0..1000 {
            let (out, red) = gate.process_sample(0.003);
            out_val = out;
            let _ = red;
        }
        assert!(
            out_val < 0.0005,
            "gate should stay closed on sub-threshold signal"
        );

        // Feed strong signal at 0 dB (amplitude 0.5)
        for _ in 0..2000 {
            let (out, _) = gate.process_sample(0.5);
            out_val = out;
        }
        assert!(
            (out_val - 0.5).abs() < 0.05,
            "gate should open on strong signal"
        );

        // Feed silence again for 10000 samples (~200ms) to ensure release closes
        for _ in 0..10000 {
            let (out, _) = gate.process_sample(0.0001);
            out_val = out;
        }
        assert!(out_val < 0.00005, "gate should close again after release");
    }

    #[test]
    fn compressor_reduces_loud_signals() {
        let mut comp = Compressor::new(-12.0, 4.0, 5.0, 50.0, 0.0, SAMPLE_RATE);
        // Threshold -12 dB is amplitude ~0.25. Feed 0.8
        let mut last_out = 0.0;
        let mut last_red = 0.0;
        for _ in 0..2000 {
            let (out, red) = comp.process_sample(0.8);
            last_out = out;
            last_red = red;
        }
        assert!(last_out < 0.6, "loud signal should be compressed");
        assert!(last_red > 2.0, "reduction dB should be reported");
    }

    #[test]
    fn distortion_saturates_properly() {
        let mut dist = Distortion::new(5.0, 0, 1.0);
        let out = dist.process_sample(0.5);
        // Without distortion, 0.5; with drive 5.0, x=2.5, saturated < 1.0
        assert!(out > 0.6 && out <= 1.0);
    }

    #[test]
    fn downward_expander_cleans_noise_floor() {
        let mut expander = DownwardExpander::new(-38.0, 3.0, 1.5, 60.0, 40.0, SAMPLE_RATE);

        // Strong speech signal at -15 dB (amp ~0.18) should pass unattenuated (gain = 1.0)
        let mut last_gain = 0.0f32;
        for _ in 0..2000 {
            let (out, red) = expander.process_sample(0.18);
            last_gain = out / 0.18;
            let _ = red;
        }
        assert!(
            (last_gain - 1.0).abs() < 0.05,
            "speech signal should pass transparently"
        );

        // Noise floor at -50 dB (amp ~0.003) should be heavily attenuated
        let mut noise_out = 0.0f32;
        let mut noise_red = 0.0f32;
        for _ in 0..30000 {
            let (out, red) = expander.process_sample(0.003);
            noise_out = out;
            noise_red = red;
        }
        assert!(
            noise_red > 15.0,
            "noise floor should suffer downward expansion (>15 dB reduction, got {noise_red})"
        );
        assert!(
            noise_out < 0.001,
            "noise floor amplitude should drop significantly"
        );
    }

    #[test]
    fn deep_filter_net_inference_runs() {
        use deep_filter_rt::tract::DfTract;
        use ndarray::Array2;

        let mut df = DfTract::default();
        let hop = df.hop_size;
        let mut noisy = Array2::<f32>::zeros((1, hop));
        let mut enh = Array2::<f32>::zeros((1, hop));

        for i in 0..hop {
            noisy[[0, i]] = (i as f32 * 0.1).sin() * 0.4 + 0.02;
        }

        let lsnr = df.process(noisy.view(), enh.view_mut()).unwrap();
        assert!(lsnr.is_finite(), "lsnr should be finite, got {lsnr}");
    }

    #[test]
    fn openvoice_model_loads_with_tract() {
        use tract_onnx::prelude::*;
        let path = mvx_core::openvoice_dir().join("tone_extract.onnx");
        if path.exists() {
            let model = tract_onnx::onnx()
                .model_for_path(&path)
                .expect("Failed to parse tone_extract.onnx");
            println!("Loaded tone_extract: inputs={}", model.inputs.len());
        }
        let color_path = mvx_core::openvoice_dir().join("tone_color.onnx");
        if color_path.exists() {
            let model = tract_onnx::onnx()
                .model_for_path(&color_path)
                .expect("Failed to parse tone_color.onnx");
            println!("Loaded tone_color: inputs={}", model.inputs.len());
        }
    }

    #[test]
    fn female_preset_processes_silence_and_speech_cleanly() {
        let female = mvx_core::builtin_presets()
            .into_iter()
            .find(|p| p.id == mvx_core::PRESET_FEMALE)
            .expect("female preset exists");

        let mut chain = DspChain::new(DspParams {
            pitch_semitones: female.pitch_semitones,
            formant_semitones: female.formant_semitones,
            quality: female.quality,
            noise_reduction: female.noise_reduction(),
            speaker_gate: None,
            speaker_lookahead_ms: Arc::new(AtomicU32::new(0)),
            gain_db: Arc::new(AtomicU32::new(0.0f32.to_bits())),
            mute: Arc::new(AtomicBool::new(false)),
            pitch_control: Arc::new(AtomicU32::new(female.pitch_semitones.to_bits())),
            formant_control: Arc::new(AtomicU32::new(female.formant_semitones.to_bits())),
            noise_strength: Arc::new(AtomicU32::new(0.75f32.to_bits())),
            noise_enabled: Arc::new(AtomicBool::new(true)),
            bypass: Arc::new(AtomicBool::new(false)),
            preset: Some(female),
        })
        .unwrap();

        // 1. Silence must stay truly silent (no self-oscillation / DC buzz)
        let silence = vec![0.0f32; 256];
        let mut out = vec![0.0f32; 256];
        for _ in 0..40 {
            chain.process(&silence, &mut out);
        }
        let max_silence = out.iter().map(|s| s.abs()).fold(0.0f32, f32::max);
        assert!(
            max_silence < 1e-4,
            "silence produced spurious noise/buzz: {max_silence}"
        );

        // 2. Voiced speech simulation (120 Hz + harmonics) must be finite and non-clipping
        let mut speech = vec![0.0f32; 256];
        let mut peak = 0.0f32;
        for block in 0..40 {
            for (i, s) in speech.iter_mut().enumerate() {
                let t = (block * 256 + i) as f32 / SAMPLE_RATE;
                *s = 0.25 * (2.0 * std::f32::consts::PI * 120.0 * t).sin()
                    + 0.12 * (2.0 * std::f32::consts::PI * 240.0 * t).sin()
                    + 0.06 * (2.0 * std::f32::consts::PI * 480.0 * t).sin();
            }
            chain.process(&speech, &mut out);
            for &v in &out {
                assert!(v.is_finite());
                assert!(v.abs() <= 1.0);
                peak = peak.max(v.abs());
            }
        }
        assert!(peak > 0.05, "female voice output was unexpectedly quiet: {peak}");
    }
}
