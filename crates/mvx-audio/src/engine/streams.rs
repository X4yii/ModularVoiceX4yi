use std::sync::atomic::Ordering;

use anyhow::{anyhow, Context as AnyhowContext, Result};
use pipewire as pw;
use pw::properties::properties;
use pw::spa;
use pw::spa::param::audio::AudioInfoRaw;
use pw::spa::param::format::{MediaSubtype, MediaType};
use pw::spa::param::format_utils;
use pw::spa::pod::Pod;
use rtrb::{Consumer, Producer};
use tracing::debug;

use mvx_core::Preset;

use crate::dsp::{DspChain, DspParams};
use crate::engine::server::Engine;
use crate::engine::types::{
    Capture, CaptureData, Playback, PlaybackData, CHANNELS, RING_CAPACITY, SAMPLE_RATE,
};

pub fn connect_audio_stream(
    stream: &pw::stream::StreamRc,
    direction: spa::utils::Direction,
    target: Option<u32>,
    flags: pw::stream::StreamFlags,
) -> Result<()> {
    let mut audio_info = AudioInfoRaw::new();
    audio_info.set_format(spa::param::audio::AudioFormat::F32LE);
    audio_info.set_rate(SAMPLE_RATE);
    audio_info.set_channels(CHANNELS);
    let mut position = [0; spa::param::audio::MAX_CHANNELS];
    position[0] = pw::spa::sys::SPA_AUDIO_CHANNEL_FL;
    position[1] = pw::spa::sys::SPA_AUDIO_CHANNEL_FR;
    audio_info.set_position(position);

    let values: Vec<u8> = spa::pod::serialize::PodSerializer::serialize(
        std::io::Cursor::new(Vec::new()),
        &spa::pod::Value::Object(spa::pod::Object {
            type_: pw::spa::sys::SPA_TYPE_OBJECT_Format,
            id: pw::spa::sys::SPA_PARAM_EnumFormat,
            properties: audio_info.into(),
        }),
    )
    .map_err(|e| anyhow!("serializando formato de audio: {e}"))?
    .0
    .into_inner();
    let mut params = [Pod::from_bytes(&values).expect("POD generado inválido")];
    stream
        .connect(direction, target, flags, &mut params)
        .context("no se pudo conectar el stream de audio")?;
    Ok(())
}

impl Engine {
    pub(crate) fn capture_props(&self) -> pw::properties::PropertiesBox {
        let mut props = properties! {
            *pw::keys::MEDIA_TYPE => "Audio",
            *pw::keys::MEDIA_CATEGORY => "Capture",
            *pw::keys::MEDIA_ROLE => "Communication",
            *pw::keys::NODE_NAME => "mvx.capture",
            *pw::keys::NODE_DESCRIPTION => "MVX Capture",
            *pw::keys::AUDIO_CHANNELS => "2",
            *pw::keys::NODE_LATENCY => format!("{}/{}", self.config.audio.quantum.max(1), SAMPLE_RATE),
        };
        if let Some(name) = &self.selected_input {
            props.insert(*pw::keys::TARGET_OBJECT, name.as_str());
        }
        props
    }

