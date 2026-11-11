const CHORUS_MAX_DELAY: usize = 2400;

pub struct Chorus {
    buffer: Vec<f32>,
    write_pos: usize,
    lfo_phase: f32,
    rate_hz: f32,
    depth_samples: f32,
    mix: f32,
}

impl Chorus {
    pub fn new(rate_hz: f32, depth_ms: f32, mix: f32, sample_rate: f32) -> Self {
        let depth_samples = (depth_ms * 0.001 * sample_rate).min(CHORUS_MAX_DELAY as f32 / 2.0);
        Self {
            buffer: vec![0.0; CHORUS_MAX_DELAY],
            write_pos: 0,
            lfo_phase: 0.0,
            rate_hz,
            depth_samples,
            mix: mix.clamp(0.0, 1.0),
        }
    }

    #[inline(always)]
    pub fn process_sample(&mut self, sample: f32, sample_rate: f32) -> f32 {
        if self.mix < 0.01 {
            return sample;
        }
        self.buffer[self.write_pos] = sample;

        let lfo = (self.lfo_phase * 2.0 * std::f32::consts::PI).sin();
        self.lfo_phase += self.rate_hz / sample_rate;
        if self.lfo_phase >= 1.0 {
            self.lfo_phase -= 1.0;
        }

        let base_delay = self.depth_samples * 1.5;
        let mod_delay = base_delay + self.depth_samples * 0.5 * lfo;
        let read_f = (self.write_pos as f32 + CHORUS_MAX_DELAY as f32 - mod_delay)
            % (CHORUS_MAX_DELAY as f32);
        let i0 = read_f.floor() as usize % CHORUS_MAX_DELAY;
        let i1 = (i0 + 1) % CHORUS_MAX_DELAY;
        let frac = read_f - read_f.floor();

        let delayed = self.buffer[i0] + frac * (self.buffer[i1] - self.buffer[i0]);
        self.write_pos = (self.write_pos + 1) % CHORUS_MAX_DELAY;

        sample * (1.0 - self.mix * 0.5) + delayed * (self.mix * 0.7)
    }
}

pub struct Robotizer {
    frequency_hz: f32,
    phase: f32,
    mix: f32,
}

impl Robotizer {
    pub fn new(frequency_hz: f32, mix: f32) -> Self {
        Self {
            frequency_hz,
            phase: 0.0,
            mix: mix.clamp(0.0, 1.0),
        }
    }

    #[inline(always)]
    pub fn process_sample(&mut self, sample: f32, sample_rate: f32) -> f32 {
        if self.mix < 0.01 {
            return sample;
        }
        let carrier = if self.phase < 0.5 {
            4.0 * self.phase - 1.0
        } else {
            3.0 - 4.0 * self.phase
        };

        self.phase += self.frequency_hz / sample_rate;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }

        let wet = sample.abs() * carrier;
        sample * (1.0 - self.mix) + wet * self.mix
    }
}

pub struct RingMod {
    frequency_hz: f32,
    phase: f32,
    mix: f32,
}

impl RingMod {
    pub fn new(frequency_hz: f32, mix: f32) -> Self {
        Self {
            frequency_hz,
            phase: 0.0,
            mix: mix.clamp(0.0, 1.0),
        }
    }

    #[inline(always)]
    pub fn process_sample(&mut self, sample: f32, sample_rate: f32) -> f32 {
        if self.mix < 0.01 {
            return sample;
        }
        let carrier = (self.phase * 2.0 * std::f32::consts::PI).sin();
        self.phase += self.frequency_hz / sample_rate;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }

        let wet = sample * carrier;
        sample * (1.0 - self.mix) + wet * self.mix
    }
}

pub struct Distortion {
    drive: f32,
    crush_bits: u32,
    mix: f32,
}

impl Distortion {
    pub fn new(drive: f32, crush_bits: u32, mix: f32) -> Self {
        Self {
            drive: drive.clamp(1.0, 30.0),
            crush_bits: crush_bits.min(16),
            mix: mix.clamp(0.0, 1.0),
        }
    }

