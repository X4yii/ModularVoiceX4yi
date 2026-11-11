use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

use signalsmith_stretch::Stretch;

use mvx_core::{Preset, Quality, SpeakerGate};

use crate::dsp::biquad::Biquad;
use crate::dsp::deep_filter::DeepFilterReducer;
use crate::dsp::dynamics::{Compressor, DownwardExpander, NoiseGate};
use crate::dsp::effects::{Chorus, Distortion, Humanizer, Reverb, RingMod, Robotizer};
use crate::dsp::formant_warper::FeminineTractShaper;
use crate::dsp::source_filter::SourceFilterVocoder;
use crate::dsp::spectrum::SpectrumAnalyzer;
use crate::dsp::utils::*;

#[derive(Clone, Debug, Default)]
pub struct DspMetrics {
    pub input_rms: f32,
    pub output_rms: f32,
    pub gate_reduction_db: f32,
    pub comp_reduction_db: f32,
    pub spectrum: [f32; 8],
}

pub struct DspParams {
    pub pitch_semitones: f32,
    pub formant_semitones: f32,
    pub quality: Quality,
    pub noise_reduction: Option<f32>,
    pub speaker_gate: Option<SpeakerGate>,
    pub speaker_lookahead_ms: Arc<AtomicU32>,
    pub gain_db: Arc<AtomicU32>,
    pub mute: Arc<AtomicBool>,
    pub pitch_control: Arc<AtomicU32>,
    pub formant_control: Arc<AtomicU32>,
    pub noise_strength: Arc<AtomicU32>,
    pub noise_enabled: Arc<AtomicBool>,
    pub bypass: Arc<AtomicBool>,
    pub preset: Option<Preset>,
}

pub struct DspChain {
    pub stretch: Stretch,
    pub noise: DeepFilterReducer,
    pub gate: Option<SpeakerGate>,
    pub gate_delay: Vec<f32>,
    pub gate_pos: usize,
    pub gate_gain: f32,
    pub gate_attack: f32,
    pub gate_release: f32,
    pub scratch: Vec<f32>,
    pub pitch_out: Vec<f32>,
    pub gain_db: Arc<AtomicU32>,
    pub mute: Arc<AtomicBool>,
    pub pitch_control: Arc<AtomicU32>,
    pub formant_control: Arc<AtomicU32>,
    pub noise_enabled: Arc<AtomicBool>,
    pub speaker_lookahead_ms: Arc<AtomicU32>,
    pub bypass: Arc<AtomicBool>,
    pub last_pitch: f32,
    pub last_formant: f32,
    pub gain_current: f32,
    pub latency_ms: f32,
    // Voice Lab rack:
    pub high_pass: Option<Biquad>,
    pub noise_gate: Option<NoiseGate>,
    pub eq_low: Option<Biquad>,
    pub eq_mid: Option<Biquad>,
    pub eq_high: Option<Biquad>,
    pub compressor: Option<Compressor>,
    pub chorus: Option<Chorus>,
    pub robotizer: Option<Robotizer>,
    pub ring_mod: Option<RingMod>,
    pub distortion: Option<Distortion>,
    pub reverb: Option<Reverb>,
    pub humanizer: Option<Humanizer>,
    pub source_filter: Option<SourceFilterVocoder>,
    pub tract_shaper: Option<FeminineTractShaper>,
    pub subsonic_filter: Biquad,
    pub noise_expander: DownwardExpander,
    pub spectrum: SpectrumAnalyzer,
    pub last_metrics: DspMetrics,
}

