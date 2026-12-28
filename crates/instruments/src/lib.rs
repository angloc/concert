//! Render string, wind and percussion players on the same sample clock.

mod bodhran;
mod bow;
mod footfalls;
mod pipes;
mod whistle;
const BLOCK: usize = 100;

const RATE: usize = 44_100;
pub const MAX_SECONDS: usize = 240;
pub const MAX_FRAMES: usize = MAX_SECONDS * RATE;
const SEGMENT: usize = 15 * RATE;
const TAIL: usize = 5 * RATE;

pub type Stereo = [Vec<f64>; 2];

struct Packet<'a>(&'a [u8]);

impl Packet<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], &'static str> {
        let (head, tail) = self.0.split_at_checked(N).ok_or("truncated harp request")?;
        self.0 = tail;
        Ok(head.try_into().unwrap())
    }

    fn count(&mut self) -> Result<usize, &'static str> {
        Ok(u32::from_le_bytes(self.take()?) as usize)
    }

    fn number(&mut self) -> Result<f64, &'static str> {
        let value = f64::from_le_bytes(self.take()?);
        if !value.is_finite() {
            return Err("non-finite harp parameter");
        }
        Ok(value)
    }

    fn numbers<const N: usize>(&mut self) -> Result<[f64; N], &'static str> {
        let mut values = [0.0; N];
        for value in &mut values {
            *value = self.number()?;
        }
        Ok(values)
    }

    fn samples(&mut self, count: usize) -> Result<Vec<f64>, &'static str> {
        if count > self.0.len() / 8 {
            return Err("truncated harp samples");
        }
        (0..count).map(|_| self.number()).collect()
    }
}

#[derive(Clone, Copy)]
struct Loop([f64; 4]);

impl Loop {
    fn render(
        self,
        mut buffer: Vec<f64>,
        out: &mut [f64],
        mut drive: impl FnMut(usize) -> f64,
        damping: Option<(usize, f64)>,
    ) {
        let [mut b, mut p, stiffness, tune] = self.0;
        let (mut low, mut first, mut second, mut last) = (0.0, [0.0; 2], [0.0; 2], [0.0; 2]);
        let mut cursor = 0;
        for (i, sample) in out.iter_mut().enumerate() {
            if let Some((at, gain)) = damping
                && i == at
            {
                let q = p + 0.25 * (1.0 - p);
                b *= gain * (1.0 - q) / (1.0 - p);
                p = q;
            }
            let x = buffer[cursor];
            *sample = x;
            low = b * x + p * low;
            let y = allpass(&mut first, low, stiffness);
            let z = allpass(&mut second, y, stiffness);
            buffer[cursor] = allpass(&mut last, z, tune) + drive(i);
            cursor += 1;
            if cursor == buffer.len() {
                cursor = 0;
            }
        }
    }
}

fn allpass(state: &mut [f64; 2], value: f64, coefficient: f64) -> f64 {
    let next = coefficient * value + state[0] - coefficient * state[1];
    *state = [value, next];
    next
}

struct Pluck {
    start: i32,
    pan: [f64; 2],
    count: usize,
    damping: (usize, f64),
    pre: usize,
    noise: Vec<f64>,
    polarisations: [(Loop, Vec<f64>); 2],
}

impl Pluck {
    fn decode(input: &mut Packet<'_>) -> Result<Self, &'static str> {
        let start = i32::from_le_bytes(input.take()?);
        let pan = input.numbers()?;
        let count = input.count()?;
        let dead = input.count()?;
        let pre = input.count()?;
        let gain = input.number()?;
        if count == 0 {
            return Err("empty harp pluck");
        }
        let noise_count = input.count()?;
        let noise = input.samples(noise_count)?;
        let mut polarisation = || {
            let count = input.count()?;
            if count == 0 {
                return Err("empty harp string delay");
            }
            let filter = Loop(input.numbers()?);
            Ok((filter, input.samples(count)?))
        };
        let polarisations = [polarisation()?, polarisation()?];
        Ok(Self {
            start,
            pan,
            count,
            damping: (dead, gain),
            pre,
            noise,
            polarisations,
        })
    }

    fn force(&self) -> Vec<f64> {
        let [a, b] = &self.polarisations;
        let mut bridge = vec![0.0; self.pre + self.count];
        let mut secondary = vec![0.0; self.count];
        a.0.render(
            a.1.clone(),
            &mut bridge[self.pre..],
            |_| 0.0,
            Some(self.damping),
        );
        b.0.render(b.1.clone(), &mut secondary, |_| 0.0, Some(self.damping));
        for (sample, other) in bridge[self.pre..].iter_mut().zip(secondary) {
            *sample += other;
        }
        let first = bridge[self.pre];
        for (i, sample) in bridge[..self.pre].iter_mut().enumerate() {
            let x = i as f64 / self.pre as f64;
            let smooth = x * x * (3.0 - 2.0 * x);
            *sample = first * smooth.powi(2);
        }
        for (sample, noise) in bridge.iter_mut().zip(&self.noise) {
            *sample += noise;
        }
        bridge
    }
}

struct Sympathetic {
    delay: usize,
    filter: Loop,
    drive: f64,
    pan: [f64; 2],
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Harp,
    Guitar,
    Bowed,
    Bodhran,
    Whistle,
    Other,
}

pub struct Request(Source);

enum Source {
    Strings(Box<Strings>),
    Drum(bodhran::Drum),
    Whistle(Box<whistle::Pipe>),
    Pipes(pipes::Drones),
    Feet(Box<footfalls::Footfalls>),
}

impl Request {
    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        Ok(Self(if let Some(data) = bytes.strip_prefix(b"DRM1") {
            Source::Drum(bodhran::Drum::decode(Packet(data))?)
        } else if let Some(data) = bytes.strip_prefix(b"FT01") {
            Source::Feet(Box::new(footfalls::Footfalls::decode(Packet(data))?))
        } else if let Some(data) = bytes.strip_prefix(b"PIP1") {
            Source::Pipes(pipes::Drones::decode(Packet(data))?)
        } else if let Some(data) = bytes.strip_prefix(b"WHI1") {
            Source::Whistle(Box::new(whistle::Pipe::decode(Packet(data))?))
        } else {
            Source::Strings(Box::new(Strings::decode(bytes)?))
        }))
    }
    pub fn is_footfalls(&self) -> bool {
        matches!(self.0, Source::Feet(_))
    }