    #[inline(always)]
    pub fn process_sample(&mut self, sample: f32) -> f32 {
        if self.mix < 0.01 {
            return sample;
        }
        let x = sample * self.drive;
        let mut wet = (x / (1.0 + x.abs())).clamp(-1.0, 1.0);

        if self.crush_bits > 0 && self.crush_bits <= 16 {
            let levels = (1u32 << (self.crush_bits - 1)) as f32;
            wet = (wet * levels).round() / levels;
        }

        sample * (1.0 - self.mix) + wet * self.mix
    }
}

struct CombFilter {
    buffer: Vec<f32>,
    pos: usize,
    filter_store: f32,
    feedback: f32,
    damp: f32,
}

impl CombFilter {
    fn new(size: usize, feedback: f32, damp: f32) -> Self {
        Self {
            buffer: vec![0.0; size],
            pos: 0,
            filter_store: 0.0,
            feedback,
            damp,
        }
    }

    #[inline(always)]
    fn process(&mut self, input: f32) -> f32 {
        let output = self.buffer[self.pos];
        self.filter_store = output * (1.0 - self.damp) + self.filter_store * self.damp;
        self.buffer[self.pos] = input + self.filter_store * self.feedback;
        self.pos = (self.pos + 1) % self.buffer.len();
        output
    }
}

struct AllpassFilter {
    buffer: Vec<f32>,
    pos: usize,
    feedback: f32,
}

impl AllpassFilter {
    fn new(size: usize, feedback: f32) -> Self {
        Self {
            buffer: vec![0.0; size],
            pos: 0,
            feedback,
        }
    }

    #[inline(always)]
    fn process(&mut self, input: f32) -> f32 {
        let buf_out = self.buffer[self.pos];
        let output = -input + buf_out;
        self.buffer[self.pos] = input + (buf_out * self.feedback);
        self.pos = (self.pos + 1) % self.buffer.len();
        output
    }
}

pub struct Reverb {
    combs: [CombFilter; 4],
    allpasses: [AllpassFilter; 2],
    mix: f32,
}

impl Reverb {
    pub fn new(room_size: f32, damping: f32, mix: f32) -> Self {
        let feedback = (room_size.clamp(0.0, 1.0) * 0.28 + 0.7).min(0.98);
        let damp = damping.clamp(0.0, 1.0) * 0.4;
        let combs = [
            CombFilter::new(1116, feedback, damp),
            CombFilter::new(1188, feedback, damp),
            CombFilter::new(1277, feedback, damp),
            CombFilter::new(1356, feedback, damp),
        ];
        let allpasses = [AllpassFilter::new(225, 0.5), AllpassFilter::new(556, 0.5)];
        Self {
            combs,
            allpasses,
            mix: mix.clamp(0.0, 1.0),
        }
    }

    #[inline(always)]
    pub fn process_sample(&mut self, sample: f32) -> f32 {
        if self.mix < 0.01 {
            return sample;
        }
        let mut out = 0.0f32;
        for comb in &mut self.combs {
            out += comb.process(sample);
        }
        for allpass in &mut self.allpasses {
            out = allpass.process(out);
        }
        sample * (1.0 - self.mix * 0.5) + out * (self.mix * 0.25)
    }
}

pub struct Humanizer {
    depth_semitones: f32,
    rate_hz: f32,
    phase: f32,
}

impl Humanizer {
    pub fn new(depth_cents: f32, rate_hz: f32) -> Self {
        Self {
            depth_semitones: depth_cents * 0.01,
            rate_hz,
            phase: 0.0,
        }
    }

    #[inline(always)]
    pub fn get_pitch_offset(&mut self, frames: usize, sample_rate: f32) -> f32 {
        if self.depth_semitones < 0.001 {
            return 0.0;
        }
        let offset = (self.phase * 2.0 * std::f32::consts::PI).sin() * self.depth_semitones;
        self.phase += (self.rate_hz * frames as f32) / sample_rate;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        offset
    }
}