impl DspChain {
    pub fn new(params: DspParams) -> anyhow::Result<Self> {
        let block = params.quality.block_size();
        let interval = params.quality.interval();
        let mut stretch = Stretch::new(1, block, interval);
        stretch.signalsmith_stretch_set_formant_base(135.0 / SAMPLE_RATE);
        stretch.set_transpose_factor_semitones(params.pitch_semitones, Some(TONALITY_LIMIT));
        stretch.set_formant_factor_semitones(params.formant_semitones, true);

        let gain_db = f32::from_bits(params.gain_db.load(Ordering::Relaxed));
        let gain_current = if params.mute.load(Ordering::Relaxed) {
            0.0
        } else {
            10f32.powf(gain_db / 20.0)
        };

        let initial_noise = params.noise_reduction.unwrap_or(0.75);
        let noise = DeepFilterReducer::new(initial_noise, params.noise_strength.clone());

        // Max lookahead 300 ms (14400 samples at 48 kHz).
        let max_lookahead_samples = 300 * SAMPLE_RATE as usize / 1000;
        let gate_delay = vec![0.0; max_lookahead_samples.max(1)];

        let mut latency_ms = params.quality.latency_ms();
        if params.noise_reduction.is_some() {
            latency_ms += noise.delay_ms();
        }

        let attack = 1.0 - (-1.0 / (0.020 * SAMPLE_RATE)).exp();
        let release = 1.0 - (-1.0 / (0.140 * SAMPLE_RATE)).exp();

        let high_pass = params
            .preset
            .as_ref()
            .and_then(|p| p.high_pass())
            .map(|cutoff| Biquad::high_pass(cutoff, SAMPLE_RATE, 0.707));

        let noise_gate = params
            .preset
            .as_ref()
            .and_then(|p| p.noise_gate())
            .map(|g| NoiseGate::new(g.threshold_db, g.attack_ms, g.release_ms, SAMPLE_RATE));

        let (eq_low, eq_mid, eq_high) =
            if let Some((low, mid, high)) = params.preset.as_ref().and_then(|p| p.equalizer()) {
                (
                    Some(Biquad::low_shelf(120.0, SAMPLE_RATE, low)),
                    Some(Biquad::peaking_eq(1800.0, SAMPLE_RATE, mid, 1.0)),
                    Some(Biquad::high_shelf(8000.0, SAMPLE_RATE, high)),
                )
            } else {
                (None, None, None)
            };

        let compressor = params
            .preset
            .as_ref()
            .and_then(|p| p.compressor())
            .map(|c| {
                Compressor::new(
                    c.threshold_db,
                    c.ratio,
                    c.attack_ms,
                    c.release_ms,
                    c.makeup_db,
                    SAMPLE_RATE,
                )
            });

        let chorus = params
            .preset
            .as_ref()
            .and_then(|p| p.chorus())
            .map(|c| Chorus::new(c.rate_hz, c.depth_ms, c.mix, SAMPLE_RATE));

        let robotizer = params
            .preset
            .as_ref()
            .and_then(|p| p.robotizer())
            .map(|(f, m)| Robotizer::new(f, m));

        let ring_mod = params
            .preset
            .as_ref()
            .and_then(|p| p.ring_mod())
            .map(|(f, m)| RingMod::new(f, m));

        let distortion = params
            .preset
            .as_ref()
            .and_then(|p| p.distortion())
            .map(|d| Distortion::new(d.drive, d.crush_bits, d.mix));

        let reverb = params
            .preset
            .as_ref()
            .and_then(|p| p.reverb())
            .map(|r| Reverb::new(r.room_size, r.damping, r.mix));

        let humanizer = params
            .preset
            .as_ref()
            .and_then(|p| p.humanizer())
            .map(|(d, r)| Humanizer::new(d, r));

        let is_female = params
            .preset
            .as_ref()
            .map(|p| p.id.as_str() == mvx_core::PRESET_FEMALE)
            .unwrap_or(false);

        let source_filter = if is_female {
            let mut vocoder = SourceFilterVocoder::new();
            let target_f0 = 120.0 * 2.0f32.powf(params.pitch_semitones / 12.0);
            vocoder.set_target_pitch(target_f0);
            Some(vocoder)
        } else {
            None
        };

        let tract_shaper = if is_female {
            Some(FeminineTractShaper::new())
        } else {
            None
        };

        Ok(Self {
            stretch,
            noise,
            gate: params.speaker_gate,
            gate_delay,
            gate_pos: 0,
            gate_gain: 1.0,
            gate_attack: attack,
            gate_release: release,
            scratch: vec![0.0; MAX_CHUNK],
            pitch_out: vec![0.0; MAX_CHUNK],
            gain_db: params.gain_db,
            mute: params.mute,
            pitch_control: params.pitch_control,
            formant_control: params.formant_control,
            noise_enabled: params.noise_enabled,
            speaker_lookahead_ms: params.speaker_lookahead_ms,
            bypass: params.bypass,
            last_pitch: params.pitch_semitones,
            last_formant: params.formant_semitones,
            gain_current,
            latency_ms,
            high_pass,
            noise_gate,
            eq_low,
            eq_mid,
            eq_high,
            compressor,
            chorus,
            robotizer,
            ring_mod,
            distortion,
            reverb,
            humanizer,
            source_filter,
            tract_shaper,
            subsonic_filter: Biquad::high_pass(85.0, SAMPLE_RATE, 0.707),
            noise_expander: DownwardExpander::new(-38.0, 3.0, 1.5, 60.0, 40.0, SAMPLE_RATE),
            spectrum: SpectrumAnalyzer::new(SAMPLE_RATE),
            last_metrics: DspMetrics::default(),
        })
    }

