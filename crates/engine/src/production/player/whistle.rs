//! Turn written attacks into pitch, breath and time since tonguing at 441 Hz.
use super::super::{CONTROL_RATE, Packet, SR, envelope, equalise, filter, midi_hz, smooth};
use super::{Direction, Passage};
use concert_voice::Random;
use serde::Deserialize;
use std::{f64::consts::TAU, sync::LazyLock};

#[derive(Deserialize)]
struct Model {
    harmonics: [[f64; 3]; 8],
    resonators: [[f64; 3]; 5],
    turbulence: f64,
    air: f64,
    band_pass: [f64; 2],
    peak: [f64; 3],
    low_pass: [f64; 2],
    high_pass: [f64; 2],
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Controls {
    b: Option<[f64; 3]>,
    tongue: Option<bool>,
    slide: f64,
    st: Option<f64>,
    cut: f64,
    vib: Option<f64>,
    rel: Option<f64>,
}

pub(super) struct Note {
    start: f64,
    duration: f64,
    pitch: f64,
    breath: [f64; 3],
    tongue: bool,
    controls: Controls,
}

impl Note {
    pub(super) fn new(
        start: f64,
        end: f64,
        midi: i16,
        level: f64,
        slur: bool,
        spec: Direction,
    ) -> Result<Self, String> {
        let controls: Controls = spec
            .controls
            .map(serde_json::from_value)
            .transpose()
            .map_err(|e| e.to_string())?
            .unwrap_or_default();
        let breath = controls.b.unwrap_or([level * 0.8, level, level * 0.8]);
        if breath.iter().any(|b| !(0.0..=1.).contains(b)) {
            return Err("invalid whistle breath".into());
        }
        if controls.st.is_some_and(|v| v <= 0.) {
            return Err("invalid whistle st".into());
        }
        if controls.rel.is_some_and(|v| v <= 0.) {
            return Err("invalid whistle rel".into());
        }
        if controls.vib.is_some_and(|v| v < 0.) {
            return Err("invalid whistle vib".into());
        }
        let mut duration = end - start;
        if let Some(places) = spec.duration_precision {
            let factor = 10f64.powi(i32::from(places));
            duration = (duration * factor).round_ties_even() / factor;
        }
        if !(0. < duration && duration <= super::MAX_SECONDS) {
            return Err("invalid whistle duration".into());
        }
        Ok(Self {
            start,
            duration,
            pitch: f64::from(midi),
            breath,
            tongue: controls.tongue.unwrap_or(!slur),
            controls,
        })
    }
}

pub(super) fn packet(phrases: Vec<Passage>, frames: u32, shift: f64) -> Result<Packet, String> {
    static MODEL: LazyLock<Model> = LazyLock::new(|| {
        serde_json::from_str(include_str!("../../../../../src/concert/band/whistle.json"))
            .expect("bundled whistle")
    });
    let mut p = Packet(b"WHI1".to_vec());
    p.words(&[frames]);
    for row in MODEL.harmonics.iter().chain(&MODEL.resonators) {
        p.numbers(row);
    }
    p.numbers(&[MODEL.turbulence, MODEL.air]);
    filter(&mut p, MODEL.band_pass, 0.)?;
    equalise(&mut p, MODEL.peak, false);
    filter(&mut p, MODEL.low_pass, 1.)?;
    filter(&mut p, MODEL.high_pass, -1.)?;
    for (index, phrase) in phrases.into_iter().enumerate() {
        let notes = phrase.wind;
        if !notes.is_empty() {
            controls(&mut p, &notes, shift, 70 + index as u32)?;
        }
    }
    Ok(p)
}

fn controls(p: &mut Packet, notes: &[Note], shift: f64, seed: u32) -> Result<(), String> {
    // Start the random streams before the attack, including for a pickup.
    let origin = notes[0].start - 0.25;
    let last = notes.last().unwrap();
    let span = last.start + last.duration + 0.2 - origin;
    if !(0.45..=super::MAX_SECONDS + 0.45).contains(&span)
        || notes.windows(2).any(|pair| pair[0].start >= pair[1].start)
    {
        return Err("invalid whistle phrase timing".into());
    }
    let count = (span * CONTROL_RATE) as u32;
    p.words(&[(origin * SR) as i32 as u32, seed, count]);
    let mut random = Random::seeded(seed);
    let mut phase = random.uniform() * TAU;
    let variation: Vec<_> = notes
        .iter()
        .map(|_| (4.5 + 0.7 * random.uniform(), 2.2 * random.normal()))
        .collect();
    let (mut fast, mut slow) = (0., 0.);
    let mut k = 0;
    for i in 0..count {
        let time = origin + f64::from(i) / CONTROL_RATE;
        while notes.get(k + 1).is_some_and(|next| time >= next.start) {
            k += 1;
        }
        let n = &notes[k];
        let c = &n.controls;
        let x = time - n.start;
        let remaining = n.duration - x;
        let mut pitch = n.pitch + shift;
        if !n.tongue && k > 0 {
            let prev = notes[k - 1].pitch + shift;
            pitch = prev + (pitch - prev) * smooth((x + 0.004) / 0.022);
        }
        fast += 0.10 * (random.normal() - fast);
        slow += 0.015 * (random.normal() - slow);
        let (rate, detune) = variation[k];
        let mut cents =
            detune + 5. * slow * 3. + 2. * fast + c.slide * (1. - smooth(x / c.st.unwrap_or(0.12)));
        if n.tongue && x >= 0. {
            cents -= 32. * (-x / 0.035).exp();
        }
        if (0.0..0.042).contains(&x) {
            pitch += c.cut;
        }
        let mut breath = envelope(n.breath, x / n.duration);
        if n.tongue {
            breath *= smooth((x + 0.012) / 0.06);
        }
        let legato = notes
            .get(k + 1)
            .is_some_and(|next| !next.tongue && next.start - (n.start + n.duration) < 0.02);
        if !legato {
            let release = smooth(remaining / c.rel.unwrap_or(0.12));
            breath *= release;
            cents -= 34. * (1. - release).powi(2);
        }
        phase += TAU * rate / CONTROL_RATE * (1. + 0.06 * slow);
        let vib =
            c.vib.unwrap_or(1.8) * smooth((x - 0.38) / 0.55) * smooth((remaining + 0.05) / 0.25);
        breath *= 1. + 0.10 * vib * phase.sin() + 0.035 * fast * 1.4 + 0.05 * slow * 2.;
        cents += 9.5 * vib * (phase - 0.5).sin();
        let frequency = midi_hz(pitch) * 2f64.powf(cents / 1200.);
        let onset = if n.tongue { x.max(0.) } else { 9. };
        p.numbers(&[frequency, breath.max(0.), onset]);
    }
    Ok(())
}
