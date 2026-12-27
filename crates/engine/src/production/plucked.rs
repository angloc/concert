//! Prepare the string loops, excitation and body for a plucked part.
use super::super::preview::packet::Packet;
use concert_voice::Random;
use num_complex::Complex64;
use serde::Deserialize;
use std::f64::consts::{PI, TAU};

#[derive(Deserialize)]
pub(super) struct Instrument {
    pub tuning_cents: f64,
    #[serde(flatten)]
    pub family: Family,
    #[serde(default)]
    pluck: Option<Pluck>,
}

#[derive(Deserialize)]
#[serde(tag = "family", rename_all = "lowercase")]
pub(super) enum Family {
    Harp { sympathetic_strings: Vec<i16> },
    Guitar { body: Body },
}

#[derive(Deserialize)]
struct Pluck {
    position: f64,
    spread: f64,
    release_scale: f64,
    decay_scale: f64,
}

#[derive(Deserialize)]
pub(super) struct Body {
    modes: Vec<[f64; 3]>,
    direct_hz: [f64; 2],
    direct_gain: f64,
    channels: [f64; 2],
}

impl Body {
    fn write(&self, p: &mut Packet, frames: u32, events: u32) -> Result<(), String> {
        let [low, high] = self.direct_hz;
        if !(0. < low && low < high && high < SR / 2.) {
            return Err("invalid body.direct_hz".into());
        }
        p.0.extend(b"PLK1");
        p.numbers(&[self.direct_gain, self.channels[0], self.channels[1]]);
        p.words(&[frames, events, self.modes.len() as u32, 0]);
        p.numbers(&[1., 0., 0., 0., 0.]);
        for (frequency, sign) in [(low, -1.), (high, 1.)] {
            let w = TAU * frequency / SR;
            let alpha = w.sin() / 1.4;
            let a = 1. + alpha;
            let b = (1. - sign * w.cos()) / 2. / a;
            p.numbers(&[b, 2. * sign * b, b, -2. * w.cos() / a, (1. - alpha) / a]);
        }
        if self.modes.is_empty() {
            return Err("missing body.modes".into());
        }
        for (i, &[hz, q, gain]) in self.modes.iter().enumerate() {
            if hz <= 0. || hz >= SR / 2. || q <= 0. {
                return Err(format!("invalid body.modes[{i}]"));
            }
            let w = TAU * hz / SR;
            let alpha = w.sin() / (2. * q);
            let a = 1. + alpha;
            p.numbers(&[alpha / a, 2. * w.cos() / a, (1. - alpha) / a, gain, 0.]);
        }
        Ok(())
    }
}

