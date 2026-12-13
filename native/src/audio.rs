use rodio::buffer::SamplesBuffer;
use rodio::{OutputStream, OutputStreamHandle, Sink, Source};

const SAMPLE_RATE: u32 = 44100;

pub struct AudioEngine {
    _stream: Option<OutputStream>,
    handle: Option<OutputStreamHandle>,
    bgm_sink: Option<Sink>,
    bgm_tracks: [Vec<f32>; 3],
    current_bgm: usize,
    pub muted: bool,
    pub bgm_muted: bool,
    bgm_fighting: bool,
    rng_state: u32,
}

impl AudioEngine {
    pub fn new() -> Self {
        let (stream, handle) = match OutputStream::try_default() {
            Ok((s, h)) => (Some(s), Some(h)),
            Err(_) => (None, None),
        };
        let bgm_tracks = [
            Self::synth_stage_bgm(0),
            Self::synth_stage_bgm(1),
            Self::synth_stage_bgm(2),
        ];
        let bgm_sink = handle.as_ref().and_then(|h| {
            let sink = Sink::try_new(h).ok()?;
            sink.append(SamplesBuffer::new(1, SAMPLE_RATE, bgm_tracks[0].clone()).repeat_infinite());
            sink.set_volume(0.18);
            Some(sink)
        });
        Self {
            _stream: stream,
            handle,
            bgm_sink,
            bgm_tracks,
            current_bgm: 0,
            muted: false,
            bgm_muted: false,
            bgm_fighting: false,
            rng_state: 0x1234_5678,
        }
    }

    pub fn set_stage_bgm(&mut self, stage_idx: usize) {
        let idx = stage_idx % 3;
        if idx == self.current_bgm {
            return;
        }
        self.current_bgm = idx;
        if let Some(h) = &self.handle {
            if let Some(old) = self.bgm_sink.take() {
                old.stop();
            }
            if let Ok(sink) = Sink::try_new(h) {
                sink.append(SamplesBuffer::new(1, SAMPLE_RATE, self.bgm_tracks[idx].clone()).repeat_infinite());
                self.bgm_sink = Some(sink);
                self.refresh_bgm_volume();
            }
        }
    }

    pub fn set_bgm_muted(&mut self, muted: bool) {
        self.bgm_muted = muted;
        self.refresh_bgm_volume();
    }

    pub fn set_bgm_fighting(&mut self, fighting: bool) {
        if self.bgm_fighting != fighting {
            self.bgm_fighting = fighting;
            self.refresh_bgm_volume();
        }
    }

    fn refresh_bgm_volume(&self) {
        if let Some(sink) = &self.bgm_sink {
            if self.bgm_muted || self.muted {
                sink.set_volume(0.0);
            } else if self.bgm_fighting {
                sink.set_volume(0.36);
            } else {
                sink.set_volume(0.16);
            }
        }
    }

