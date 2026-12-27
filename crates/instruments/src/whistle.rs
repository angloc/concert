//! A breath-driven pipe. The upper modes speak before the fundamental.
//! The same pitch drives the resonators that colour turbulent air.
use super::{BLOCK, Packet, RATE, Stereo, add, biquad, resonate};
use concert_voice::Random;
use std::f64::consts::{FRAC_PI_2, TAU};

const SR: f64 = RATE as f64;
const N: f64 = BLOCK as f64;

pub(super) struct Pipe {
    frames: usize,
    harmonics: [[f64; 3]; 8],
    resonators: [[f64; 3]; 5],
    turbulence: f64,
    air: f64,
    band: [f64; 5],
    eq: [[f64; 5]; 3],
    phrases: Vec<Phrase>,
}
struct Phrase {
    start: i32,
    seed: u32,
    controls: Vec<[f64; 3]>,
}

impl Pipe {
    pub(super) fn decode(mut input: Packet<'_>) -> Result<Self, &'static str> {
        let frames = input.count()?;
        if frames == 0 || frames > super::SEGMENT + super::TAIL {
            return Err("invalid whistle length");
        }
        let mut harmonics = [[0.; 3]; 8];
        let mut resonators = [[0.; 3]; 5];
        for row in harmonics.iter_mut().chain(&mut resonators) {
            *row = input.numbers()?;
            if row[0] <= 0. || row[1] < 0. || row[2] < 0. {
                return Err("invalid whistle mode");
            }
        }
        let [turbulence, air] = input.numbers()?;
        let band = input.numbers()?;
        let eq = [input.numbers()?, input.numbers()?, input.numbers()?];
        let mut phrases = Vec::new();
        while !input.0.is_empty() {
            let start = i32::from_le_bytes(input.take()?);
            let seed = u32::from_le_bytes(input.take()?);
            let count = input.count()?;
            if count == 0 || count > (super::SEGMENT + super::TAIL) / BLOCK {
                return Err("invalid whistle phrase");
            }
            let mut controls = Vec::with_capacity(count);
            for _ in 0..count {
                let row = input.numbers::<3>()?;
                if row[0] <= 0. || row[0] * harmonics.len() as f64 >= SR / 2. {
                    return Err(
                        "whistle pitch out of range: check tuning_cents, transposition, slide and cut",
                    );
                }
                if row[1] < 0. || row[2] < 0. {
                    return Err("invalid whistle controls");
                }
                controls.push(row);
            }
            phrases.push(Phrase {
                start,
                seed,
                controls,
            });
        }
        Ok(Self {
            frames,
            harmonics,
            resonators,
            turbulence,
            air,
            band,
            eq,
            phrases,
        })
    }

    pub(super) fn render(&self) -> Stereo {
        let mut out: Stereo = std::array::from_fn(|_| vec![0.; self.frames]);
        let pan = 0.56 * FRAC_PI_2;
        for phrase in &self.phrases {
            let mut samples = self.play(phrase);
            for filter in self.eq {
                biquad(&mut samples, filter);
            }
            let end = samples.len() - 1;
            for i in 0..800.min(samples.len()) {
                let gain = i as f64 / 800.;
                samples[i] *= gain;
                samples[end - i] *= gain;
            }
            add(&mut out[0], &samples, phrase.start, pan.cos());
            add(
                &mut out[1],
                &samples,
                phrase.start.saturating_add(4),
                pan.sin(),
            );
        }
        out
    }

    fn play(&self, phrase: &Phrase) -> Vec<f64> {
        let mut random = Random::seeded(phrase.seed);
        let mut out = Vec::with_capacity(phrase.controls.len() * BLOCK);
        let mut phase = 0.;
        let mut level = [0.; 8];
        let rates = self.harmonics.map(|[lag, _, _]| 1. - (-N / SR / lag).exp());
        let mut history = [[0.; 2]; 5];
        let mut noise = [0.; 2];
        let mut air = [0.; 2];
        let mut previous = phrase.controls[0][0];
        let mut pressure = 0.;
        for &[f, b, on] in &phrase.controls {
            let next: [f64; 8] = std::array::from_fn(|h| {
                let [_, weight, power] = self.harmonics[h];
                let mut target = weight * b.powf(power);
                if on < 0.05 && h > 0 {
                    target *= 1. + 1.6 * (-on / 0.02).exp() * if h < 3 { 1. } else { 0.6 };
                }
                if on < 0.07 && h == 0 {
                    let x = (on / 0.05).min(1.);
                    target *= x * x * (3. - 2. * x) * 0.85 + 0.15;
                }
                level[h] + (target - level[h]) * rates[h]
            });
            let step: [f64; 8] = std::array::from_fn(|h| (next[h] - level[h]) / N);
            let chiff = if on < 0.25 { (-on / 0.028).exp() } else { 0. };
            let modes: [([f64; 3], f64); 5] = std::array::from_fn(|h| {
                let [q, gain, boost] = self.resonators[h];
                let hz = f * (h + 1) as f64 * (1. + 0.002 * h as f64);
                let w = TAU * hz / SR;
                let alpha = w.sin() / (2. * q);
                let a = 1. + alpha;
                (
                    [alpha / a, 2. * w.cos() / a, (1. - alpha) / a],
                    gain * (1. + boost * chiff),
                )
            });
            let turbulence = self.turbulence * b.powf(1.35) * (1. + 2.2 * chiff);
            let df = (f - previous) / N;
            let db = (turbulence - pressure) / N;
            for _ in 0..BLOCK {
                previous += df;
                phase += TAU * previous / SR;
                if phase > TAU {
                    phase -= TAU;
                }
                let sine = phase.sin();
                let mut sample = level[0] * sine;
                level[0] += step[0];
                for h in 1..level.len() {
                    level[h] += step[h];
                    if level[h] > 1e-5 {
                        sample += level[h] * (phase * (h + 1) as f64 + h as f64 * 0.7).sin();
                    }
                }
                pressure += db;
                let wind = (random.uniform() + random.uniform() - 1.)
                    * 1.7
                    * pressure
                    * (1. + 0.45 * sine);
                let delta = wind - noise[1];
                noise = [wind, noise[0]];
                for ((coefficients, gain), state) in modes.iter().zip(&mut history) {
                    sample += gain * resonate(state, *coefficients, delta);
                }
                let hiss = super::filter_sample(wind, self.band, &mut air);
                out.push(sample + self.air * hiss * (1. + 1.5 * chiff));
            }
            level = next;
            previous = f;
            pressure = turbulence;
        }
        out
    }
}
