use std::sync::atomic::{AtomicBool, AtomicU32};
use std::sync::Arc;
use std::time::Duration;

use pipewire as pw;
use rtrb::{Consumer, Producer};

use mvx_core::{Preset, SharedState};

use crate::dsp::DspChain;

pub const SAMPLE_RATE: u32 = 48_000;
pub const CHANNELS: u32 = 2;
pub const RING_CAPACITY: usize = 16_384;
pub const TICK: Duration = Duration::from_millis(200);

#[derive(Clone, Debug)]
pub struct NodeMeta {
    pub id: u32,
    pub name: String,
    pub description: String,
    pub media_class: String,
}

#[derive(Clone, Debug)]
pub struct PortMeta {
    pub id: u32,
    pub node_id: u32,
    pub name: String,
    pub direction: String,
    pub channel: Option<String>,
}

pub struct Capture {
    pub _listener: pw::stream::StreamListener<CaptureData>,
    pub _stream: pw::stream::StreamRc,
}

pub struct Playback {
    pub _listener: pw::stream::StreamListener<PlaybackData>,
    pub _stream: pw::stream::StreamRc,
    pub node_id: u32,
}

pub struct CaptureData {
    pub producer: Producer<f32>,
    pub monitor_producer: Option<Producer<f32>>,
    pub monitor_enabled: Arc<AtomicBool>,
    pub monitor_gain: Arc<AtomicU32>,
    pub channels: usize,
    pub dsp: DspChain,
    pub mono: Vec<f32>,
    pub pre_neural: Vec<f32>,
    pub processed: Vec<f32>,
    pub neural_primed: bool,
    pub speaker: Option<Producer<f32>>,
    pub neural_vc_in: Option<Producer<f32>>,
    pub neural_vc_out: Option<Consumer<f32>>,
    pub shared: Arc<SharedState>,
    pub loop_state: Arc<AtomicU32>,
    pub loop_buffer: Vec<f32>,
    pub loop_pos: usize,
    pub filter_consumer: Consumer<Preset>,
    pub sounds: Arc<Vec<mvx_core::LoadedSound>>,
    pub active_sound_index: Arc<std::sync::atomic::AtomicI32>,
    pub active_sound_cursor: Arc<std::sync::atomic::AtomicUsize>,
}

pub struct PlaybackData {
    pub consumer: Consumer<f32>,
    pub channels: usize,
    pub quantum: usize,
    pub primed: bool,
    pub shared: Arc<SharedState>,
}