    pub fn family(&self) -> Family {
        match &self.0 {
            Source::Pipes(_) | Source::Feet(_) => Family::Other,
            Source::Whistle(_) => Family::Whistle,
            Source::Drum(_) => Family::Bodhran,
            Source::Strings(s) if s.bow.is_some() => Family::Bowed,
            Source::Strings(s) if s.bridge.is_some() => Family::Guitar,
            Source::Strings(_) => Family::Harp,
        }
    }
    pub fn render(&self) -> Stereo {
        match &self.0 {
            Source::Strings(s) => s.render(),
            Source::Pipes(p) => p.render(),
            Source::Feet(f) => f.render(),
            Source::Whistle(w) => w.render(),
            Source::Drum(d) => d.render(),
        }
    }
}

/// A prepared string part on the 44.1 kHz sample clock.
struct Strings {
    frames: usize,
    notes: Vec<Pluck>,
    modes: Vec<[f64; 5]>,
    strings: Vec<Sympathetic>,
    filters: [[f64; 5]; 3],
    // A single bridge feeds a mono sound box. Legacy harp packets use
    // two hand positions and a stereo soundboard with coupled strings.
    bow: Option<bow::Bow>,
    bridge: Option<[f64; 3]>,
    gains: [f64; 4],
    hand_pan: [f64; 2],
}