    pub(crate) fn create_capture(
        &self,
        producer: Producer<f32>,
        monitor_producer: Option<Producer<f32>>,
        speaker: Option<Producer<f32>>,
        neural_vc_in: Option<Producer<f32>>,
        neural_vc_out: Option<Consumer<f32>>,
    ) -> Result<(Capture, Producer<Preset>)> {
        let stream =
            pw::stream::StreamRc::new(self.core.clone(), "mvx-capture", self.capture_props())
                .context("no se pudo crear el stream de captura")?;

        let lock = self.active_preset.speaker_lock();
        let dsp = DspChain::new(DspParams {
            pitch_semitones: self.active_preset.pitch_semitones,
            formant_semitones: self.active_preset.formant_semitones,
            quality: self.active_preset.quality,
            noise_reduction: self.active_preset.noise_reduction(),
            speaker_gate: lock.as_ref().map(|_| self.shared.speaker_gate()),
            speaker_lookahead_ms: self.speaker_lookahead_ms.clone(),
            gain_db: self.gain.clone(),
            mute: self.mute.clone(),
            pitch_control: self.pitch_control.clone(),
            formant_control: self.formant_control.clone(),
            noise_strength: self.noise_strength.clone(),
            noise_enabled: self.noise_enabled.clone(),
            bypass: self.bypass.clone(),
            preset: Some(self.active_preset.clone()),
        })?;
        self.shared.set_dsp_latency(dsp.latency_ms());
        if lock.is_none() {
            self.shared.set_speaker_enabled(false, false);
            self.shared.set_speaker_status("desactivado");
        }

        let (filter_producer, filter_consumer) = rtrb::RingBuffer::new(8);

        let data = CaptureData {
            producer,
            monitor_producer,
            monitor_enabled: self.monitor_enabled.clone(),
            monitor_gain: self.monitor_gain.clone(),
            channels: CHANNELS as usize,
            dsp,
            filter_consumer,
            mono: vec![0.0; 8_192],
            pre_neural: vec![0.0; 8_192],
            processed: vec![0.0; 8_192],
            neural_primed: false,
            speaker,
            neural_vc_in,
            neural_vc_out,
            shared: self.shared.clone(),
            loop_state: self.loop_state.clone(),
            loop_buffer: Vec::with_capacity(8 * SAMPLE_RATE as usize),
            loop_pos: 0,
            sounds: self.sounds.clone(),
            active_sound_index: self.active_sound_index.clone(),
            active_sound_cursor: self.active_sound_cursor.clone(),
        };

        let listener = stream
            .add_local_listener_with_user_data(data)
            .state_changed(|_, data, _old, new| match new {
                pw::stream::StreamState::Streaming => {
                    data.shared.set_running(true);
                    data.shared.set_error(None);
                }
                pw::stream::StreamState::Error(msg) => {
                    data.shared.set_error(Some(format!("captura: {msg}")));
                }
                pw::stream::StreamState::Paused
                | pw::stream::StreamState::Unconnected
                | pw::stream::StreamState::Connecting => {
                    data.shared.set_running(false);
                }
            })
            .param_changed(|_, data, id, param| {
                let Some(param) = param else { return };
                if id != spa::param::ParamType::Format.as_raw() {
                    return;
                }
                let Ok((media_type, media_subtype)) = format_utils::parse_format(param) else {
                    return;
                };
                if media_type != MediaType::Audio || media_subtype != MediaSubtype::Raw {
                    return;
                }
                let mut info = AudioInfoRaw::new();
                if info.parse(param).is_ok() {
                    data.channels = info.channels().max(1) as usize;
                    debug!(
                        "capture format: {:?} {} Hz {} ch",
                        info.format(),
                        info.rate(),
                        info.channels()
                    );
                    data.shared.set_format(info.rate(), info.channels());
                }
            })
            .process(|stream, data| {
                let Some(mut buffer) = stream.dequeue_buffer() else {
                    data.shared.inc_xrun();
                    return;
                };
                let datas = buffer.datas_mut();
                let Some(data_buf) = datas.first_mut() else {
                    return;
                };
                let (offset, size) = {
                    let chunk = data_buf.chunk();
                    (chunk.offset() as usize, chunk.size() as usize)
                };
                let Some(slice) = data_buf.data() else { return };
                let channels = data.channels.max(1);
                let frame_bytes = std::mem::size_of::<f32>() * channels;
                if frame_bytes == 0 {
                    return;
                }
                let end = (offset + size).min(slice.len());
                if end <= offset {
                    return;
                }
                let frames = (end - offset) / frame_bytes;
                data.shared.inc_capture_block(frames);

                let loop_st = data.loop_state.load(Ordering::Relaxed);
                let mut peak = 0.0f32;
                let mut local_clips = 0u64;
                let mut done = 0usize;
                let capacity = data.mono.len();
                'chunks: while done < frames {
                    let chunk_frames = (frames - done).min(capacity);
                    for index in 0..chunk_frames {
                        let base = offset + (done + index) * frame_bytes;
                        let mut mono = 0.0f32;
                        for ch in 0..channels {
                            let start = base + ch * 4;
                            let sample = f32::from_le_bytes([
                                slice[start],
                                slice[start + 1],
                                slice[start + 2],
                                slice[start + 3],
                            ]);
                            mono += sample;
                        }
                        mono /= channels as f32;

                        if loop_st == 1 {
                            // Recording loop test audio
                            if data.loop_buffer.len() < 8 * SAMPLE_RATE as usize {
                                data.loop_buffer.push(mono);
                            } else {
                                data.loop_state.store(2, Ordering::Relaxed);
                                data.shared.mark_loop_playing_rt();
                            }
                        } else if loop_st == 2 && !data.loop_buffer.is_empty() {
                            // Playing loop test audio cyclically
                            mono = data.loop_buffer[data.loop_pos % data.loop_buffer.len()];
                            data.loop_pos = (data.loop_pos + 1) % data.loop_buffer.len();
                        }

                        let abs = mono.abs();
                        peak = peak.max(abs);
                        if abs >= 0.999 {
                            local_clips += 1;
                        }
                        data.mono[index] = mono;
                        if let Some(speaker) = data.speaker.as_mut() {
                            let _ = speaker.push(mono);
                        }
                    }

                    if let Ok(new_preset) = data.filter_consumer.pop() {
                        data.dsp.update_preset_filters(&new_preset);
                    }

                    if let (Some(neural_vc_in), Some(neural_vc_out)) =
                        (data.neural_vc_in.as_mut(), data.neural_vc_out.as_mut())
                    {
                        // Stage 1: Pre-DSP (HPF + NoiseGate + DeepFilterNet3 + Signalsmith pitch/formant)
                        let pre_gate_red = data.dsp.process_pre_neural(
                            &data.mono[..chunk_frames],
                            &mut data.pre_neural[..chunk_frames],
                        );
                        for &s in &data.pre_neural[..chunk_frames] {
                            let _ = neural_vc_in.push(s);
                        }

                        // Stage 2: Overlap-Add Neural Tone Color Converter stream
                        let avail = neural_vc_out.slots();
                        let target_prefill = crate::neural_vc::VC_HOP_SAMPLES;
                        let max_prefill = target_prefill * 3;
                        if !data.neural_primed {
                            if avail >= target_prefill {
                                data.neural_primed = true;
                            } else {
                                data.processed[..chunk_frames]
                                    .copy_from_slice(&data.pre_neural[..chunk_frames]);
                            }
                        } else if avail > max_prefill {
                            let excess = avail.saturating_sub(target_prefill);
                            for _ in 0..excess {
                                let _ = neural_vc_out.pop();
                            }
                        }

                        if data.neural_primed {
                            for (dst, &fallback) in data.processed[..chunk_frames]
                                .iter_mut()
                                .zip(&data.pre_neural[..chunk_frames])
                            {
                                *dst = neural_vc_out.pop().unwrap_or(fallback);
                            }
                        }

                        // Stage 3: Post-DSP (3-band EQ + Compressor + Character FX + Expander + Limiter)
                        data.dsp.process_post_effects(
                            &data.mono[..chunk_frames],
                            &mut data.processed[..chunk_frames],
                            pre_gate_red,
                        );
                    } else {
                        data.dsp.process(
                            &data.mono[..chunk_frames],
                            &mut data.processed[..chunk_frames],
                        );
                    }

                    // Soundboard ducking and mixing
                    let sound_idx = data.active_sound_index.load(Ordering::Relaxed);
                    if sound_idx >= 0 && (sound_idx as usize) < data.sounds.len() {
                        let sound = &data.sounds[sound_idx as usize];
                        for frame in 0..chunk_frames {
                            let cursor = data.active_sound_cursor.fetch_add(1, Ordering::Relaxed);
                            if cursor < sound.samples.len() {
                                let s = sound.samples[cursor];
                                data.processed[frame] = data.processed[frame] * 0.3 + s;
                            } else {
                                data.active_sound_index.store(-1, Ordering::Relaxed);
                                data.shared.mark_sound_finished_rt();
                                break;
                            }
                        }
                    }

                    let metrics = data.dsp.last_metrics();
                    data.shared.set_rms(metrics.input_rms, metrics.output_rms);
                    data.shared.set_dynamics_reduction(
                        metrics.gate_reduction_db,
                        metrics.comp_reduction_db,
                    );
                    data.shared.set_spectrum(&metrics.spectrum);

                    let mon_on = data.monitor_enabled.load(Ordering::Relaxed);
                    let mon_gain = f32::from_bits(data.monitor_gain.load(Ordering::Relaxed));

                    let mut out_peak = 0.0f32;
                    for sample in &data.processed[..chunk_frames] {
                        let abs = sample.abs();
                        if abs > out_peak {
                            out_peak = abs;
                        }
                        if data.producer.push(*sample).is_err() {
                            data.shared.inc_overflow();
                            break 'chunks;
                        }
                        if mon_on {
                            if let Some(mon_prod) = data.monitor_producer.as_mut() {
                                let _ = mon_prod.push(*sample * mon_gain);
                            }
                        }
                    }
                    data.shared.set_output_peak(out_peak);
                    done += chunk_frames;
                }
                if local_clips > 0 {
                    data.shared.add_input_clip(local_clips);
                }
                data.shared.set_peak(peak);
            })
            .register()
            .context("no se pudo registrar el listener de captura")?;