    pub fn latency_ms(&self) -> f32 {
        self.latency_ms
    }

    pub fn last_metrics(&self) -> &DspMetrics {
        &self.last_metrics
    }

    /// Update dynamic filter chain parameters in-place without restarting PipeWire.
    pub fn update_preset_filters(&mut self, preset: &Preset) {
        self.high_pass = preset
            .high_pass()
            .map(|cutoff| Biquad::high_pass(cutoff, SAMPLE_RATE, 0.707));

        self.noise_gate = preset
            .noise_gate()
            .map(|g| NoiseGate::new(g.threshold_db, g.attack_ms, g.release_ms, SAMPLE_RATE));

        let (eq_low, eq_mid, eq_high) = if let Some((low, mid, high)) = preset.equalizer() {
            (
                Some(Biquad::low_shelf(120.0, SAMPLE_RATE, low)),
                Some(Biquad::peaking_eq(1800.0, SAMPLE_RATE, mid, 1.0)),
                Some(Biquad::high_shelf(8000.0, SAMPLE_RATE, high)),
            )
        } else {
            (None, None, None)
        };
        self.eq_low = eq_low;
        self.eq_mid = eq_mid;
        self.eq_high = eq_high;

        self.compressor = preset.compressor().map(|c| {
            Compressor::new(
                c.threshold_db,
                c.ratio,
                c.attack_ms,
                c.release_ms,
                c.makeup_db,
                SAMPLE_RATE,
            )
        });

        self.chorus = preset
            .chorus()
            .map(|c| Chorus::new(c.rate_hz, c.depth_ms, c.mix, SAMPLE_RATE));

        self.robotizer = preset.robotizer().map(|(f, m)| Robotizer::new(f, m));

        self.ring_mod = preset.ring_mod().map(|(f, m)| RingMod::new(f, m));

        self.distortion = preset
            .distortion()
            .map(|d| Distortion::new(d.drive, d.crush_bits, d.mix));

        self.reverb = preset
            .reverb()
            .map(|r| Reverb::new(r.room_size, r.damping, r.mix));

        self.humanizer = preset.humanizer().map(|(d, r)| Humanizer::new(d, r));

        let is_female = preset.id == mvx_core::PRESET_FEMALE;
        if is_female {
            let mut vocoder = self.source_filter.take().unwrap_or_default();
            let target_f0 = 120.0 * 2.0f32.powf(preset.pitch_semitones / 12.0);
            vocoder.set_target_pitch(target_f0);
            self.source_filter = Some(vocoder);
            if self.tract_shaper.is_none() {
                self.tract_shaper = Some(FeminineTractShaper::new());
            }
        } else {
            self.source_filter = None;
            self.tract_shaper = None;
        }
    }

