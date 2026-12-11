//! Prepare lever-harp strings and fingertip releases from the authored instrument.
use super::super::preview::packet::Packet;
use concert_voice::Random;
use num_complex::Complex64;
use std::f64::consts::{PI, TAU};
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
    fn write(&self, packet: &mut Packet, index: usize, shift: f64, tuning: f64) {
        let midi = f64::from(self.midi) + shift;
        let mut random = Random::seeded(100 + index as u32);
        let freq = 440.
            * 2f64.powf((midi - 69.) / 12.)
            * 2f64.powf((tuning + random.normal() * 0.6) / 1200.);
        let mut t0 = interp(DECAY, midi);
        let mut thi = interp(TREBLE, midi);
        if self.harmonic {
            t0 *= 0.62;
            thi *= 0.55;
        }
        let st = interp(STIFFNESS, midi);
        let beta = (0.452 + random.normal() * 0.018).clamp(0.22, 0.48);
        let soft = 1. - self.velocity;
        let mut width =
            (0.00016 + 0.00070 * soft.powf(1.5)) * 2f64.powf(-(midi - 58.).max(0.) / 22.);
        if self.harmonic {
            width *= 1.7;
        }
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
    strings: &[i16],
    frames: u32,
    shift: f64,
    tuning: f64,
) -> Packet {
    let board = include_bytes!("../../model/soundboard.bin");
    let mut p = Packet(b"HARP".to_vec());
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
    for (i, event) in events.iter().enumerate() {
        event.write(&mut p, i, shift, tuning);
    }
    p
}