        connect_audio_stream(
            &stream,
            spa::utils::Direction::Input,
            None,
            pw::stream::StreamFlags::AUTOCONNECT
                | pw::stream::StreamFlags::MAP_BUFFERS
                | pw::stream::StreamFlags::RT_PROCESS,
        )?;

        Ok((
            Capture {
                _listener: listener,
                _stream: stream,
            },
            filter_producer,
        ))
    }

    pub(crate) fn create_monitor(&self, consumer: Consumer<f32>) -> Result<Playback> {
        let props = properties! {
            *pw::keys::MEDIA_TYPE => "Audio",
            *pw::keys::MEDIA_CATEGORY => "Playback",
            *pw::keys::MEDIA_ROLE => "Communication",
            *pw::keys::NODE_NAME => "mvx.monitor",
            *pw::keys::NODE_DESCRIPTION => "MVX Monitor (Sidetone)",
            *pw::keys::AUDIO_CHANNELS => "2",
            *pw::keys::NODE_LATENCY => format!("{}/{}", self.config.audio.quantum.max(1), SAMPLE_RATE),
        };

        let stream = pw::stream::StreamRc::new(self.core.clone(), "mvx-monitor", props)
            .context("no se pudo crear el stream de sidetone/monitor")?;
        let data = PlaybackData {
            consumer,
            channels: CHANNELS as usize,
            quantum: self.config.audio.quantum.max(1) as usize,
            primed: false,
            shared: self.shared.clone(),
        };

        let listener = stream
            .add_local_listener_with_user_data(data)
            .state_changed(|_, data, _old, new| {
                if let pw::stream::StreamState::Error(msg) = new {
                    data.shared.set_error(Some(format!("monitor: {msg}")));
                }
            })
            .process(|stream, data| {
                let Some(mut buffer) = stream.dequeue_buffer() else {
                    return;
                };
                let requested = buffer.requested() as usize;
                let datas = buffer.datas_mut();
                let Some(data_buf) = datas.first_mut() else {
                    return;
                };
                let channels = data.channels.max(1);
                let stride = std::mem::size_of::<f32>() * channels;
                let Some(slice) = data_buf.data() else { return };
                let max_frames = slice.len() / stride;
                if max_frames == 0 {
                    return;
                }
                let frames = if requested > 0 {
                    requested.min(max_frames)
                } else {
                    data.quantum.min(max_frames)
                };

                // Adaptive jitter buffer: target at least the requested block size
                // plus headroom to prevent underruns when the sink (e.g. Bluetooth)
                // runs at a larger quantum (e.g. 1024 frames) than capture (256 frames).
                let target = frames.max(data.quantum * 2);
                let max_prefill = (target * 3).min(RING_CAPACITY / 2);
                let slots = data.consumer.slots();

                if !data.primed {
                    if slots < target {
                        for b in slice.iter_mut() {
                            *b = 0;
                        }
                        let chunk = data_buf.chunk_mut();
                        *chunk.offset_mut() = 0;
                        *chunk.stride_mut() = stride as _;
                        *chunk.size_mut() = (stride * frames) as _;
                        return;
                    }
                    data.primed = true;
                } else if slots > max_prefill {
                    let excess = slots.saturating_sub(target);
                    for _ in 0..excess {
                        let _ = data.consumer.pop();
                    }
                }

                for frame in 0..frames {
                    let base = frame * stride;
                    let sample = data.consumer.pop().unwrap_or(0.0);
                    let bytes = sample.to_le_bytes();
                    for ch in 0..channels {
                        let start = base + ch * 4;
                        slice[start..start + 4].copy_from_slice(&bytes);
                    }
                }
                let chunk = data_buf.chunk_mut();
                *chunk.offset_mut() = 0;
                *chunk.stride_mut() = stride as _;
                *chunk.size_mut() = (stride * frames) as _;
            })
            .register()
            .context("no se pudo registrar el listener de monitor")?;

        connect_audio_stream(
            &stream,
            spa::utils::Direction::Output,
            None,
            pw::stream::StreamFlags::AUTOCONNECT
                | pw::stream::StreamFlags::MAP_BUFFERS
                | pw::stream::StreamFlags::RT_PROCESS,
        )?;

        let id = stream.node_id();
        Ok(Playback {
            _listener: listener,
            _stream: stream,
            node_id: id,
        })
    }

    pub(crate) fn create_playback(&self, consumer: Consumer<f32>) -> Result<Playback> {
        let props = properties! {
            *pw::keys::MEDIA_TYPE => "Audio",
            *pw::keys::MEDIA_CATEGORY => "Playback",
            *pw::keys::MEDIA_ROLE => "Communication",
            *pw::keys::NODE_NAME => "mvx.output",
            *pw::keys::NODE_DESCRIPTION => "MVX Output",
            *pw::keys::AUDIO_CHANNELS => "2",
            *pw::keys::NODE_LATENCY => format!("{}/{}", self.config.audio.quantum.max(1), SAMPLE_RATE),
            *pw::keys::TARGET_OBJECT => self.config.audio.virtual_source_name.as_str(),
        };

        let stream = pw::stream::StreamRc::new(self.core.clone(), "mvx-output", props)
            .context("no se pudo crear el stream de playback")?;
        let data = PlaybackData {
            consumer,
            channels: CHANNELS as usize,
            quantum: self.config.audio.quantum.max(1) as usize,
            primed: false,
            shared: self.shared.clone(),
        };

        let listener = stream
            .add_local_listener_with_user_data(data)
            .state_changed(|_, data, _old, new| match new {
                pw::stream::StreamState::Streaming => {
                    data.shared.set_error(None);
                }
                pw::stream::StreamState::Error(msg) => {
                    data.shared.set_error(Some(format!("playback: {msg}")));
                }
                _ => {}
            })
            .param_changed(|_, data, id, param| {
                let Some(param) = param else { return };
                if id != spa::param::ParamType::Format.as_raw() {
                    return;
                }
                let Ok((media_type, media_subtype)) = format_utils::parse_format(param) else {
                    return;
                };
                if media_type != MediaType::Audio || media_subtype != MediaSubtype::Raw {
                    return;
                }
                let mut info = AudioInfoRaw::new();
                if info.parse(param).is_ok() {
                    data.channels = info.channels().max(1) as usize;
                    debug!(
                        "playback format: {:?} {} Hz {} ch",
                        info.format(),
                        info.rate(),
                        info.channels()
                    );
                }
            })
            .process(|stream, data| {
                let Some(mut buffer) = stream.dequeue_buffer() else {
                    data.shared.inc_xrun();
                    return;
                };
                let requested = buffer.requested() as usize;
                let datas = buffer.datas_mut();
                let Some(data_buf) = datas.first_mut() else {
                    return;
                };
                let channels = data.channels.max(1);
                let stride = std::mem::size_of::<f32>() * channels;
                let Some(slice) = data_buf.data() else { return };
                let max_frames = slice.len() / stride;
                if max_frames == 0 {
                    return;
                };
                let frames = if requested > 0 {
                    requested.min(max_frames)
                } else {
                    data.quantum.min(max_frames)
                };

                // The capture side may fill the ring before the first playback
                // callback runs. Keep only a small, bounded pre-roll so the
                // bridge starts at low latency instead of inheriting the whole
                // ring as latency. The ring buffer stores mono frames.
                let target = frames.max(data.quantum * 2);
                let max_prefill = (target * 3).min(RING_CAPACITY / 2);
                let slots = data.consumer.slots();
                if !data.primed {
                    if slots < target {
                        data.shared.inc_playback_block(frames);
                        for b in slice.iter_mut() {
                            *b = 0;
                        }
                        let chunk = data_buf.chunk_mut();
                        *chunk.offset_mut() = 0;
                        *chunk.stride_mut() = stride as _;
                        *chunk.size_mut() = (stride * frames) as _;
                        return;
                    }
                    data.primed = true;
                } else if slots > max_prefill {
                    let excess = slots.saturating_sub(target);
                    for _ in 0..excess {
                        let _ = data.consumer.pop();
                    }
                }
                data.shared.inc_playback_block(frames);
                data.shared.set_ring_fill(data.consumer.slots());
                let mut underrun = false;
                let mut peak = 0.0f32;
                for frame in 0..frames {
                    let base = frame * stride;
                    let sample = match data.consumer.pop() {
                        Ok(v) => v,
                        Err(_) => {
                            underrun = true;
                            0.0
                        }
                    };
                    peak = peak.max(sample.abs());
                    let bytes = sample.to_le_bytes();
                    for ch in 0..channels {
                        let start = base + ch * 4;
                        slice[start..start + 4].copy_from_slice(&bytes);
                    }
                }
                if underrun {
                    data.shared.inc_underrun();
                }
                data.shared.set_output_peak(peak);
                let chunk = data_buf.chunk_mut();
                *chunk.offset_mut() = 0;
                *chunk.stride_mut() = stride as _;
                *chunk.size_mut() = (stride * frames) as _;
            })
            .register()
            .context("no se pudo registrar el listener de playback")?;

        connect_audio_stream(
            &stream,
            spa::utils::Direction::Output,
            None,
            pw::stream::StreamFlags::MAP_BUFFERS | pw::stream::StreamFlags::RT_PROCESS,
        )?;

        let node_id = stream.node_id();
        Ok(Playback {
            _listener: listener,
            _stream: stream,
            node_id,
        })
    }
}