    /// Process mono samples in place. `input` and `output` must have the same
    /// length. This is called from the realtime callback.
    pub fn process(&mut self, input: &[f32], output: &mut [f32]) {
        debug_assert_eq!(input.len(), output.len());
        let total = input.len().min(output.len());
        if total == 0 {
            return;
        }

        // 1. Input RMS and spectrum analysis
        let mut sum_sq_in = 0.0f32;
        for &s in &input[..total] {
            sum_sq_in += s * s;
        }
        let in_rms = (sum_sq_in / total as f32).sqrt();
        let spectrum_bands = self.spectrum.process_block(&input[..total]);

        let gain_db = f32::from_bits(self.gain_db.load(Ordering::Relaxed));
        let gain_target = if self.mute.load(Ordering::Relaxed) {
            0.0
        } else {
            10f32.powf(gain_db / 20.0)
        };
        smooth_toward(
            &mut self.gain_current,
            gain_target,
            total,
            GAIN_SMOOTH_SECONDS,
        );
        let gain = self.gain_current;

        let is_bypassed = self.bypass.load(Ordering::Relaxed);
        if is_bypassed {
            let mut sum_sq_out = 0.0f32;
            for (dst, src) in output[..total].iter_mut().zip(input[..total].iter()) {
                let out = soft_limit(*src * gain);
                *dst = out;
                sum_sq_out += out * out;
            }
            let out_rms = (sum_sq_out / total as f32).sqrt();
            self.last_metrics = DspMetrics {
                input_rms: in_rms,
                output_rms: out_rms,
                gate_reduction_db: 0.0,
                comp_reduction_db: 0.0,
                spectrum: spectrum_bands,
            };
            return;
        }

        let pitch_target = f32::from_bits(self.pitch_control.load(Ordering::Relaxed));
        let previous_pitch = self.last_pitch;
        smooth_toward(
            &mut self.last_pitch,
            pitch_target,
            total,
            CONTROL_SMOOTH_SECONDS,
        );

        let hum_offset = if let Some(h) = self.humanizer.as_mut() {
            h.get_pitch_offset(total, SAMPLE_RATE)
        } else {
            0.0
        };
        let effective_pitch = self.last_pitch + hum_offset;

        if (effective_pitch - previous_pitch).abs() > 0.0001 {
            self.stretch
                .set_transpose_factor_semitones(effective_pitch, Some(TONALITY_LIMIT));
        }

        let formant_target = f32::from_bits(self.formant_control.load(Ordering::Relaxed));
        let previous_formant = self.last_formant;
        smooth_toward(
            &mut self.last_formant,
            formant_target,
            total,
            CONTROL_SMOOTH_SECONDS,
        );
        if (self.last_formant - previous_formant).abs() > 0.0001 {
            self.stretch
                .set_formant_factor_semitones(self.last_formant, true);
        }

        let has_pitch_effect = effective_pitch.abs() > 0.001 || self.last_formant.abs() > 0.001;
        let noise_on = self.noise_enabled.load(Ordering::Relaxed);

        let mut max_gate_red = 0.0f32;
        let mut max_comp_red = 0.0f32;

        let mut pos = 0;
        while pos < total {
            let len = (total - pos).min(MAX_CHUNK);
            let src = &input[pos..pos + len];

            // 0. Pre-filtro subsónico dedicado (85 Hz) si la reducción de ruido está activa
            if noise_on {
                for (dst, &s) in self.scratch[..len].iter_mut().zip(src.iter()) {
                    *dst = self.subsonic_filter.process(s);
                }
            } else {
                self.scratch[..len].copy_from_slice(src);
            }

            // 1. High-Pass Filter del preset (si se configuró corte creativo más alto)
            if let Some(hpf) = self.high_pass.as_mut() {
                for s in self.scratch[..len].iter_mut() {
                    *s = hpf.process(*s);
                }
            }

            // 2. Noise Gate con histéresis
            if let Some(gate) = self.noise_gate.as_mut() {
                for s in self.scratch[..len].iter_mut() {
                    let (filtered, red_db) = gate.process_sample(*s);
                    *s = filtered;
                    if red_db > max_gate_red {
                        max_gate_red = red_db;
                    }
                }
            }

            // 3. Supresion de ruido DeepFilterNet3 (in-place, sin asignacion ni buffer en stack)
            if noise_on {
                self.noise.process_in_place(&mut self.scratch[..len]);
            }

            // 4. Modulación de Tono y Formantes
            if has_pitch_effect {
                self.stretch
                    .process(&self.scratch[..len], &mut self.pitch_out[..len]);
            } else {
                self.pitch_out[..len].copy_from_slice(&self.scratch[..len]);
            }

            // 4b. Deconstrucción Source-Filter & Pulso Glótico Femenino Suave (LF-Model + Aspiración)
            if let Some(vocoder) = self.source_filter.as_mut() {
                vocoder.process(&mut self.pitch_out[..len]);
            }

            // 4c. Remodelado No-Lineal de Formantes y Brillo Aéreo
            if let Some(shaper) = self.tract_shaper.as_mut() {
                shaper.process_buffer(&mut self.pitch_out[..len]);
            }

            // 5. Ecualizador paramétrico de 3 bandas (fusionado en una sola pasada)
            if let (Some(eq_l), Some(eq_m), Some(eq_h)) = (
                self.eq_low.as_mut(),
                self.eq_mid.as_mut(),
                self.eq_high.as_mut(),
            ) {
                for s in self.pitch_out[..len].iter_mut() {
                    *s = eq_h.process(eq_m.process(eq_l.process(*s)));
                }
            }

            // 6. Compresor dinámico
            if let Some(comp) = self.compressor.as_mut() {
                for s in self.pitch_out[..len].iter_mut() {
                    let (compressed, red_db) = comp.process_sample(*s);
                    *s = compressed;
                    if red_db > max_comp_red {
                        max_comp_red = red_db;
                    }
                }
            }

            // 7. Efectos creativos (Character FX)
            if let Some(robot) = self.robotizer.as_mut() {
                for s in self.pitch_out[..len].iter_mut() {
                    *s = robot.process_sample(*s, SAMPLE_RATE);
                }
            }
            if let Some(ring) = self.ring_mod.as_mut() {
                for s in self.pitch_out[..len].iter_mut() {
                    *s = ring.process_sample(*s, SAMPLE_RATE);
                }
            }
            if let Some(dist) = self.distortion.as_mut() {
                for s in self.pitch_out[..len].iter_mut() {
                    *s = dist.process_sample(*s);
                }
            }
            if let Some(chorus) = self.chorus.as_mut() {
                for s in self.pitch_out[..len].iter_mut() {
                    *s = chorus.process_sample(*s, SAMPLE_RATE);
                }
            }
            if let Some(reverb) = self.reverb.as_mut() {
                for s in self.pitch_out[..len].iter_mut() {
                    *s = reverb.process_sample(*s);
                }
            }

            // 8. Speaker Gate ("Solo mi voz") y ganancia
            if self.gate.is_some() {
                let mut pitch_out = std::mem::take(&mut self.pitch_out);
                self.apply_gate(&mut pitch_out[..len], gain, &mut output[pos..pos + len]);
                self.pitch_out = pitch_out;
            } else {
                for (dst, src) in output[pos..pos + len]
                    .iter_mut()
                    .zip(self.pitch_out[..len].iter())
                {
                    *dst = *src * gain;
                }
            }

            // 9. Expansor Descendente Inteligente suave:
            // Elimina el siseo residual y ruido de fondo en reposo / pausas cuando la reducción de ruido está activa.
            if noise_on {
                for s in output[pos..pos + len].iter_mut() {
                    let (cleaned, red_db) = self.noise_expander.process_sample(*s);
                    *s = cleaned;
                    if red_db > max_gate_red {
                        max_gate_red = red_db;
                    }
                }
            }
            pos += len;
        }

        let mut sum_sq_out = 0.0f32;
        for sample in &mut output[..total] {
            *sample = soft_limit(*sample);
            sum_sq_out += *sample * *sample;
        }
        let out_rms = (sum_sq_out / total as f32).sqrt();

        self.last_metrics = DspMetrics {
            input_rms: in_rms,
            output_rms: out_rms,
            gate_reduction_db: max_gate_red,
            comp_reduction_db: max_comp_red,
            spectrum: spectrum_bands,
        };
    }

