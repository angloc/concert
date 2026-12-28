//! Glottal flow pulses and seeded aspiration and frication noise.

use std::f64::consts::TAU;

use crate::{FRAME, Request};

#[derive(Clone, PartialEq)]
pub struct Random {
    state: [u32; 624],
    index: usize,
    gaussian: Option<f64>,
    independent: bool,
}

impl Random {
    pub fn new(state: [u32; 624], index: usize, gaussian: Option<f64>) -> Self {
        Self {
            state,
            index,
            gaussian,
            independent: false,
        }
    }

    /// CPython's MT19937 initialisation for a single unsigned seed word.
    pub fn seed_state(seed: u32) -> [u32; 624] {
        Self::initialise(&[seed])
    }

    pub fn from_words(words: &[u32]) -> Self {
        Self::new(Self::initialise(words), 624, None)
    }

    fn initialise(words: &[u32]) -> [u32; 624] {
        assert!(!words.is_empty());
        let mut state = [0u32; 624];
        state[0] = 19650218;
        for i in 1..624 {
            let prev = state[i - 1];
            state[i] = 1812433253u32
                .wrapping_mul(prev ^ (prev >> 30))
                .wrapping_add(i as u32);
        }
        let mut i = 1;
        for k in 0..624.max(words.len()) {
            let j = k % words.len();
            let seed = words[j].wrapping_add(j as u32);
            let prev = state[i - 1];
            state[i] = (state[i] ^ (prev ^ (prev >> 30)).wrapping_mul(1664525)).wrapping_add(seed);
            i += 1;
            if i == 624 {
                state[0] = state[623];
                i = 1;
            }
        }
        for _ in 0..623 {
            let prev = state[i - 1];
            state[i] =
                (state[i] ^ (prev ^ (prev >> 30)).wrapping_mul(1566083941)).wrapping_sub(i as u32);
            i += 1;
            if i == 624 {
                state[0] = state[623];
                i = 1;
            }
        }
        state[0] = 0x80000000;
        state
    }

    pub fn seeded(seed: u32) -> Self {
        Self::new(Self::seed_state(seed), 624, None)
    }

    /// Split variable-length blocks without changing the legacy sequential stream.
    pub fn independent_blocks(mut self, enabled: bool) -> Self {
        self.independent = enabled;
        self
    }

    /// Each block consumes just one seed from the parent, regardless of its length.
    fn block(&mut self) -> Option<Self> {
        self.independent.then(|| Self::seeded(self.next_word()))
    }

    /// Two cascaded one-pole filters on a block of normal draws.
    pub fn walk(&mut self, n: usize, fast: f64, slow: f64, scale: f64) -> Vec<f64> {
        let mut block = self.block();
        let random = block.as_mut().unwrap_or(self);
        let (mut a, mut b) = (0., 0.);
        (0..n)
            .map(|_| {
                a += (random.normal() - a) * fast;
                b += (a - b) * slow;
                b * scale
            })
            .collect()
    }
    fn next_word(&mut self) -> u32 {
        // CPython's MT19937 state transition and tempering. The second span
        // reads the values already written at the beginning of the state.
        if self.index == self.state.len() {
            for i in 0..self.state.len() {
                let next = (i + 1) % self.state.len();
                let mixed = (self.state[i] & 0x8000_0000) | (self.state[next] & 0x7fff_ffff);
                self.state[i] = self.state[(i + 397) % self.state.len()]
                    ^ (mixed >> 1)
                    ^ ((mixed & 1) * 0x9908_b0df);
            }
            self.index = 0;
        }
        let mut word = self.state[self.index];
        self.index += 1;
        word ^= word >> 11;
        word ^= (word << 7) & 0x9d2c_5680;
        word ^= (word << 15) & 0xefc6_0000;
        word ^ (word >> 18)
    }

    pub fn uniform(&mut self) -> f64 {
        let high = f64::from(self.next_word() >> 5);
        let low = f64::from(self.next_word() >> 6);
        (high * 67_108_864.0 + low) / 9_007_199_254_740_992.0
    }

    pub fn normal(&mut self) -> f64 {
        if let Some(cached) = self.gaussian.take() {
            return cached;
        }
        let angle = self.uniform() * TAU;
        let distance = (-2.0 * (1.0 - self.uniform()).ln()).sqrt();
        self.gaussian = Some(angle.sin() * distance);
        angle.cos() * distance
    }
}

