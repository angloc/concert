//! Sustain a bank of reeds through changes in bag pressure and distant wind.
use super::{Packet, RATE, Stereo, add, biquad};
use concert_voice::Random;
use std::f64::consts::TAU;

const SR: f64 = RATE as f64;
const PRESSURE: usize = RATE / 100;
const DRIFT: usize = RATE / 20;

pub(super) struct Drones {
    frames: usize,
    partials: usize,
    formants: Vec<[f64; 3]>,
    low_pass: f64,
    tilt: f64,
    limit: f64,
    high_pass: [f64; 5],
    chords: Vec<Chord>,
}

struct Chord {
    start: i32,
    count: usize,
    seed: u32,
    reeds: Vec<[f64; 2]>,
    pressure: Vec<f64>,
}

impl Drones {
    pub(super) fn decode(mut input: Packet<'_>) -> Result<Self, &'static str> {
        let frames = input.count()?;
        let voices = input.count()?;
        let partials = input.count()?;
        let modes = input.count()?;
        if frames == 0
            || frames > super::SEGMENT + super::TAIL
            || voices == 0
            || modes == 0
            || !(1..=RATE / 2).contains(&partials)
        {
            return Err("invalid pipe model");
        }
        let formants = (0..modes)
            .map(|_| input.numbers())
            .collect::<Result<Vec<[f64; 3]>, _>>()?;
        let [low_pass, tilt, limit] = input.numbers()?;
        let high_pass = input.numbers()?;
        let mut chords = Vec::new();
        while !input.0.is_empty() {
            let start = i32::from_le_bytes(input.take()?);
            let count = input.count()?;
            let seed = u32::from_le_bytes(input.take()?);
            if count == 0 || count > super::SEGMENT + super::TAIL {
                return Err("invalid drone duration");
            }
            let reeds = (0..voices)
                .map(|_| input.numbers())
                .collect::<Result<Vec<[f64; 2]>, _>>()?;
            let pressure = input.samples(count.div_ceil(PRESSURE))?;
            chords.push(Chord {
                start,
                count,
                seed,
                reeds,
                pressure,
            });
        }
        Ok(Self {
            frames,
            partials,
            formants,
            low_pass,
            tilt,
            limit,
            high_pass,
            chords,
        })
    }

    pub(super) fn render(&self) -> Stereo {
        let mut output: Stereo = std::array::from_fn(|_| vec![0.; self.frames]);
        for chord in &self.chords {
            let mut rng = Random::seeded(chord.seed);
            let mut sound = vec![0.; chord.count];
            for &[hz, gain] in &chord.reeds {
                self.reed(&mut sound, hz, gain, &mut rng);
            }
            self.wind(&mut sound, &chord.pressure, &mut rng);
            biquad(&mut sound, self.high_pass);
            add(&mut output[0], &sound, chord.start, 0.40 * 0.17);
            add(
                &mut output[1],
                &sound,
                chord.start.saturating_add(330),
                0.62 * 0.17,
            );
        }
        output
    }

    fn reed(&self, out: &mut [f64], hz: f64, gain: f64, rng: &mut Random) {
        let fundamental = hz * 2f64.powf(rng.normal() / 1200.);
        let count = self.partials.min((self.limit / fundamental) as usize);
        let mut harmonics: Vec<_> = (1..=count)
            .map(|i| {
                let f = fundamental * i as f64;
                let level = (i as f64).powf(self.tilt)
                    * self
                        .formants
                        .iter()
                        .map(|[centre, q, weight]| {
                            weight / (1. + (q * (f / centre - centre / f)).powi(2)).sqrt()
                        })
                        .sum::<f64>();
                let (y, x) = (rng.uniform() * TAU).sin_cos();
                (x, y, f, level * gain)
            })
            .collect();
        // One drift value per reed, shared by all its partials. Rotate
        // continuously through block boundaries, renormalising every 50 ms.
        let mut drift = 0.;
        let mut sum = [0.; DRIFT];
        for block in out.chunks_mut(DRIFT) {
            drift += 0.25 * (rng.normal() - drift);
            let ratio = 2f64.powf(drift * 2.2 / 1200.);
            let samples = &mut sum[..block.len()];
            samples.fill(0.);
            for (x, y, hz, amplitude) in &mut harmonics {
                let (s, c) = (TAU * *hz * ratio / SR).sin_cos();
                for sample in samples.iter_mut() {
                    (*x, *y) = (*x * c - *y * s, *x * s + *y * c);
                    *sample += *amplitude * *y;
                }
                let norm = 1. / (*x * *x + *y * *y).sqrt();
                *x *= norm;
                *y *= norm;
            }
            for (sample, reed) in block.iter_mut().zip(samples) {
                *sample += *reed;
            }
        }
    }

    fn wind(&self, sound: &mut [f64], pressure: &[f64], rng: &mut Random) {
        let (mut a, mut b, mut c) = (0., 0., 0.);
        let gusts: Vec<_> = pressure
            .iter()
            .map(|_| {
                a += 0.012 * (rng.normal() - a);
                b += 0.02 * (a - b);
                c += 0.02 * (b - c);
                c
            })
            .collect();
        let peak = gusts.iter().map(|g| g.abs()).fold(1e-9, f64::max);
        let (mut y, mut z) = (0., 0.);
        for ((block, level), gust) in sound.chunks_mut(PRESSURE).zip(pressure).zip(gusts) {
            let wind = gust / peak;
            let gain = level * 10f64.powf(5. * wind / 20.);
            let alpha = 1. - (-TAU * (self.low_pass * (1. + 0.4 * wind)) / SR).exp();
            for sample in block {
                y += alpha * (*sample * gain - y);
                z += alpha * (y - z);
                *sample = z;
            }
        }
    }
}