    /// Synthesizes 3 distinct full 8-bar anime boxing BGM loops (Korakuen Hall, Kamogawa Gym, Osaka Arena)!
    fn synth_stage_bgm(stage_idx: usize) -> Vec<f32> {
        let (bpm, bass_prog, lead_a, lead_b): (f32, [f32; 8], [Option<f32>; 32], [Option<f32>; 32]) = match stage_idx {
            // 1: Kamogawa Gym — groovy 136 BPM A-minor training/sparring montage
            1 => (
                136.0,
                [55.00, 65.41, 73.42, 65.41, 55.00, 73.42, 82.41, 73.42], // A1 C2 D2 C2 A1 D2 E2 D2
                [
                    Some(220.00), None, Some(261.63), None, Some(329.63), None, Some(293.66), None,
                    Some(261.63), None, Some(220.00), None, Some(196.00), None, Some(220.00), None,
                    Some(293.66), None, Some(329.63), None, Some(392.00), None, Some(329.63), None,
                    Some(293.66), None, Some(261.63), None, Some(220.00), None, None, None,
                ],
                [
                    Some(329.63), None, Some(392.00), None, Some(440.00), None, Some(392.00), Some(329.63),
                    Some(293.66), None, Some(329.63), None, Some(261.63), None, None, None,
                    Some(220.00), None, Some(261.63), None, Some(293.66), None, Some(329.63), None,
                    Some(392.00), None, Some(329.63), None, Some(293.66), None, Some(261.63), None,
                ],
            ),
            // 2: Osaka Arena — aggressive 162 BPM E-minor championship rock riff
            2 => (
                162.0,
                [82.41, 82.41, 73.42, 65.41, 82.41, 98.00, 73.42, 61.74], // E2 E2 D2 C2 E2 G2 D2 B1
                [
                    Some(329.63), None, Some(392.00), Some(329.63), Some(493.88), None, Some(440.00), None,
                    Some(392.00), None, Some(329.63), None, Some(293.66), None, Some(329.63), None,
                    Some(329.63), None, Some(440.00), Some(493.88), Some(587.33), None, Some(493.88), None,
                    Some(440.00), None, Some(392.00), None, Some(329.63), None, None, None,
                ],
                [
                    Some(659.25), None, Some(587.33), None, Some(493.88), None, Some(587.33), Some(659.25),
                    Some(783.99), None, Some(659.25), None, Some(587.33), None, Some(493.88), None,
                    Some(440.00), None, Some(493.88), None, Some(587.33), None, Some(493.88), None,
                    Some(440.00), None, Some(392.00), None, Some(329.63), None, Some(293.66), None,
                ],
            ),
            // 0: Korakuen Hall — classic 150 BPM D-minor anime boxing anthem (8-bar A+B!)
            _ => (
                150.0,
                [73.42, 65.41, 58.27, 65.41, 73.42, 87.31, 65.41, 55.00], // D2 C2 Bb1 C2 D2 F2 C2 A1
                [
                    Some(293.66), None, Some(349.23), None, Some(440.00), None, Some(392.00), Some(349.23),
                    Some(440.00), None, None, Some(523.25), Some(587.33), None, Some(523.25), None,
                    Some(440.00), None, Some(392.00), None, Some(349.23), None, Some(329.63), Some(349.23),
                    Some(392.00), None, None, Some(349.23), Some(329.63), None, Some(293.66), None,
                ],
                [
                    Some(233.08), None, Some(293.66), None, Some(349.23), None, Some(440.00), Some(392.00),
                    Some(466.16), None, None, Some(440.00), Some(392.00), None, Some(349.23), None,
                    Some(392.00), None, Some(440.00), None, Some(523.25), None, Some(587.33), Some(523.25),
                    Some(659.25), None, Some(587.33), None, Some(523.25), None, Some(440.00), None,
                ],
            ),
        };

        let step_dur = 60.0 / bpm / 4.0;
        let total_steps = 128usize; // 8 full bars (A -> B -> A' -> B'!)
        let total_samples = (total_steps as f32 * step_dur * SAMPLE_RATE as f32) as usize;
        let mut out = vec![0.0f32; total_samples];

        let mut rng: u32 = 0xCAFE_BABE ^ (stage_idx as u32 * 0x1337);
        let mut bass_ph = 0.0f32;
        let mut lead_ph = 0.0f32;
        let mut kick_ph = 0.0f32;

        for (i, sample) in out.iter_mut().enumerate() {
            let t = i as f32 / SAMPLE_RATE as f32;
            let step_f = t / step_dur;
            let step = (step_f as usize) % total_steps;
            let local_t = step_f.fract() * step_dur;
            let bar = step / 16;
            let beat_step = step % 16;

            // Driving eighth-note rock bass
            let bf = bass_prog[bar % 8] * if beat_step % 4 == 2 { 2.0 } else { 1.0 };
            bass_ph += 2.0 * std::f32::consts::PI * bf / SAMPLE_RATE as f32;
            let bass_env = (1.0 - (local_t / step_dur)).powf(0.7);
            let bass = (bass_ph.sin() * 0.7 + (bass_ph * 2.0).sin() * 0.3) * 0.22 * bass_env;

            // Punchy kick (double-kick fill on Osaka Arena!)
            let kick_hit = if stage_idx == 2 {
                matches!(beat_step, 0 | 3 | 6 | 8 | 11 | 14)
            } else {
                matches!(beat_step, 0 | 6 | 8 | 14)
            };
            let mut kick = 0.0;
            if kick_hit {
                let kenv = (1.0 - (local_t / 0.09).min(1.0)).powf(2.4);
                let kf = 120.0 * (0.35_f32).powf((local_t / 0.09).min(1.0));
                kick_ph += 2.0 * std::f32::consts::PI * kf / SAMPLE_RATE as f32;
                kick = kick_ph.sin() * 0.28 * kenv;
            } else {
                kick_ph = 0.0;
            }

            // Crisp snare + hi-hat
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            let noise = (rng as f32 / u32::MAX as f32) * 2.0 - 1.0;
            let snare = if matches!(beat_step, 4 | 12) {
                noise * 0.16 * (1.0 - (local_t / 0.08).min(1.0)).powf(2.2)
            } else if beat_step % 2 == 0 {
                noise * 0.04 * (1.0 - (local_t / 0.03).min(1.0)).powf(2.0)
            } else {
                0.0
            };

            // A-section (bars 0-1, 4-5) vs B-section (bars 2-3, 6-7) melody!
            let sec_step = step % 32;
            let note = if (bar / 2) % 2 == 0 {
                lead_a[sec_step]
            } else {
                lead_b[sec_step]
            };
            let lead = if let Some(lf) = note {
                // Lift octave slightly on final 2 bars for hype!
                let freq = if bar >= 6 && stage_idx != 1 { lf * 1.0 } else { lf };
                lead_ph += 2.0 * std::f32::consts::PI * freq / SAMPLE_RATE as f32;
                let lenv = (local_t * 40.0).min(1.0) * (1.0 - (local_t / (step_dur * 1.4)).min(1.0)).powf(0.8);
                let saw = (lead_ph.sin() + 0.45 * (lead_ph * 2.0).sin() + 0.25 * (lead_ph * 3.0).sin()) * 0.55;
                saw * 0.16 * lenv
            } else {
                0.0
            };

            *sample = (bass + kick + snare + lead).clamp(-0.75, 0.75);
        }
        out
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
            let sub = (phase * 0.45).sin() * (if heavy || counter { 0.30 } else { 0.10 }) * (1.0 - t).powf(2.6);
            let snap = if t < 0.08 { n * (if heavy || counter { 0.34 } else { 0.16 }) * (1.0 - t / 0.08) } else { 0.0 };
            let mut s = phase.sin() * (if heavy || counter { 0.42 } else { 0.24 }) * env
                + lp * (if heavy || counter { 0.34 } else { 0.18 }) * env
                + sub
                + snap;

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

    pub fn play_whip_crack(&mut self) {
        let dur = 0.095;
        let len = (SAMPLE_RATE as f32 * dur) as usize;
        let mut out = Vec::with_capacity(len);
        let mut phase = 0.0f32;
        for i in 0..len {
            let t = i as f32 / len as f32;
            let freq = 2200.0 * (0.18_f32).powf(t);
            phase += 2.0 * std::f32::consts::PI * freq / SAMPLE_RATE as f32;
            let snap = if t < 0.18 { self.next_noise() * 0.34 } else { self.next_noise() * 0.09 };
            let env = (1.0 - t).powf(2.4);
            out.push((phase.sin() * 0.18 * env + snap * env).clamp(-0.85, 0.85));
        }
        self.play_samples(out);
    }

    pub fn play_trait_proc(&mut self, high_pitch: bool) {
        let dur = 0.16;
        let len = (SAMPLE_RATE as f32 * dur) as usize;
        let mut out = Vec::with_capacity(len);
        let mut ph1 = 0.0f32;
        let mut ph2 = 0.0f32;
        let base = if high_pitch { 740.0 } else { 420.0 };
        for i in 0..len {
            let t = i as f32 / len as f32;
            let f1 = base * (1.0 + t * 0.45);
            let f2 = f1 * 1.5;
            ph1 += 2.0 * std::f32::consts::PI * f1 / SAMPLE_RATE as f32;
            ph2 += 2.0 * std::f32::consts::PI * f2 / SAMPLE_RATE as f32;
            let env = (t * 18.0).min(1.0) * (1.0 - t).powf(1.8);
            out.push(((ph1.sin() * 0.16 + ph2.sin() * 0.10) * env).clamp(-0.8, 0.8));
        }
        self.play_samples(out);
    }
}