impl Strings {
    fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let mut input = Packet(bytes);
        let tag = input.take::<4>()?;
        let (bridge, gains, hand_pan) = match &tag {
            b"HARP" => (None, [0.78, 0.20, 0.9, 1.35], [-0.30, 0.12]),
            b"HRP2" => (None, input.numbers()?, input.numbers()?),
            b"PLK1" | b"BOW1" => (Some(input.numbers()?), [0.; 4], [0.; 2]),
            _ => return Err("invalid harp request"),
        };
        let frames = input.count()?;
        let notes = input.count()?;
        let modes = input.count()?;
        let strings = input.count()?;
        let filters = [input.numbers()?, input.numbers()?, input.numbers()?];
        let modes = (0..modes)
            .map(|_| input.numbers())
            .collect::<Result<_, _>>()?;
        let strings = (0..strings)
            .map(|_| {
                let delay = input.count()?;
                if delay == 0 {
                    return Err("empty sympathetic string delay");
                }
                Ok(Sympathetic {
                    delay,
                    filter: Loop(input.numbers()?),
                    drive: input.number()?,
                    pan: input.numbers()?,
                })
            })
            .collect::<Result<_, _>>()?;
        let notes = (0..notes)
            .map(|_| Pluck::decode(&mut input))
            .collect::<Result<_, _>>()?;
        let bow = (&tag == b"BOW1")
            .then(|| bow::Bow::decode(&mut input, frames))
            .transpose()?;
        if !input.0.is_empty() {
            return Err("unexpected data after harp request");
        }
        Ok(Self {
            frames,
            notes,
            modes,
            strings,
            filters,
            bow,
            bridge,
            gains,
            hand_pan,
        })
    }

    fn render(&self) -> Stereo {
        let silence = || std::array::from_fn(|_| vec![0.0; self.frames]);
        if self.notes.is_empty() && self.bow.is_none() {
            return silence();
        }
        if let Some([direct_gain, left, right]) = self.bridge {
            let mut force = vec![0.; self.frames];
            let pluck_gain = if self.bow.is_some() { 0.32 } else { 1. };
            for note in &self.notes {
                add(&mut force, &note.force(), note.start, pluck_gain);
            }
            if let Some(bow) = &self.bow {
                bow.drive(&mut force);
            }
            let [body, _] = self.board(&force);
            for filter in &self.filters[1..] {
                biquad(&mut force, *filter);
            }
            for (dry, resonance) in force.iter_mut().zip(body) {
                *dry = resonance + direct_gain * *dry;
            }
            if let Some(bow) = &self.bow {
                biquad(&mut force, self.filters[0]);
                for filter in bow.eq {
                    biquad(&mut force, filter);
                }
            }
            let delay = self.bow.as_ref().map_or(0, |b| b.delay);
            return [(left, delay.max(0)), (right, (-delay).max(0))].map(|(gain, offset)| {
                std::iter::repeat_n(0., offset as usize)
                    .chain(force.iter().map(|v| gain * v))
                    .take(self.frames)
                    .collect()
            });
        }
        let mut output = silence();
        let mut hands = silence();
        for note in &self.notes {
            let force = note.force();
            for (channel, gain) in hands.iter_mut().zip(note.pan) {
                add(channel, &force, note.start, gain);
            }
        }
        for (hand, pan) in hands.into_iter().zip(self.hand_pan) {
            let angle = (pan + 1.0) * std::f64::consts::PI / 4.0;
            for (block, force) in hand.chunks(SEGMENT).enumerate() {
                let mut input = force
                    .iter()
                    .map(|&value| f64::from(value as f32))
                    .collect::<Vec<_>>();
                // Retain overlap into the next hand block, but never synthesise
                // resonance beyond the recording.
                let start = block * SEGMENT;
                input.resize((input.len() + TAIL).min(self.frames - start), 0.0);
                let stereo = self.body(&input);
                for ((out, samples), gain) in output
                    .iter_mut()
                    .zip(stereo)
                    .zip([angle.cos() * self.gains[3], angle.sin() * self.gains[3]])
                {
                    for (sample, v) in out[start..].iter_mut().zip(samples) {
                        *sample += gain * f64::from(v as f32);
                    }
                }
            }
        }
        output
    }

    fn body(&self, force: &[f64]) -> Stereo {
        let mut direct = force.to_vec();
        biquad(&mut direct, self.filters[0]);
        let mut stereo = self.board(&direct);
        biquad(&mut direct, self.filters[1]);
        biquad(&mut direct, self.filters[2]);
        let mut ringing: Stereo = std::array::from_fn(|_| vec![0.0; force.len()]);
        let mut samples = vec![0.0; force.len()];
        for string in &self.strings {
            string.filter.render(
                vec![0.0; string.delay],
                &mut samples,
                |i| string.drive * force[i],
                None,
            );
            for (channel, gain) in ringing.iter_mut().zip(string.pan) {
                for (sample, ring) in channel.iter_mut().zip(&samples) {
                    *sample += gain * ring;
                }
            }
        }
        for (channel, ringing) in stereo.iter_mut().zip(ringing) {
            for ((sample, dry), ring) in channel.iter_mut().zip(&direct).zip(ringing) {
                *sample = (*sample * self.gains[0] + self.gains[1] * dry) + self.gains[2] * ring;
            }
        }
        stereo
    }

    fn board(&self, input: &[f64]) -> Stereo {
        let mut previous = [0.0; 2];
        let mut state = vec![[0.0; 2]; self.modes.len()];
        let mut output = std::array::from_fn(|_| Vec::with_capacity(input.len()));
        for &sample in input {
            let delta = sample - previous[1];
            previous = [sample, previous[0]];
            let mut channels = [0.0; 2];
            for ([feed, a1, a2, left, right], history) in self.modes.iter().zip(&mut state) {
                let value = resonate(history, [*feed, *a1, *a2], delta);
                channels[0] += left * value;
                channels[1] += right * value;
            }
            for (channel, value) in output.iter_mut().zip(channels) {
                channel.push(value);
            }
        }
        output
    }
}

fn add(channel: &mut [f64], force: &[f64], start: i32, gain: f64) {
    // Instrument jobs return single-precision samples. Local effects retain doubles.
    place(channel, force, start, |value| {
        gain * f64::from(value as f32)
    });
}

fn place(channel: &mut [f64], force: &[f64], start: i32, scale: impl Fn(f64) -> f64) {
    let offset = i64::from(start);

    let start = offset.max(0) as usize;
    let skip = (-offset).max(0) as usize;
    if let Some(destination) = channel.get_mut(start..) {
        for (sample, &value) in destination.iter_mut().zip(force.iter().skip(skip)) {
            *sample += scale(value);
        }
    }
}

fn resonate(history: &mut [f64; 2], [feed, a1, a2]: [f64; 3], delta: f64) -> f64 {
    let value = feed * delta + a1 * history[0] - a2 * history[1];
    *history = [value, history[0]];
    value
}

fn filter_sample(x: f64, [b0, b1, b2, a1, a2]: [f64; 5], state: &mut [f64; 2]) -> f64 {
    let next = b0 * x + state[0];
    *state = [b1 * x - a1 * next + state[1], b2 * x - a2 * next];
    next
}

fn biquad(samples: &mut [f64], coefficients: [f64; 5]) {
    let mut state = [0.; 2];
    for sample in samples {
        *sample = filter_sample(*sample, coefficients, &mut state);
    }
}