const SR: f64 = 44100.;
const DECAY: &[(f64, f64)] = &[
    (36., 8.2),
    (39., 7.8),
    (51., 6.),
    (58., 5.),
    (63., 4.2),
    (70., 3.2),
    (75., 2.5),
    (82., 1.75),
    (87., 1.35),
    (94., 0.95),
];
const TREBLE: &[(f64, f64)] = &[
    (36., 0.50),
    (51., 0.52),
    (63., 0.50),
    (75., 0.42),
    (87., 0.34),
    (94., 0.28),
];
const STIFFNESS: &[(f64, f64)] = &[
    (36., -0.26),
    (45., -0.21),
    (55., -0.15),
    (67., -0.08),
    (79., -0.04),
    (94., -0.02),
];
fn interp(table: &[(f64, f64)], pitch: f64) -> f64 {
    if pitch <= table[0].0 {
        return table[0].1;
    }
    for pair in table.windows(2) {
        let [(a, x), (b, y)] = [pair[0], pair[1]];
        if pitch <= b {
            return x + (y - x) * (pitch - a) / (b - a);
        }
    }
    table.last().unwrap().1
}
fn delay(a: f64, w: f64) -> f64 {
    let z = Complex64::from_polar(1., -w);
    -((a + z) / (1. + a * z)).arg() / w
}
fn design(freq: f64, t0: f64, thi: f64, st: f64) -> (usize, [f64; 4]) {
    let w = TAU * freq / SR;
    let wh = TAU * (3.2 * freq).max(3000.) / SR;
    let g = 10f64.powf(-3. / (freq * t0));
    let gh = 10f64.powf(-3. / (freq * thi));
    let mag = |p: f64, w: f64| (1. - p) / (1. - 2. * p * w.cos() + p * p).sqrt();
    let (mut lo, mut hi) = (0., 0.97);
    for _ in 0..50 {
        let p = (lo + hi) / 2.;
        if mag(p, wh) / mag(p, w) > gh / g {
            lo = p;
        } else {
            hi = p;
        }
    }
    let p = (lo + hi) / 2.;
    let b = (1. - p) * g / mag(p, w);
    let rest = SR / freq - (p * w.sin()).atan2(1. - p * w.cos()) / w - 2. * delay(st, w);
    let n = (rest - 0.5) as usize;
    let frac = rest - n as f64;
    let mut a = (1. - frac) / (1. + frac);
    for _ in 0..12 {
        a += (delay(a, w) - frac) * 0.35;
    }
    (n, [b, p, st, a])
}
fn smooth(x: f64) -> f64 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
pub(super) struct Event {
    pub time: f64,
    pub midi: i16,
    pub velocity: f64,
    pub harmonic: bool,
    pub duration: f64,
}
impl Event {
    fn write(
        &self,
        packet: &mut Packet,
        index: usize,
        shift: f64,
        instrument: &Instrument,
        pick: &Pluck,
    ) {
        let guitar = matches!(instrument.family, Family::Guitar { .. });
        let tuning = instrument.tuning_cents;
        let midi = f64::from(self.midi) + shift;
        let mut random = Random::seeded((if guitar { 517 } else { 100 }) + index as u32);
        let freq = 440.
            * 2f64.powf((midi - 69.) / 12.)
            * 2f64.powf((tuning + random.normal() * 0.6) / 1200.);
        let mut t0 = interp(DECAY, midi) * pick.decay_scale;
        let mut thi = interp(TREBLE, midi) * pick.decay_scale;
        if self.harmonic {
            t0 *= 0.62;
            thi *= 0.55;
        }
        let st = interp(STIFFNESS, midi);
        // A fixed pick position consumes no random draw in the reference stream.
        let beta = if pick.spread == 0. {
            pick.position
        } else {
            (pick.position + random.normal() * pick.spread).clamp(0.22, 0.48)
        };
        let soft = 1. - self.velocity;
        let mut width =
            (0.00016 + 0.00070 * soft.powf(1.5)) * 2f64.powf(-(midi - 58.).max(0.) / 22.);
        if self.harmonic {
            width *= 1.7;
        }
        width *= pick.release_scale;
        let amp = 10f64.powf((-27. + 27. * self.velocity) / 20.)
            * 2f64.powf(-(midi - 63.).max(0.) / 60.)
            * 2f64.powf((39. - midi.min(63.)) / 90.);
        let det = 0.2 + (0.45 - 0.2) * random.uniform();
        let f1 = freq * 2f64.powf(det / 1200.);
        let release = 0.10 + 0.10 * ((63. - midi) / 24.).max(0.);
        let gain =
            (10f64.powf(-3. / (freq * release)) / 10f64.powf(-3. / (freq * t0))).clamp(0.45, 1.);
        let pre = (0.016 * SR) as u32;
        let pan = ((f64::from(self.midi) - 46.) / 26.).clamp(0., 1.) * PI / 2.;
        packet.words(&[((self.time * SR) as i32 - pre as i32) as u32]);
        packet.numbers(&[pan.cos(), pan.sin()]);
        packet.words(&[
            ((self.duration + 0.55) * SR) as u32,
            (self.duration * SR) as u32,
            pre,
        ]);
        packet.numbers(&[gain]);
        let count = (0.030 * SR) as usize;
        packet.words(&[count as u32]);
        let omega = TAU * (1700. + 900. * random.uniform()) / SR;
        let alpha = omega.sin() / 1.6;
        let a0 = 1. + alpha;
        let ng = amp * (0.018 + 0.02 * (1. - soft)) * if midi > 50. { 1. } else { 1.35 };
        let (mut z1, mut z2) = (0., 0.);
        for k in 0..count {
            let envelope = smooth(k as f64 / (f64::from(pre) * 0.95))
                * smooth((count - k) as f64 / (count as f64 - f64::from(pre) * 0.8));
            let v = random.normal();
            let out = alpha / a0 * v + z1;
            z1 = 2. * omega.cos() / a0 * out + z2;
            z2 = -alpha / a0 * v - (1. - alpha) / a0 * out;
            packet.numbers(&[out * envelope * ng * 3.]);
        }
        for (f, decay, high, phase, amplitude) in [
            (freq, t0, thi, 0., amp),
            (f1, t0 * 1.35, thi * 1.1, 0.18 * (SR / freq), amp * 0.42),
        ] {
            let (n, filter) = design(f, decay, high, st);
            packet.words(&[n as u32]);
            packet.numbers(&filter);
            let period = SR / f;
            let low = -beta / (1. - beta);
            let half = beta * period / 2.;
            for k in 0..n {
                let mut x = (k as f64 + phase) % period;
                if x > period / 2. {
                    x -= period;
                }
                let edge = smooth((half - x.abs()) / (width * SR).max(1.2) + 0.5);
                packet.numbers(&[amplitude * (low + (1. - low) * edge)]);
            }
        }
    }
}
pub(super) fn packet(
    events: &[Event],
    instrument: &Instrument,
    frames: u32,
    shift: f64,
) -> Result<Packet, String> {
    // Pre-profile harp requests carried tuning and sympathetic strings only.
    let legacy;
    let pick = match (&instrument.pluck, &instrument.family) {
        (Some(pick), _) => pick,
        (None, Family::Harp { .. }) => {
            legacy = serde_json::from_str::<Instrument>(include_str!(
                "../../../../instruments/lever-harp/model.json"
            ))
            .map_err(|e| e.to_string())?;
            legacy.pluck.as_ref().ok_or("missing harp pluck")?
        }
        (None, _) => return Err("missing pluck".into()),
    };
    if pick.position <= 0. || pick.position >= 0.5 {
        return Err("invalid pluck.position".into());
    }
    if pick.spread < 0. {
        return Err("invalid pluck.spread".into());
    }
    if pick.release_scale <= 0. {
        return Err("invalid pluck.release_scale".into());
    }
    if pick.decay_scale <= 0. {
        return Err("invalid pluck.decay_scale".into());
    }
    let mut p = Packet::default();
    match &instrument.family {
        Family::Guitar { body } => body.write(&mut p, frames, events.len() as u32)?,
        Family::Harp {
            sympathetic_strings: strings,
        } => {
            let tuning = instrument.tuning_cents;
            let board = include_bytes!("../../model/soundboard.bin");
            p.0.extend(b"HARP");
            p.words(&[
                frames,
                events.len() as u32,
                (board.len() / 40 - 3) as u32,
                strings.len() as u32,
            ]);
            p.0.extend(board);
            let mut random = Random::seeded(3);
            for (i, &note) in strings.iter().enumerate() {
                let midi = f64::from(note) + shift;
                let freq = 440.
                    * 2f64.powf((midi - 69.) / 12.)
                    * 2f64.powf((tuning + random.normal() * 1.2) / 1200.);
                let (n, filter) = design(
                    freq,
                    interp(DECAY, midi) * 0.6,
                    interp(TREBLE, midi) * 0.7,
                    interp(STIFFNESS, midi),
                );
                let pan = -0.7 + 1.4 * i as f64 / (strings.len() - 1).max(1) as f64;
                p.words(&[n as u32]);
                p.numbers(&filter);
                p.numbers(&[
                    0.0055 * (freq / 220.).powf(0.3),
                    (0.5 * (1. - pan)).sqrt(),
                    (0.5 * (1. + pan)).sqrt(),
                ]);
            }
        }
    }
    for (i, event) in events.iter().enumerate() {
        event.write(&mut p, i, shift, instrument, pick);
    }
    Ok(p)
}