pub(crate) struct Sources {
    pub(crate) flow: Vec<f64>,
    pub(crate) opening: Vec<f32>,
    pub(crate) aspiration: Vec<f32>,
    pub(crate) frication: Vec<f32>,
}

fn smooth(unit: f64) -> f64 {
    unit * unit * (3.0 - 2.0 * unit)
}

fn filter(rate: f64, period: f64) -> f64 {
    1.0 - (-TAU * rate * period).exp()
}

pub(crate) fn excitation(request: &Request) -> Sources {
    let c = &request.settings;
    let frames = &request.frames;
    let count = frames.len() - 1;
    let length = count * FRAME;
    let mut flow = vec![0.0; length];
    let mut opening = vec![0.0_f32; length];
    let mut shape = vec![0.0_f32; length];
    let mut random = request.random.clone();
    // The number of pulses must not choose the noise in the initial breath.
    let noise = random.block();
    let mut time = frames[0].time + 0.01;
    let mut pulse = 0;
    let mut jitter = 0.0;
    let mut shimmer = 0.0;
    let mut frame = 0;
    let fry_from = c.end - if c.fry_bias > 0.5 { 0.30 } else { 0.12 };
    while time < c.stop - 0.03 {
        while frame < count - 1 && frames[frame + 1].time <= time {
            frame += 1;
        }
        let f = &frames[frame];
        let pitch = f.pitch;
        jitter += 0.22 * (random.normal() - jitter);
        shimmer += 0.25 * (random.normal() - shimmer);
        let high = ((pitch - 240.0) / 130.0).clamp(0.0, 1.0);
        let shift =
            c.jitter * (1.0 + c.high_jitter * high) * (0.0026 * random.normal() + 0.0052 * jitter);
        let amplitude_shift = c.shimmer * (0.012 * random.normal() + 0.030 * shimmer);
        let fry = if time > fry_from && c.fry_bias > 0.2 {
            c.fry_bias * ((time - fry_from) / 0.2).min(1.0)
        } else {
            0.0
        };
        let odd = pulse % 2 != 0;
        let alternate = if odd { 1.0 } else { -1.0 };
        let period = 1.0 / pitch * (1.0 + shift + fry * (0.05 * alternate + 0.10));
        let ga = f.glottis;
        let trans = ((f.lung_pressure - f.mouth_pressure) / f.lung_pressure).max(0.0);
        let gate = if ga > 0.04 {
            smooth((1.0 - (ga - 0.04) / 0.09).max(0.0))
        } else {
            1.0
        };
        let onset = ((time - (c.onset - 0.03)) / 0.07).clamp(0.0, 1.0);
        let onset = if time < c.onset - 0.03 || time > c.end + if c.release { 0.10 } else { 0.05 } {
            0.0
        } else {
            onset
        };
        let off = if c.release {
            1.0 - smooth(((time - (c.end - 0.20)) / 0.30).clamp(0.0, 1.0))
        } else {
            ((c.end + 0.05 - time) / 0.16).clamp(0.0, 1.0)
        };
        let level = 10_f64.powf((f.level + f.arc) / 20.0);
        let amplitude = level
            * gate
            * f.phonation
            * trans.powf(1.2)
            * f.voicing
            * onset
            * off
            * (1.0 + amplitude_shift)
            * (1.0 - 0.38 * fry * f64::from(odd));
        let loudness = (f.level + 1.6 * f.arc + 12.0) / 12.0;
        let mut rd = 1.12 + 0.30 * ((170.0 - pitch) / 45.0).clamp(0.0, 1.0)
            - 0.95 * (f.tension - 0.35)
            + 0.75 * (f.breath - 0.30)
            - 0.16 * loudness
            + c.rd;
        if let Some([low, high, delta]) = c.register {
            let midi = 69.0 + 12.0 * (pitch / 440.0).log2();
            let edge = ((midi - low) / (high - low).max(1.0)).clamp(0.0, 1.0);
            rd += delta * edge * edge * (3.0 - 2.0 * edge);
        }
        rd += 7.0 * (ga - 0.01).max(0.0)
            + 0.55 * (1.0 - onset)
            + 0.5 * (1.0 - off)
            + 0.05 * shimmer
            + 0.9 * (1.0 - trans)
            + 0.35 * (1.0 - f.voicing)
            - 0.35 * fry;
        let row = ((rd.clamp(0.74, 2.9) - 0.35) / 0.01 + 0.5) as usize;
        let [a, w, coefficient, te, end_flow, rk, e, q, max_flow, _] = request.glottis[row];
        let scale = amplitude * 4.0e5 * c.source_gain * (pitch / 200.0).powf(0.15) * period;
        let end = time + period;
        let mut sample = ((time - f.time) / f.period).ceil() as usize + frame * FRAME;
        let area = (0.045 + 0.05 * f.breath + 0.05 * level.min(1.0)) / max_flow
            * (amplitude * 6.0).min(1.0);
        let reciprocal_period = 1.0 / period;
        let reciprocal_flow = 1.0 / max_flow;
        while sample < length {
            let f = &frames[sample / FRAME];
            let sample_time = f.time + (sample % FRAME) as f64 * f.period;
            if sample_time >= end {
                break;
            }
            let u = (sample_time - time) * reciprocal_period;
            let value = if u < te {
                coefficient * ((a * u).exp() * (a * (w * u).sin() - w * (w * u).cos()) + w)
            } else {
                let v = u - te;
                end_flow - rk * ((1.0 - (-e * v).exp()) / e - v * q)
            };
            let value = if value < 0.0 && value > -1e-3 {
                0.0
            } else {
                value
            };
            flow[sample] = scale * value;
            opening[sample] = (area * value) as f32;
            shape[sample] = (value * reciprocal_flow) as f32;
            sample += 1;
        }
        time = end;
        pulse += 1;
    }

    let mut random = noise.unwrap_or(random);
    let mut aspiration = vec![0.0; length];
    let mut frication = vec![0.0; length];
    let (mut low_1, mut low_2, mut low_3, mut low_4, mut low_5, mut high) =
        (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let a4 = filter(6000.0, frames[0].period);
    let gain = 4200.0 * c.aspiration_gain;
    let mut last_leak = None;
    for (index, f) in frames[..count].iter().enumerate() {
        let ga = f.glottis.max(0.0);
        let db = (f.lung_pressure - f.mouth_pressure).max(0.0) / 8000.0;
        let level = 10_f64.powf(f.level / 20.0);
        let voiced = if f.time <= c.onset - 0.05 {
            0.0
        } else if c.release {
            1.0 - smooth(((f.time - c.end) / 0.35).clamp(0.0, 1.0))
        } else {
            f64::from(f.time < c.end + 0.12)
        } * f.phonation;
        let fade = if f.time > c.end - 0.05 {
            let length = if c.release { 0.35 } else { 0.22 };
            (1.0 - (f.time - c.end + 0.05) / length).max(0.0)
        } else {
            1.0
        };
        let nv =
            voiced * (0.15 + 0.50 * f.breath) * level.powf(0.55) * 0.34 * c.breath_noise * fade;
        let nu = if ga > 0.004 {
            voiced * db.powf(1.5) * (ga.min(0.35) / 0.2).sqrt() * 0.14 * c.abduction_noise
        } else {
            0.0
        };
        let ni = 0.085 * f.inhale * f.inhale;
        let a1 = filter(3400.0, f.period);
        let a2 = filter(f.frication_cutoff, f.period);
        let a3 = filter(f.frication_highpass, f.period);
        let cg = 0.42 / a2;
        let leak = (0.006 + 0.022 * f.breath + ga) * voiced + 0.22 * f.inhale;
        let mut current = last_leak.unwrap_or(leak);
        let step = (leak - current) / FRAME as f64;
        last_leak = Some(leak);
        let start = index * FRAME;
        for sample in start..start + FRAME {
            let shape = f64::from(shape[sample]);
            let noise = random.uniform() - 0.5;
            low_1 += a1 * (noise - low_1);
            high += a1 * (low_1 - high);
            low_5 += a4 * (high - low_5);
            aspiration[sample] =
                (gain * low_5 * (nv * (c.noise_floor + (1.0 - c.noise_floor) * shape) + nu + ni))
                    as f32;
            current += step;
            // The original source buffers round to binary32 after both writes.
            let area = (f64::from(opening[sample]) + current) as f32;
            opening[sample] = (f64::from(area) * c.glottal_load) as f32;
            let noise = random.uniform() - 0.5;
            low_2 += a2 * (noise - low_2);
            low_3 += a2 * (low_2 - low_3);
            low_4 += a3 * (low_3 - low_4);
            frication[sample] =
                (cg * (low_3 - low_4) * (1.0 - f.frication_modulation * 0.65 * (1.0 - shape)))
                    as f32;
        }
    }
    Sources {
        flow,
        opening,
        aspiration,
        frication,
    }
}
