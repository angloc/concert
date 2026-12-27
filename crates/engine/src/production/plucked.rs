//! Prepare the string loops, excitation and body for a string part.
mod bowed;
use super::super::preview::packet::Packet;
use concert_voice::Random;
use num_complex::Complex64;
use serde::Deserialize;
use std::f64::consts::{PI, TAU};

#[derive(Deserialize)]
pub(super) struct Instrument {
    #[serde(default)]
    pub tuning_cents: f64,
    #[serde(flatten)]
    pub family: Family,
    #[serde(default)]
    pluck: Option<Pluck>,
    register: Option<Register>,
}

#[derive(Deserialize)]
#[serde(tag = "family", rename_all = "lowercase")]
pub(super) enum Family {
    Harp {
        sympathetic_strings: Vec<i16>,
        body: Option<Box<Board>>,
    },
    Bowed(Box<bowed::Profile>),
    Guitar {
        body: Body,
    },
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

const SR: f64 = 44100.;

// Existing guitars share the original string curves. Older saved harp
// requests supplied only tuning and the list of sympathetic strings.
#[derive(Deserialize)]
struct Defaults {
    pluck: Pluck,
    register: Register,
    body: Board,
}
static DEFAULTS: std::sync::LazyLock<Defaults> = std::sync::LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../instruments/lever-harp/model.json"
    ))
    .expect("bundled lever harp profile")
});

#[derive(Deserialize)]
pub(super) struct Register {
    pub bass_limit: i16,
    pub split: i16,
    pub damping_limit: i16,
    pub ring_seconds: [f64; 3],
    hand_range: [f64; 2],
    release_width: [f64; 2],
    level_reference: [f64; 3],
    bass_noise_gain: f64,
    damper_seconds: [f64; 2],
    harmonic_scales: [f64; 3],
    decay_seconds: Vec<(f64, f64)>,
    treble_seconds: Vec<(f64, f64)>,
    stiffness: Vec<(f64, f64)>,
}

impl Instrument {
    pub(super) fn register(&self) -> &Register {
        self.register.as_ref().unwrap_or_else(|| &DEFAULTS.register)
    }
}
impl Register {
    fn validate(&self) -> Result<(), String> {
        for (name, curve) in [
            ("decay_seconds", &self.decay_seconds),
            ("treble_seconds", &self.treble_seconds),
            ("stiffness", &self.stiffness),
        ] {
            if curve.is_empty()
                || curve.windows(2).any(|w| w[0].0 >= w[1].0)
                || curve.iter().any(|&(pitch, v)| {
                    !(0. ..=127.).contains(&pitch)
                        || if name == "stiffness" {
                            v.abs() >= 1.
                        } else {
                            v <= 0.
                        }
                })
            {
                return Err(format!("invalid register.{name}"));
            }
        }
        if self.hand_range[1] <= self.hand_range[0] {
            return Err("invalid register.hand_range".into());
        }
        if self.release_width[1] <= 0.
            || self.level_reference[1..].iter().any(|&v| v <= 0.)
            || self.level_reference[0] >= f64::from(self.split)
            || self.damper_seconds[0] <= 0.
            || self.damper_seconds[1] < 0.
            || self.harmonic_scales.iter().any(|&v| v <= 0.)
            || self.ring_seconds.iter().any(|&v| v <= 0. || v > 16.)
        {
            return Err("invalid register scale or duration".into());
        }
        Ok(())
    }
}

#[derive(Deserialize)]
pub(super) struct Board {
    board_hp: [f64; 2],
    direct_hp: [f64; 2],
    direct_lp: [f64; 2],
    board_gain: f64,
    direct_gain: f64,
    sympathetic_gain: f64,
    hand_pan: [f64; 2],
    output_gain: f64,
    coupling: f64,
    sympathetic_decay: [f64; 2],
    modes: Vec<[f64; 4]>,
}

fn filter(p: &mut Packet, [hz, q]: [f64; 2], sign: f64) -> Result<(), String> {
    if hz <= 0. || hz >= SR / 2. || q <= 0. {
        return Err("invalid body filter".into());
    }
    let w = TAU * hz / SR;
    let alpha = w.sin() / (2. * q);
    let a = 1. + alpha;
    let b = (1. - sign * w.cos()) / 2. / a;
    p.numbers(&[b, 2. * sign * b, b, -2. * w.cos() / a, (1. - alpha) / a]);
    Ok(())
}

