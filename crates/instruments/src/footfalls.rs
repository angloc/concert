//! Heel and toe excite damped ground modes and a short rustle of grass.
use super::{Packet, RATE, Stereo, biquad, place};
use concert_voice::Random;
use std::f64::consts::TAU;

const SR: f64 = RATE as f64;
const LENGTH: usize = RATE * 3 / 4;

pub(super) struct Footfalls {
    frames: usize,
    modes: [[f64; 5]; 4],
    filters: [[f64; 5]; 4],
    steps: Vec<(i32, f64)>,
}

impl Footfalls {
    pub(super) fn decode(mut input: Packet<'_>) -> Result<Self, &'static str> {
        let frames = input.count()?;
        if !(1..=super::SEGMENT + super::TAIL).contains(&frames) {
            return Err("invalid footfall duration");
        }
        let mut modes = [[0.; 5]; 4];
        let mut filters = [[0.; 5]; 4];
        for row in modes.iter_mut().chain(&mut filters) {
            *row = input.numbers()?;
        }
        let mut steps = Vec::new();
        while !input.0.is_empty() {
            steps.push((i32::from_le_bytes(input.take()?), input.number()?));
        }
        Ok(Self {
            frames,
            modes,
            filters,
            steps,
        })
    }

    pub(super) fn render(&self) -> Stereo {
        let mut output: Stereo = std::array::from_fn(|_| vec![0.; self.frames]);
        for (i, &(start, weight)) in self.steps.iter().enumerate() {
            if start >= self.frames as i32 || start <= -(LENGTH as i32) || weight == 0. {
                continue;
            }
            let sound = self.step(weight, 900 + i as u32);
            for (side, channel) in output.iter_mut().enumerate() {
                let balance = if i % 2 == side { 0.96 } else { 1.04 };
                place(channel, &sound, start, |value| 1.35 * balance * value);
            }
        }
        output
    }

    fn step(&self, weight: f64, seed: u32) -> Vec<f64> {
        let mut rng = Random::seeded(seed);
        let mut out = vec![0.; LENGTH];
        for [at, from, to, decay, gain] in self.modes {
            let from = from * (0.95 + 0.1 * rng.uniform());
            let at = at + 0.012 * rng.uniform();
            let mut phase = 0.;
            for (i, y) in out.iter_mut().enumerate().skip((at * SR) as usize) {
                let t = i as f64 / SR - at;
                let hz = to + (from - to) * (-t / 0.05).exp();
                phase += TAU * hz / SR;
                *y += gain * weight * phase.sin() * (-t / decay).exp() * smooth(t / 0.024);
            }
        }
        let mut grass: Vec<_> = (0..LENGTH).map(|_| rng.normal()).collect();
        let [band, low, soil, high] = self.filters;
        biquad(&mut grass, band);
        biquad(&mut grass, low);
        for (i, (y, noise)) in out.iter_mut().zip(grass).enumerate() {
            let t = i as f64 / SR;
            let heel = smooth(t / 0.02) * (-t / 0.05).exp();
            let toe = (t - 0.17).max(0.);
            *y += noise * 0.05 * weight * (heel + 0.7 * smooth(toe / 0.03) * (-toe / 0.07).exp());
        }
        biquad(&mut out, soil);
        biquad(&mut out, high);
        out
    }
}

fn smooth(x: f64) -> f64 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
