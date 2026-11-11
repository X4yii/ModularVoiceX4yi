use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use deep_filter_rt::tract::DfTract;
use ndarray::Array2;

use crate::dsp::utils::SAMPLE_RATE;

pub const DF_HOP_SIZE: usize = 480;

/// DeepFilterNet3 real-time speech enhancement engine.
/// Runs full deep-filtering neural network on CPU with embedded weights.
pub struct DeepFilterReducer {
    df: DfTract,
    input_buf: [f32; DF_HOP_SIZE],
    input_pos: usize,
    queue: Vec<f32>,
    queue_read: usize,
    queue_write: usize,
    queue_len: usize,
    noisy_view: Array2<f32>,
    enh_view: Array2<f32>,
    strength: Arc<AtomicU32>,
    last_strength_bits: u32,
    pub delay_samples: usize,
    pub last_lsnr: f32,
}

impl DeepFilterReducer {
    pub fn new(strength: f32, control: Arc<AtomicU32>) -> Self {
        let mut df = DfTract::default();
        let delay_samples = df.delay();
        let queue_capacity = delay_samples + DF_HOP_SIZE * 4;
        let queue = vec![0.0f32; queue_capacity];

        // Pre-fill queue with delay silence to maintain 1:1 steady-state stream
        let queue_len = delay_samples;
        let queue_write = delay_samples % queue_capacity;

        let clamped = strength.clamp(0.0, 1.0);
        df.set_atten_lim(15.0 + 85.0 * clamped);
        let strength_bits = clamped.to_bits();
        control.store(strength_bits, Ordering::Relaxed);

        Self {
            df,
            input_buf: [0.0f32; DF_HOP_SIZE],
            input_pos: 0,
            queue,
            queue_read: 0,
            queue_write,
            queue_len,
            noisy_view: Array2::<f32>::zeros((1, DF_HOP_SIZE)),
            enh_view: Array2::<f32>::zeros((1, DF_HOP_SIZE)),
            strength: control,
            last_strength_bits: strength_bits,
            delay_samples,
            last_lsnr: 0.0,
        }
    }

    pub fn delay_ms(&self) -> f32 {
        self.delay_samples as f32 * 1000.0 / SAMPLE_RATE
    }

    pub fn process_in_place(&mut self, samples: &mut [f32]) {
        let strength_bits = self.strength.load(Ordering::Relaxed);
        if strength_bits != self.last_strength_bits {
            self.last_strength_bits = strength_bits;
            let strength = f32::from_bits(strength_bits).clamp(0.0, 1.0);
            let max_atten_db = 15.0 + 85.0 * strength;
            self.df.set_atten_lim(max_atten_db);
        }

        for sample in samples.iter_mut() {
            let in_sample = *sample;
            *sample = self.pop();
            self.input_buf[self.input_pos] = in_sample;
            self.input_pos += 1;

            if self.input_pos == DF_HOP_SIZE {
                self.input_pos = 0;
                if let Some(noisy_slice) = self.noisy_view.as_slice_memory_order_mut() {
                    noisy_slice.copy_from_slice(&self.input_buf);
                }

                if let Ok(lsnr) = self
                    .df
                    .process(self.noisy_view.view(), self.enh_view.view_mut())
                {
                    self.last_lsnr = lsnr;
                    if let Some(enh_slice) = self.enh_view.as_slice_memory_order() {
                        self.input_buf.copy_from_slice(enh_slice);
                    }
                }
                for idx in 0..DF_HOP_SIZE {
                    self.push(self.input_buf[idx]);
                }
            }
        }
    }

    fn push(&mut self, sample: f32) {
        if self.queue_len == self.queue.len() {
            return;
        }
        self.queue[self.queue_write] = sample;
        self.queue_write = (self.queue_write + 1) % self.queue.len();
        self.queue_len += 1;
    }

    fn pop(&mut self) -> f32 {
        if self.queue_len == 0 {
            return 0.0;
        }
        let sample = self.queue[self.queue_read];
        self.queue_read = (self.queue_read + 1) % self.queue.len();
        self.queue_len -= 1;
        sample
    }
}