fn modes<const N: usize>(p: &mut Packet, rows: &[[f64; N]]) -> Result<(), String> {
    if rows.is_empty() {
        return Err("missing body.modes".into());
    }
    for (i, row) in rows.iter().enumerate() {
        let (hz, q) = (row[0], row[1]);
        if hz <= 0. || hz >= SR / 2. || q <= 0. {
            return Err(format!("invalid body.modes[{i}]"));
        }
        let w = TAU * hz / SR;
        let alpha = w.sin() / (2. * q);
        let a = 1. + alpha;
        let mut c = [alpha / a, 2. * w.cos() / a, (1. - alpha) / a, row[2], 0.];
        if let Some(&right) = row.get(3) {
            // Match the original stereo bank's 9/12 significant digits.
            c[4] = right;
            for (v, precision) in c.iter_mut().zip([8, 11, 11]) {
                *v = format!("{v:.precision$e}").parse().unwrap();
            }
        }
        p.numbers(&c);
    }
    Ok(())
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
        filter(p, [low, 0.7], -1.)?;
        filter(p, [high, 0.7], 1.)?;
        modes(p, &self.modes)
    }
}

impl Board {
    fn write(&self, p: &mut Packet, frames: u32, events: u32, strings: u32) -> Result<(), String> {
        if self.hand_pan.iter().any(|v| v.abs() > 1.)
            || self.sympathetic_decay.iter().any(|&v| v <= 0.)
        {
            return Err("invalid harp body pan or decay".into());
        }
        p.0.extend(b"HRP2");
        p.numbers(&[
            self.board_gain,
            self.direct_gain,
            self.sympathetic_gain,
            self.output_gain,
        ]);
        p.numbers(&self.hand_pan);
        p.words(&[frames, events, self.modes.len() as u32, strings]);
        filter(p, self.board_hp, -1.)?;
        filter(p, self.direct_hp, -1.)?;
        filter(p, self.direct_lp, 1.)?;
        modes(p, &self.modes)
    }
}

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
#[derive(Clone, Copy, Default)]
pub(super) struct Stroke {
    pub slur: bool,
    pub direction: f64,
    pub open: bool,
    pub short: bool,
    pub controls: super::player::Controls,
}
#[derive(Clone, Copy)]
pub(super) struct Event {
    pub stroke: Option<Stroke>,
    pub time: f64,
    pub midi: i16,
    pub velocity: f64,
    pub harmonic: bool,
    pub duration: f64,
}
const PICK_LEAD: f64 = 0.016;
const DECAY_TAIL: f64 = 0.55;
impl Event {
    pub(super) fn joins(&self, next: &Self) -> bool {
        self.stroke.is_some_and(|s| !s.short)
            && next.time <= self.time + self.duration + 1e-6
            && next
                .stroke
                .is_some_and(|s| s.slur && s.direction == 0. && !s.short)
    }