    /// Stage 1 of the hybrid DSP + Neural pipeline:
    /// Runs subsonic filter, HighPass, NoiseGate, DeepFilterNet3, and Signalsmith
    /// pitch + formant pre-alignment before feeding the neural tone color converter.
    pub fn process_pre_neural(&mut self, input: &[f32], output: &mut [f32]) -> f32 {
        debug_assert_eq!(input.len(), output.len());
        let total = input.len().min(output.len());
        if total == 0 {
            return 0.0;
        }

        if self.bypass.load(Ordering::Relaxed) {
            output[..total].copy_from_slice(&input[..total]);
            return 0.0;
        }

        let pitch_target = f32::from_bits(self.pitch_control.load(Ordering::Relaxed));
        let previous_pitch = self.last_pitch;
        smooth_toward(
            &mut self.last_pitch,
            pitch_target,
            total,
            CONTROL_SMOOTH_SECONDS,
        );

        let hum_offset = if let Some(h) = self.humanizer.as_mut() {
            h.get_pitch_offset(total, SAMPLE_RATE)
        } else {
            0.0
        };
        let effective_pitch = self.last_pitch + hum_offset;

        if (effective_pitch - previous_pitch).abs() > 0.0001 {
            self.stretch
                .set_transpose_factor_semitones(effective_pitch, Some(TONALITY_LIMIT));
        }

        let formant_target = f32::from_bits(self.formant_control.load(Ordering::Relaxed));
        let previous_formant = self.last_formant;
        smooth_toward(
            &mut self.last_formant,
            formant_target,
            total,
            CONTROL_SMOOTH_SECONDS,
        );
        if (self.last_formant - previous_formant).abs() > 0.0001 {
            self.stretch
                .set_formant_factor_semitones(self.last_formant, true);
        }

        let has_pitch_effect = effective_pitch.abs() > 0.001 || self.last_formant.abs() > 0.001;
        let noise_on = self.noise_enabled.load(Ordering::Relaxed);
        let mut max_gate_red = 0.0f32;

        let mut pos = 0;
        while pos < total {
            let len = (total - pos).min(MAX_CHUNK);
            let src = &input[pos..pos + len];

            if noise_on {
                for (dst, &s) in self.scratch[..len].iter_mut().zip(src.iter()) {
                    *dst = self.subsonic_filter.process(s);
                }
            } else {
                self.scratch[..len].copy_from_slice(src);
            }

            if let Some(hpf) = self.high_pass.as_mut() {
                for s in self.scratch[..len].iter_mut() {
                    *s = hpf.process(*s);
                }
            }

            if let Some(gate) = self.noise_gate.as_mut() {
                for s in self.scratch[..len].iter_mut() {
                    let (filtered, red_db) = gate.process_sample(*s);
                    *s = filtered;
                    if red_db > max_gate_red {
                        max_gate_red = red_db;
                    }
                }
            }

            if noise_on {
                self.noise.process_in_place(&mut self.scratch[..len]);
            }

            if has_pitch_effect {
                self.stretch
                    .process(&self.scratch[..len], &mut output[pos..pos + len]);
            } else {
                output[pos..pos + len].copy_from_slice(&self.scratch[..len]);
            }

            if let Some(vocoder) = self.source_filter.as_mut() {
                vocoder.process(&mut output[pos..pos + len]);
            }

            if let Some(shaper) = self.tract_shaper.as_mut() {
                shaper.process_buffer(&mut output[pos..pos + len]);
            }

            pos += len;
        }

        max_gate_red
    }

