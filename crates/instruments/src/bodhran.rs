//! Sum independent tipper strokes on the frame drum's resonant skin.
use super::{Packet, RATE, Stereo, add, biquad};
use concert_voice::Random;
use std::f64::consts::TAU;

const SR: f64 = RATE as f64;
pub(super) struct Drum {
    frames: usize,
    hz: f64,
    modes: Vec<[f64; 3]>,
    filters: [[f64; 5]; 2],
    hits: Vec<(i32, bool, f64)>,
}

impl Drum {
    pub(super) fn decode(mut input: Packet<'_>) -> Result<Self, &'static str> {
        let frames = input.count()?;
        let hz = input.number()?;
        let count = input.count()?;
        if frames == 0 || frames > super::SEGMENT + super::TAIL || count == 0 {
            return Err("invalid bodhran length or mode count");
        }
        let modes = (0..count)
            .map(|_| {
                let row = input.numbers::<3>()?;
                if hz <= 0. || row[0] <= 0. || row[2] <= 0. || hz * 1.04 * 1.12 * row[0] >= SR / 2.
                {
                    return Err("invalid bodhran resonance_hz or mode");
                }
                Ok(row)
            })
            .collect::<Result<_, _>>()?;
        let filters = [input.numbers()?, input.numbers()?];
        let mut hits = Vec::new();
        while !input.0.is_empty() {
            let start = i32::from_le_bytes(input.take()?);
            let damped = input.count()?;
            let velocity = input.number()?;
            if damped > 1 || !(0.0..=1.).contains(&velocity) {
                return Err("invalid bodhran hit");
            }
            hits.push((start, damped == 1, velocity));
        }
        Ok(Self {
            frames,
            hz,
            modes,
            filters,
            hits,
        })
    }

    pub(super) fn render(&self) -> Stereo {
        let mut output: Stereo = std::array::from_fn(|_| vec![0.; self.frames]);
        for (index, &(start, damped, velocity)) in self.hits.iter().enumerate() {
            let mut rng = Random::seeded(791 + index as u32);
            let scale = self.hz * (0.96 + 0.08 * rng.uniform()) * if damped { 1.12 } else { 1. };
            let loss = if damped { 0.38 } else { 1. };
            let mut attack: Vec<_> = (0..(0.027 * SR) as usize)
                .map(|_| 2. * rng.uniform() - 1.)
                .collect();
            for filter in self.filters {
                biquad(&mut attack, filter);
            }
            let len = (0.36 * loss * SR) as usize;
            let mut sound = vec![0.; len];
            for (i, sample) in sound.iter_mut().enumerate() {
                let t = i as f64 / SR;
                let skin: f64 = self
                    .modes
                    .iter()
                    .map(|[ratio, amplitude, decay]| {
                        amplitude * (TAU * scale * ratio * t).sin() * (-t / (decay * loss)).exp()
                    })
                    .sum();
                let tipper = attack.get(i).map_or(0., |a| 0.22 * a * (-t / 0.006).exp());
                let taper = ((len - 1 - i) as f64 / (0.02 * SR)).min(1.);
                *sample = (skin + tipper) * velocity * taper;
            }
            for (channel, gain) in output.iter_mut().zip([0.60, 0.80]) {
                add(channel, &sound, start, gain);
            }
        }
        output
    }
}
