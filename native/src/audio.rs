use rodio::buffer::SamplesBuffer;
use rodio::{OutputStream, OutputStreamHandle, Sink};

const SAMPLE_RATE: u32 = 44100;

pub struct AudioEngine {
    _stream: Option<OutputStream>,
    handle: Option<OutputStreamHandle>,
    pub muted: bool,
    rng_state: u32,
}

impl AudioEngine {
    pub fn new() -> Self {
        let (stream, handle) = match OutputStream::try_default() {
            Ok((s, h)) => (Some(s), Some(h)),
            Err(_) => (None, None),
        };
        Self {
            _stream: stream,
            handle,
            muted: false,
            rng_state: 0x1234_5678,
        }
    }

    fn next_noise(&mut self) -> f32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        ((x as f32) / (u32::MAX as f32)) * 2.0 - 1.0
    }

    fn play_samples(&self, samples: Vec<f32>) {
        if self.muted {
            return;
        }
        let Some(handle) = &self.handle else { return };
        if let Ok(sink) = Sink::try_new(handle) {
            sink.append(SamplesBuffer::new(1, SAMPLE_RATE, samples));
            sink.detach();
        }
    }

    pub fn play_whoosh(&mut self, fast: bool) {
        let dur = 0.11;
        let len = (SAMPLE_RATE as f32 * dur) as usize;
        let mut out = Vec::with_capacity(len);
        let mut lp = 0.0f32;
        let alpha = if fast { 0.24 } else { 0.14 };
        for i in 0..len {
            let t = i as f32 / len as f32;
            let env = (t * 4.0).min(1.0) * (1.0 - t).powf(1.8) * 0.14;
            let n = self.next_noise();
            lp += alpha * (n - lp);
            out.push(lp * env);
        }
        self.play_samples(out);
    }

    pub fn play_hit(&mut self, heavy: bool, counter: bool, combo: u32) {
        let dur = if heavy || counter { 0.22 } else { 0.11 };
        let len = (SAMPLE_RATE as f32 * dur) as usize;
        let mut out = Vec::with_capacity(len);
        let combo_mult = 1.0 + (combo.saturating_sub(1).min(6) as f32) * 0.055;
        let start_f = if counter { 260.0 } else if heavy { 170.0 } else { 140.0 } * combo_mult;
        let end_f = if heavy { 38.0 } else { 52.0 };
        let mut phase = 0.0f32;
        let mut sting_phase = 0.0f32;
        let mut lp = 0.0f32;

        for i in 0..len {
            let t = i as f32 / len as f32;
            let freq = start_f * (end_f / start_f).powf(t);
            phase += 2.0 * std::f32::consts::PI * freq / SAMPLE_RATE as f32;
            let env = (1.0 - t).powf(2.1);

            let n = self.next_noise();
            lp += 0.28 * (n - lp);
            let mut s = phase.sin() * (if heavy || counter { 0.42 } else { 0.24 }) * env
                + lp * (if heavy || counter { 0.34 } else { 0.18 }) * env;

            if counter {
                let sf = 880.0 * (0.5_f32).powf(t);
                sting_phase += 2.0 * std::f32::consts::PI * sf / SAMPLE_RATE as f32;
                s += sting_phase.sin() * 0.14 * (1.0 - t).powf(2.5);
            }
            out.push(s.clamp(-0.9, 0.9));
        }
        self.play_samples(out);
    }

    pub fn play_block(&mut self) {
        let dur = 0.085;
        let len = (SAMPLE_RATE as f32 * dur) as usize;
        let mut out = Vec::with_capacity(len);
        let mut phase = 0.0f32;
        for i in 0..len {
            let t = i as f32 / len as f32;
            let freq = 115.0 * (0.48_f32).powf(t);
            phase += 2.0 * std::f32::consts::PI * freq / SAMPLE_RATE as f32;
            out.push(phase.sin() * 0.24 * (1.0 - t).powf(2.0));
        }
        self.play_samples(out);
    }

    pub fn play_guard_crush(&mut self) {
        let dur = 0.30;
        let len = (SAMPLE_RATE as f32 * dur) as usize;
        let mut out = Vec::with_capacity(len);
        let mut phase = 0.0f32;
        for i in 0..len {
            let t = i as f32 / len as f32;
            let freq = 320.0 * (0.18_f32).powf(t);
            phase += 2.0 * std::f32::consts::PI * freq / SAMPLE_RATE as f32;
            let env = (1.0 - t).powf(1.8);
            let crack = self.next_noise() * 0.36 * env;
            out.push((phase.sin() * 0.26 * env + crack).clamp(-0.9, 0.9));
        }
        self.play_samples(out);
    }

    pub fn play_bell(&mut self, rings: u32) {
        let ring_gap = 0.22;
        let total = ring_gap * (rings.saturating_sub(1) as f32) + 0.78;
        let len = (SAMPLE_RATE as f32 * total) as usize;
        let mut out = vec![0.0f32; len];
        let freqs = [820.0f32, 1640.0, 2480.0, 3190.0];

        for r in 0..rings {
            let start_idx = (r as f32 * ring_gap * SAMPLE_RATE as f32) as usize;
            let ring_len = (0.76 * SAMPLE_RATE as f32) as usize;
            for i in 0..ring_len {
                if start_idx + i >= len {
                    break;
                }
                let t = i as f32 / SAMPLE_RATE as f32;
                let env = (-t * 5.2).exp();
                let mut sum = 0.0;
                for (k, f) in freqs.iter().enumerate() {
                    sum += (2.0 * std::f32::consts::PI * f * t).sin() * (0.18 / (k + 1) as f32);
                }
                out[start_idx + i] = (out[start_idx + i] + sum * env).clamp(-0.9, 0.9);
            }
        }
        self.play_samples(out);
    }

    pub fn play_jet_engine(&mut self) {
        let dur = 1.45;
        let len = (SAMPLE_RATE as f32 * dur) as usize;
        let mut out = Vec::with_capacity(len);
        let mut phase = 0.0f32;
        let mut lp = 0.0f32;
        for i in 0..len {
            let t = i as f32 / len as f32;
            let freq = if t < 0.35 {
                190.0 + (t / 0.35) * 730.0
            } else {
                920.0 - ((t - 0.35) / 0.65) * 180.0
            };
            phase += 2.0 * std::f32::consts::PI * freq / SAMPLE_RATE as f32;
            let env = (t * 6.0).min(1.0) * (1.0 - t).powf(1.2);
            let n = self.next_noise();
            lp += 0.22 * (n - lp);
            let s = (phase.sin() * 0.13 + lp * 0.20) * env;
            out.push(s.clamp(-0.85, 0.85));
        }
        self.play_samples(out);
    }

    pub fn play_down(&mut self) {
        let dur = 0.45;
        let len = (SAMPLE_RATE as f32 * dur) as usize;
        let mut out = Vec::with_capacity(len);
        let mut phase = 0.0f32;
        for i in 0..len {
            let t = i as f32 / len as f32;
            let freq = 150.0 * (0.22_f32).powf(t);
            phase += 2.0 * std::f32::consts::PI * freq / SAMPLE_RATE as f32;
            out.push(phase.sin() * 0.34 * (1.0 - t).powf(1.7));
        }
        self.play_samples(out);
    }

    pub fn play_crowd_roar(&mut self, intensity: f32) {
        let dur = 0.72 * intensity;
        let len = (SAMPLE_RATE as f32 * dur) as usize;
        let mut out = Vec::with_capacity(len);
        let mut lp = 0.0f32;
        for i in 0..len {
            let t = i as f32 / len as f32;
            let env = (t * 7.0).min(1.0) * (1.0 - t).powf(1.6) * (0.14 * intensity).min(0.22);
            let n = self.next_noise();
            lp += 0.15 * (n - lp);
            out.push(lp * env);
        }
        self.play_samples(out);
    }

    pub fn play_cancel(&mut self) {
        let dur = 0.055;
        let len = (SAMPLE_RATE as f32 * dur) as usize;
        let mut out = Vec::with_capacity(len);
        let mut phase = 0.0f32;
        for i in 0..len {
            let t = i as f32 / len as f32;
            let freq = 660.0 + t * 460.0;
            phase += 2.0 * std::f32::consts::PI * freq / SAMPLE_RATE as f32;
            out.push(phase.sin() * 0.10 * (1.0 - t));
        }
        self.play_samples(out);
    }

    pub fn play_step(&mut self, is_back: bool) {
        let dur = 0.045;
        let len = (SAMPLE_RATE as f32 * dur) as usize;
        let mut out = Vec::with_capacity(len);
        let mut lp = 0.0f32;
        let alpha = if is_back { 0.22 } else { 0.15 };
        for i in 0..len {
            let t = i as f32 / len as f32;
            let n = self.next_noise();
            lp += alpha * (n - lp);
            out.push(lp * 0.06 * (1.0 - t).powf(1.5));
        }
        self.play_samples(out);
    }
}