    /// Stage 3 of the hybrid DSP + Neural pipeline:
    /// Post-effects for neural voice output (EQ, Compressor, Character FX, SpeakerGate,
    /// DownwardExpander, Gain, Limiter, and real-time metrics).
    pub fn process_post_effects(
        &mut self,
        raw_input: &[f32],
        audio: &mut [f32],
        pre_gate_red_db: f32,
    ) {
        let total = audio.len().min(raw_input.len());
        if total == 0 {
            return;
        }

        let mut sum_sq_in = 0.0f32;
        for &s in &raw_input[..total] {
            sum_sq_in += s * s;
        }
        let in_rms = (sum_sq_in / total as f32).sqrt();
        let spectrum_bands = self.spectrum.process_block(&raw_input[..total]);

        let gain_db = f32::from_bits(self.gain_db.load(Ordering::Relaxed));
        let gain_target = if self.mute.load(Ordering::Relaxed) {
            0.0
        } else {
            (gain_db * LN10_OVER_20).exp()
        };
        smooth_toward(
            &mut self.gain_current,
            gain_target,
            total,
            GAIN_SMOOTH_SECONDS,
        );
        let gain = self.gain_current;

        if self.bypass.load(Ordering::Relaxed) {
            let mut sum_sq_out = 0.0f32;
            for (dst, &src) in audio[..total].iter_mut().zip(raw_input[..total].iter()) {
                let out = soft_limit(src * gain);
                *dst = out;
                sum_sq_out += out * out;
            }
            self.last_metrics = DspMetrics {
                input_rms: in_rms,
                output_rms: (sum_sq_out / total as f32).sqrt(),
                gate_reduction_db: 0.0,
                comp_reduction_db: 0.0,
                spectrum: spectrum_bands,
            };
            return;
        }

        let mut max_gate_red = pre_gate_red_db;
        let mut max_comp_red = 0.0f32;

        if let (Some(eq_l), Some(eq_m), Some(eq_h)) = (
            self.eq_low.as_mut(),
            self.eq_mid.as_mut(),
            self.eq_high.as_mut(),
        ) {
            for s in audio[..total].iter_mut() {
                *s = eq_h.process(eq_m.process(eq_l.process(*s)));
            }
        }

        if let Some(comp) = self.compressor.as_mut() {
            for s in audio[..total].iter_mut() {
                let (compressed, red_db) = comp.process_sample(*s);
                *s = compressed;
                if red_db > max_comp_red {
                    max_comp_red = red_db;
                }
            }
        }

        if let Some(robot) = self.robotizer.as_mut() {
            for s in audio[..total].iter_mut() {
                *s = robot.process_sample(*s, SAMPLE_RATE);
            }
        }
        if let Some(ring) = self.ring_mod.as_mut() {
            for s in audio[..total].iter_mut() {
                *s = ring.process_sample(*s, SAMPLE_RATE);
            }
        }
        if let Some(dist) = self.distortion.as_mut() {
            for s in audio[..total].iter_mut() {
                *s = dist.process_sample(*s);
            }
        }
        if let Some(chorus) = self.chorus.as_mut() {
            for s in audio[..total].iter_mut() {
                *s = chorus.process_sample(*s, SAMPLE_RATE);
            }
        }
        if let Some(reverb) = self.reverb.as_mut() {
            for s in audio[..total].iter_mut() {
                *s = reverb.process_sample(*s);
            }
        }

        if self.gate.is_some() {
            let mut pos = 0;
            while pos < total {
                let len = (total - pos).min(MAX_CHUNK);
                self.pitch_out[..len].copy_from_slice(&audio[pos..pos + len]);
                let mut pitch_out = std::mem::take(&mut self.pitch_out);
                self.apply_gate(&mut pitch_out[..len], gain, &mut audio[pos..pos + len]);
                self.pitch_out = pitch_out;
                pos += len;
            }
        } else {
            for dst in audio[..total].iter_mut() {
                *dst *= gain;
            }
        }

        if self.noise_enabled.load(Ordering::Relaxed) {
            for s in audio[..total].iter_mut() {
                let (cleaned, red_db) = self.noise_expander.process_sample(*s);
                *s = cleaned;
                if red_db > max_gate_red {
                    max_gate_red = red_db;
                }
            }
        }

        let mut sum_sq_out = 0.0f32;
        for dst in audio[..total].iter_mut() {
            *dst = soft_limit(*dst);
            sum_sq_out += *dst * *dst;
        }
        let out_rms = (sum_sq_out / total as f32).sqrt();

        self.last_metrics = DspMetrics {
            input_rms: in_rms,
            output_rms: out_rms,
            gate_reduction_db: max_gate_red,
            comp_reduction_db: max_comp_red,
            spectrum: spectrum_bands,
        };
    }