    fn write(
        &self,
        packet: &mut Packet,
        seed: u32,
        shift: f64,
        instrument: &Instrument,
        pick: &Pluck,
    ) {
        let tuning = instrument.tuning_cents;
        let r = instrument.register();
        let split = f64::from(r.split);
        let [reference, bass_scale, treble_scale] = r.level_reference;
        let midi = f64::from(self.midi) + shift;
        let mut random = Random::seeded(seed);
        let freq = 440.
            * 2f64.powf((midi - 69.) / 12.)
            * 2f64.powf((tuning + random.normal() * 0.6) / 1200.);
        let mut t0 = interp(&r.decay_seconds, midi) * pick.decay_scale;
        let mut thi = interp(&r.treble_seconds, midi) * pick.decay_scale;
        if self.harmonic {
            t0 *= r.harmonic_scales[0];
            thi *= r.harmonic_scales[1];
        }
        let st = interp(&r.stiffness, midi);
        // A fixed pick position consumes no random draw in the reference stream.
        let beta = if pick.spread == 0. {
            pick.position
        } else {
            (pick.position + random.normal() * pick.spread).clamp(0.22, 0.48)
        };
        let soft = 1. - self.velocity;
        let mut width = (0.00016 + 0.00070 * soft.powf(1.5))
            * 2f64.powf(-(midi - r.release_width[0]).max(0.) / r.release_width[1]);
        if self.harmonic {
            width *= r.harmonic_scales[2];
        }
        width *= pick.release_scale;
        let amp = 10f64.powf((-27. + 27. * self.velocity) / 20.)
            * 2f64.powf(-(midi - split).max(0.) / treble_scale)
            * 2f64.powf((reference - midi.min(split)) / bass_scale);
        let det = 0.2 + (0.45 - 0.2) * random.uniform();
        let f1 = freq * 2f64.powf(det / 1200.);
        let release = r.damper_seconds[0]
            + r.damper_seconds[1] * ((split - midi) / (split - reference)).max(0.);
        let gain =
            (10f64.powf(-3. / (freq * release)) / 10f64.powf(-3. / (freq * t0))).clamp(0.45, 1.);
        let pre = (PICK_LEAD * SR) as u32;
        let pan = ((f64::from(self.midi) - r.hand_range[0]) / (r.hand_range[1] - r.hand_range[0]))
            .clamp(0., 1.)
            * PI
            / 2.;
        packet.words(&[((self.time * SR) as i32).saturating_sub(pre as i32) as u32]);
        packet.numbers(&[pan.cos(), pan.sin()]);
        packet.words(&[
            ((self.duration + DECAY_TAIL) * SR) as u32,
            (self.duration * SR) as u32,
            pre,
        ]);
        packet.numbers(&[gain]);
        let count = (0.030 * SR) as usize;
        packet.words(&[count as u32]);
        let omega = TAU * (1700. + 900. * random.uniform()) / SR;
        let alpha = omega.sin() / 1.6;
        let a0 = 1. + alpha;
        let ng = amp
            * (0.018 + 0.02 * (1. - soft))
            * if midi > f64::from(r.bass_limit) {
                1.
            } else {
                r.bass_noise_gain
            };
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
    mut parts: Vec<super::player::Playing>,
    instrument: &Instrument,
    frames: u32,
    shift: f64,
) -> Result<Packet, String> {
    if let [one] = parts.as_slice() {
        return single(one, instrument, frames, shift);
    }
    // Bound synthesis to each phrase plus the pick lead and decay. The
    // mixer sums overlapping tails before the section is quantised.
    let mut packet = Packet(b"SEC1".to_vec());
    for part in &mut parts {
        let start = ((part.notes.first().map_or(0., |e| e.time) - PICK_LEAD) * SR)
            .floor()
            .clamp(0., f64::from(frames - 1)) as u32;
        let end = part
            .notes
            .iter()
            .map(|e| e.time + e.duration)
            .fold(0., f64::max);
        let stop = ((end + DECAY_TAIL) * SR)
            .ceil()
            .clamp(f64::from(start + 1), f64::from(frames)) as u32;
        for e in &mut part.notes {
            e.time -= f64::from(start) / SR;
        }
        let layer = single(part, instrument, stop - start, shift)?;
        packet.words(&[start, layer.0.len() as u32]);
        packet.0.extend(layer.0);
    }
    Ok(packet)
}

fn single(
    playing: &super::player::Playing,
    instrument: &Instrument,
    frames: u32,
    shift: f64,
) -> Result<Packet, String> {
    let events = &playing.notes;
    let r = instrument.register();
    r.validate()?;
    let pick = match (&instrument.pluck, &instrument.family) {
        (Some(pick), _) => pick,
        (None, Family::Harp { .. } | Family::Bowed(_)) => &DEFAULTS.pluck,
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
        Family::Bowed(profile) => {
            return profile.packet(playing, frames, shift, instrument, pick);
        }
        Family::Guitar { body } => body.write(&mut p, frames, events.len() as u32)?,
        Family::Harp {
            sympathetic_strings: strings,
            body,
        } => {
            if strings.iter().any(|note| !(0..=127).contains(note)) {
                return Err("invalid sympathetic_strings pitch".into());
            }
            let tuning = instrument.tuning_cents;
            let board = body.as_deref().unwrap_or_else(|| &DEFAULTS.body);
            board.write(&mut p, frames, events.len() as u32, strings.len() as u32)?;
            let mut random = Random::seeded(3);
            for (i, &note) in strings.iter().enumerate() {
                let midi = f64::from(note) + shift;
                let freq = 440.
                    * 2f64.powf((midi - 69.) / 12.)
                    * 2f64.powf((tuning + random.normal() * 1.2) / 1200.);
                let (n, filter) = design(
                    freq,
                    interp(&r.decay_seconds, midi) * board.sympathetic_decay[0],
                    interp(&r.treble_seconds, midi) * board.sympathetic_decay[1],
                    interp(&r.stiffness, midi),
                );
                let pan = -0.7 + 1.4 * i as f64 / (strings.len() - 1).max(1) as f64;
                p.words(&[n as u32]);
                p.numbers(&filter);
                p.numbers(&[
                    board.coupling * (freq / 220.).powf(0.3),
                    (0.5 * (1. - pan)).sqrt(),
                    (0.5 * (1. + pan)).sqrt(),
                ]);
            }
        }
    }
    let seed = if matches!(instrument.family, Family::Guitar { .. }) {
        517
    } else {
        100
    };
    for (i, event) in events.iter().enumerate() {
        event.write(&mut p, seed + i as u32, shift, instrument, pick);
    }
    Ok(p)
}