    fn apply_gate(&mut self, samples: &mut [f32], gain: f32, output: &mut [f32]) {
        let gate = self.gate.as_ref().expect("gate missing");
        let enabled = gate.enabled.load(Ordering::Relaxed);
        let available = gate.available.load(Ordering::Relaxed);
        if !enabled || !available {
            self.gate_gain = 1.0;
            for (dst, src) in output.iter_mut().zip(samples.iter()) {
                *dst = *src * gain;
            }
            return;
        }
        let target = gate.target.load(Ordering::Relaxed);
        let target_gain = if target { 1.0 } else { 0.0 };
        let coeff = if target_gain > self.gate_gain {
            self.gate_attack
        } else {
            self.gate_release
        };

        let lookahead_ms = self.speaker_lookahead_ms.load(Ordering::Relaxed).min(300);
        let delay_len = (lookahead_ms as usize * SAMPLE_RATE as usize / 1000).max(1);

        for (index, sample) in samples.iter_mut().enumerate() {
            let current = *sample;
            let read = self.gate_pos % delay_len;
            let delayed = self.gate_delay[read];
            self.gate_delay[read] = current;
            self.gate_pos = (read + 1) % delay_len;
            self.gate_gain += (target_gain - self.gate_gain) * coeff;
            output[index] = delayed * gain * self.gate_gain;
        }
    }
}

