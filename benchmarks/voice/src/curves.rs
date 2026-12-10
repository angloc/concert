//! Sample saved gesture envelopes on the voice's variable tract clock.

use std::f64::consts::{PI, TAU};

use crate::acoustics::{Articulation, IMPEDANCE, RHO, SECTIONS, SOUND};
use crate::source::Random;
use crate::{FRAME, Frame, KERNEL_PHASES, KERNEL_TAPS, Packet, Settings};

pub(super) enum Curve {
    Moves(f64, Vec<[f64; 4]>),
    Bumps(u32, f64, Vec<[f64; 6]>),
}

impl Curve {
    fn decode(packet: &mut Packet<'_>) -> Result<Self, &'static str> {
        let [mode, count] = packet.u32s()?;
        let [rest] = packet.f64s()?;
        match mode {
            0 => Ok(Self::Moves(rest, packet.rows(count as usize)?)),
            1..=3 => Ok(Self::Bumps(mode, rest, packet.rows(count as usize)?)),
            _ => Err("invalid gesture curve"),
        }
    }

    pub(crate) fn sample(&self, times: &[f64]) -> Vec<f64> {
        let (mut first, mut next) = (0, 0);
        match self {
            Self::Moves(rest, moves) => {
                let mut base = *rest;
                times
                    .iter()
                    .map(|&t| {
                        while next < moves.len() && moves[next][0] <= t {
                            next += 1;
                        }
                        while first < next && t - moves[first][0] > 11.0 * moves[first][3] {
                            base = moves[first][2];
                            first += 1;
                        }
                        let mut value = base;
                        for &[start, _, target, tau] in &moves[first..next] {
                            let u = (t - start) / tau;
                            value += (target - value) * (1.0 - (1.0 + u) * (-u).exp());
                        }
                        value
                    })
                    .collect()
            }
            Self::Bumps(mode, rest, bumps) => times
                .iter()
                .map(|&t| {
                    while next < bumps.len() && bumps[next][0] <= t {
                        next += 1;
                    }
                    while first < next && bumps[first][3] <= t {
                        first += 1;
                    }
                    let mut value = *rest;
                    for &[r0, r1, f0, f1, target, power] in &bumps[first..next] {
                        if t >= f1 {
                            continue;
                        }
                        let u = if t < r1 {
                            (t - r0) / (r1 - r0)
                        } else if t < f0 {
                            1.0
                        } else {
                            (f1 - t) / (f1 - f0)
                        };
                        let weight = if *mode == 1 && t >= f0 {
                            u.powf(power)
                        } else {
                            u * u * u * (10.0 - u * (15.0 - 6.0 * u))
                        };
                        let y = rest + (target - rest) * weight;
                        value = match mode {
                            1 => value.min(y),
                            2 => value.max(y),
                            _ => value * y,
                        };
                    }
                    value
                })
                .collect(),
        }
    }
}

fn noise(random: &mut Random, count: usize, cutoff: f64, amplitude: f64) -> Vec<f64> {
    let a = 1.0 - (-TAU * cutoff * 0.001).exp();
    let gain = amplitude / (a / 2.0).sqrt() / 0.72;
    let (mut x, mut y) = (0.0, 0.0);
    (0..count)
        .map(|_| {
            x += a * (random.normal() - x);
            y += a * (x - y);
            y * gain
        })
        .collect()
}

fn lerp(track: &[f64], x: f64) -> f64 {
    let i = x as usize;
    if x <= -1.0 {
        return track[0];
    }
    if i >= track.len() - 1 {
        return track[track.len() - 1];
    }
    track[i] + (track[i + 1] - track[i]) * (x - i as f64)
}

pub(super) struct Performance {
    pub(crate) first: u32,
    pub(crate) rate: f64,
    pub(crate) points: Vec<[f64; 4]>,
}

impl Performance {
    pub(super) fn vowel_pitch(&self, start: f64, end: f64) -> f64 {
        let index = |time: f64| {
            let i = (time * self.rate) as i64 - i64::from(self.first);
            (i.max(0) as usize).min(self.points.len())
        };
        let mut pitch: Vec<_> = self
            .points
            .get(index(start)..index(end))
            .unwrap_or_default()
            .iter()
            .map(|point| point[0])
            .filter(|&f| f > 60.0)
            .collect();
        pitch.sort_by(f64::total_cmp);
        pitch
            .get((pitch.len() as f64 * 0.6) as usize)
            .copied()
            .unwrap_or(0.0)
    }

    pub(crate) fn retimed(&self, edit: &crate::edit::EditClock) -> Self {
        let first = (edit.forward(f64::from(self.first) / self.rate) * self.rate)
            .floor()
            .max(0.0) as u32;
        let end = (edit
            .forward((f64::from(self.first) + self.points.len() as f64 - 1.0) / self.rate)
            * self.rate)
            .ceil() as u32;
        let points = (first..=end.max(first + 1))
            .map(|k| self.at(edit.inverse(f64::from(k) / self.rate)))
            .collect();
        Self {
            first,
            rate: self.rate,
            points,
        }
    }

    fn at(&self, time: f64) -> [f64; 4] {
        let x = time * self.rate;
        let i = x as i64 - i64::from(self.first);
        if i < 0 {
            return self.points[0];
        }
        let i = i as usize;
        if i >= self.points.len() - 1 {
            return self.points[self.points.len() - 1];
        }
        let u = x - x.trunc();
        std::array::from_fn(|k| self.points[i][k] + (self.points[i + 1][k] - self.points[i][k]) * u)
    }
}

struct FrameClock {
    times: Vec<f64>,
    periods: Vec<f64>,
    pitch_height: Vec<f64>,
}

fn frame_clock(
    start: f64,
    stop: f64,
    scale: f64,
    curves: &[Curve],
    performance: &Performance,
    random: &mut Random,
) -> Result<FrameClock, &'static str> {
    if !(0.001..=120.0).contains(&(stop - start)) {
        return Err("invalid gesture clock");
    }
    let count = ((stop - start) * 1000.0) as usize + 4;
    let grid: Vec<_> = (0..count).map(|i| start + i as f64 * 0.001).collect();
    let lip = curves[0].sample(&grid);
    let larynx = curves[1].sample(&grid);
    let wobble = noise(random, count, 1.5, 0.02);
    let mut previous = None;
    let pitch_height: Vec<_> = grid
        .iter()
        .map(|&time| {
            let f = performance.at(time)[0];
            let f = if f > 60.0 {
                f
            } else {
                previous.unwrap_or(200.0)
            };
            let z = previous.map_or(f, |z| z + 0.02 * (f - z));
            previous = Some(z);
            (-0.030 * 12.0 * (z / 196.0_f64).log2()).clamp(-0.22, 0.20)
        })
        .collect();

    let (mut times, mut periods) = (Vec::with_capacity(count), Vec::with_capacity(count));
    let mut time = start;
    while time < stop {
        let x = (time - start) * 1000.0;
        let length =
            16.3 + lerp(&lip, x) + lerp(&larynx, x) + lerp(&wobble, x) + lerp(&pitch_height, x);
        let period = scale * length / (SECTIONS as f64 * SOUND);
        if !(1e-6..=0.001).contains(&period) {
            return Err("invalid tract period");
        }
        times.push(time);
        periods.push(period);
        time += FRAME as f64 * period;
    }
    times.push(time);
    periods.push(*periods.last().ok_or("empty gesture clock")?);
    Ok(FrameClock {
        times,
        periods,
        pitch_height,
    })
}

struct PhraseMotion {
    config: [f64; 15],
    nuclei: Vec<[f64; 7]>,
    breaths: Vec<[f64; 3]>,
    curves: Vec<Curve>,
    performance: Performance,
}

impl PhraseMotion {
    fn sample(
        &self,
        source: &Settings,
        scale: f64,
        random: &mut Random,
    ) -> Result<(Vec<Frame>, Vec<[f64; 21]>), &'static str> {
        let [
            start,
            _,
            transpose,
            vibrato,
            flutter,
            amplitude_flutter,
            amplitude_modulation,
            tune,
            unstable_at,
            ramp,
            cents,
            amplitude,
            unstable_breath,
            long_decay,
            long_breath,
        ] = self.config;
        let FrameClock {
            times,
            periods,
            pitch_height,
        } = frame_clock(
            start,
            source.stop,
            scale,
            &self.curves,
            &self.performance,
            random,
        )?;
        let count = times.len();
        let mut tracks: Vec<_> = self
            .curves
            .iter()
            .map(|curve| curve.sample(&times))
            .collect();
        for (key, amp, cutoff) in [
            (2, 0.045, 1.6),
            (3, 0.045, 2.0),
            (4, 0.045, 2.0),
            (5, 0.045, 1.4),
            (8, 0.055, 1.8),
            (9, 0.022, 2.2),
        ] {
            for (value, drift) in tracks[key]
                .iter_mut()
                .zip(noise(random, count, cutoff, amp))
            {
                *value += drift;
            }
        }
        let mut performance: Vec<_> = times.iter().map(|&t| self.performance.at(t)).collect();
        let first = performance
            .iter()
            .find(|p| p[0] > 60.0)
            .map_or(200.0, |p| p[0]);
        let mut last = first;
        for (i, p) in performance.iter_mut().enumerate() {
            if p[0] < 60.0 {
                p[0] = if i > (count - 1) / 2 { last } else { first };
            } else {
                last = p[0];
            }
        }
        if transpose != 0.0 {
            let factor = 2.0_f64.powf(transpose / 12.0);
            for p in &mut performance {
                p[0] *= factor;
            }
        }
        if vibrato != 0.0 {
            for (p, &t) in performance.iter_mut().zip(&times) {
                p[0] *= 2.0_f64.powf(vibrato * (TAU * 5.3 * t).sin() / 12.0);
            }
        }
        if flutter != 0.0 {
            for (p, x) in performance
                .iter_mut()
                .zip(noise(random, count, 5.0, flutter))
            {
                p[0] *= 2.0_f64.powf(x / 1200.0);
            }
        }
        if ramp > 0.0 {
            let pitch = noise(random, count, 5.5, cents);
            let level = noise(random, count, 5.5, amplitude);
            for (i, p) in performance.iter_mut().enumerate() {
                let u = ((times[i] - unstable_at) / ramp).clamp(0.0, 1.0);
                p[0] *= 2.0_f64.powf(pitch[i] * u / 1200.0);
                p[1] += level[i] * u;
                p[3] = (p[3] + unstable_breath * u).min(0.95);
            }
        }
        if amplitude_flutter != 0.0 {
            for (p, x) in performance
                .iter_mut()
                .zip(noise(random, count, 4.0, amplitude_flutter))
            {
                p[1] += x;
            }
        }
        if amplitude_modulation != 0.0 {
            for (p, &t) in performance.iter_mut().zip(&times) {
                p[1] += amplitude_modulation * (TAU * 1.3 * t).sin();
            }
        }
        if tune != 0.0 {
            for &[a, b, _, _, f1, sensitivity, room] in &self.nuclei {
                if sensitivity <= 0.0 {
                    continue;
                }
                for (i, &t) in times.iter().enumerate() {
                    if t < a - 0.05 || t > b + 0.05 {
                        continue;
                    }
                    let u = 1.0 - if t < a { a - t } else { (t - b).max(0.0) } / 0.05;
                    let need = tune * performance[i][0] * scale;
                    let jaw = ((need - f1) / sensitivity).clamp(0.0, room.min(0.50));
                    tracks[2][i] += smooth(u) * jaw;
                }
            }
        }
        let mut frames = Vec::with_capacity(count);
        let mut articulation = Vec::with_capacity(count);
        let mut nucleus = 0;
        for (i, &t) in times.iter().enumerate() {
            let [pitch, level, mut tension, mut breath] = performance[i];
            let aero_breath = breath;
            let (mut inhale, mut phonation) = (0.0, 1.0);
            for &[a, b, depth] in &self.breaths {
                if a < t && t < b {
                    inhale = depth * (PI * ((t - a) / (b - a)).powf(0.75)).sin().powf(1.2);
                }
                if a > source.onset && a - 0.05 < t && t < b + 0.05 {
                    phonation = smooth(
                        ((a - 0.03 - t) / 0.02)
                            .max((t - b - 0.03) / 0.02)
                            .clamp(0.0, 1.0),
                    );
                }
            }
            while nucleus + 1 < self.nuclei.len() && t >= self.nuclei[nucleus + 1][0] - 0.02 {
                nucleus += 1;
            }
            let [a, b, _, weak, ..] = self.nuclei[nucleus];
            let mut arc = 0.0;
            if t >= a - 0.02 {
                let duration = (b - a).max(0.12);
                let u = (t - a) / duration;
                let attack = (0.35 * duration).min(0.13);
                let z = smooth(((t - a + 0.02) / attack).clamp(0.0, 1.0));
                arc = -3.2 * (1.0 - z);
                if u > 0.6 {
                    let w = ((u - 0.6) / 0.4).min(1.0);
                    arc -= 2.2 * w * w;
                }
                if duration > 0.5 {
                    arc += 1.3 * (PI * u.clamp(0.0, 1.0).powf(0.8)).sin();
                }
                arc += if weak != 0.0 { -0.8 } else { 0.5 };
                if nucleus + 1 == self.nuclei.len() && duration > 2.3 {
                    let w = ((u - 0.30) / 0.70).clamp(0.0, 1.0);
                    let w = smooth(w) * 0.7 + w * 0.3;
                    arc -= long_decay * w;
                    if u <= 1.02 {
                        breath = (breath + long_breath * w).min(0.95);
                        tension = (tension - 0.18 * w).max(0.05);
                    }
                }
            }
            frames.push(Frame::from([
                t,
                periods[i],
                pitch,
                level,
                tension,
                breath,
                0.0,
                0.0,
                tracks[21][i],
                tracks[22][i],
                inhale,
                phonation,
                0.0,
                0.0,
                0.0,
                arc,
            ]));
            let mut row = [0.0; 21];
            row[0] = aero_breath;
            for track in 2..21 {
                row[track - 1] = tracks[track][i];
            }
            row[20] = tracks[1][i] + lerp(&pitch_height, (t - start) * 1000.0);
            articulation.push(row);
        }
        Ok((frames, articulation))
    }
}

fn smooth(u: f64) -> f64 {
    u * u * (3.0 - 2.0 * u)
}

pub(super) struct Prepared {
    pub frames: Vec<Frame>,
    pub articulation: Articulation,
    pub nose: [f64; 47],
    pub kernel: Vec<[f64; KERNEL_TAPS]>,
    pub nuclei: Vec<[f64; 3]>,
}

impl Prepared {
    pub(super) fn decode(
        packet: &mut Packet<'_>,
        source: &mut Settings,
        count: usize,
        random: &mut Random,
        from_phonemes: bool,
        replan: Option<(&[u8], &crate::edit::EditClock)>,
    ) -> Result<Self, &'static str> {
        let mut settings: [f64; 9] = packet.f64s()?;
        let saved_model = if from_phonemes {
            None
        } else {
            Some((packet.f64s()?, packet.rows(6)?))
        };
        let mut config: [f64; 15] = packet.f64s()?;
        let saved_nuclei: Vec<[f64; 7]> = if from_phonemes {
            Vec::new()
        } else {
            packet.rows(count)?
        };
        let [first, samples, breath_count] = packet.u32s()?;
        if config[1] <= 0.0 || samples < 2 {
            return Err("invalid phrase performance");
        }
        let points = packet.rows(samples as usize)?;
        let mut breaths: Vec<[f64; 3]> = packet.rows(breath_count as usize)?;
        let mut performance = Performance {
            first,
            rate: config[1],
            points,
        };
        if let Some((_, clock)) = replan {
            performance = performance.retimed(clock);
            for [a, b, _] in &mut breaths {
                *a = clock.forward(*a);
                *b = clock.forward(*b);
            }
        }
        let (curves, nuclei) = if from_phonemes {
            let (score, bounds) = crate::gestures::Score::decode(packet, &performance, replan)?;
            if score.nuclei.len() != count {
                return Err("gesture score and packet disagree on the nucleus count");
            }
            if let Some(crate::gestures::Bounds {
                onset,
                end,
                initial_f,
            }) = bounds
            {
                source.onset = onset;
                source.end = end;
                source.stop = end + 0.42;
                config[0] = breaths.first().map_or(onset, |b| b[0]) - 0.10;
                settings[8] = f64::from(initial_f);
            }
            (score.curves, score.nuclei)
        } else {
            let curves = (0..23)
                .map(|_| Curve::decode(packet))
                .collect::<Result<Vec<_>, _>>()?;
            (curves, saved_nuclei)
        };
        let motion = PhraseMotion {
            config,
            breaths,
            curves,
            nuclei,
            performance,
        };
        let (nose_area, tables) = match saved_model {
            Some(model) => model,
            None => (packet.f64s()?, packet.rows(6)?),
        };
        let (frames, rows) = motion.sample(source, settings[0], random)?;
        let period = frames[0].period;
        Ok(Self {
            frames,
            articulation: Articulation {
                rows,
                settings,
                nasal_area: nose_area[..7].try_into().unwrap(),
                tables: tables.into_boxed_slice(),
            },
            nose: nose_constants(period, &nose_area),
            kernel: resampling_kernel(period),
            nuclei: motion
                .nuclei
                .into_iter()
                .map(|[a, b, level, ..]| [a, b, level])
                .collect(),
        })
    }
}

fn nose_constants(period: f64, areas: &[f64; 30]) -> [f64; 47] {
    let mut nose = [0.0; 47];
    for i in 1..30 {
        nose[i] = (areas[i - 1] - areas[i]) / (areas[i - 1] + areas[i]);
    }
    let y = areas[29] / IMPEDANCE;
    let g = y * 0.694;
    let q = period * 3.0 * PI * (PI * areas[29]).sqrt() / (8.0 * RHO);
    let d = 1.0 / (y + g + q);
    nose[30..34].copy_from_slice(&[(y - g - q) * d, d, q, y]);
    for (i, (f, r, l, a)) in [
        (480.0, 3.0, 0.006, areas[12]),
        (1150.0, 8.0, 0.009, areas[18]),
    ]
    .into_iter()
    .enumerate()
    {
        let c = 1.0 / ((TAU * f).powi(2) * l);
        let at = 34 + 4 * i;
        nose[at..at + 4].copy_from_slice(&[period / l, r, period / c, IMPEDANCE / (2.0 * a)]);
    }
    nose[42..].copy_from_slice(&[
        0.9925,
        0.15,
        1.0 - (-TAU * 3600.0 * period).exp(),
        1.0 - (-TAU * 700.0 * period).exp(),
        1.0 - (-TAU * 5500.0 * period).exp(),
    ]);
    nose
}

fn resampling_kernel(period: f64) -> Vec<[f64; KERNEL_TAPS]> {
    let cutoff = (2.0 * 19500.0 * period * 10000.0).round_ties_even() / 10000.0;
    (0..KERNEL_PHASES)
        .map(|phase| {
            let mut row: [f64; KERNEL_TAPS] = std::array::from_fn(|i| {
                let x = i as f64 - 25.0 - phase as f64 / 256.0;
                let sinc = if x.abs() < 1e-9 {
                    cutoff
                } else {
                    (PI * cutoff * x).sin() / (PI * x)
                };
                let z = x / 26.5;
                let window = if z.abs() < 1.0 {
                    0.42 + 0.5 * (PI * z).cos() + 0.08 * (TAU * z).cos()
                } else {
                    0.0
                };
                sinc * window
            });
            let sum: f64 = row.iter().sum();
            for x in &mut row {
                *x /= sum;
            }
            row
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_damped_moves_and_held_envelopes() {
        let times = [0.0, 0.5, 1.0, 2.0, 3.0];
        let moves = Curve::Moves(0.0, vec![[0.5, 1.0, 1.0, 0.1]]).sample(&times);
        assert_eq!(moves[0..2], [0.0, 0.0]);
        assert!((moves[2] - (1.0 - 6.0 * (-5.0_f64).exp())).abs() < 1e-15);
        assert_eq!(moves[3..], [1.0, 1.0]);
        let bumps = Curve::Bumps(2, 0.0, vec![[0.0, 1.0, 2.0, 3.0, 0.8, 2.2]]);
        assert_eq!(bumps.sample(&times), [0.0, 0.4, 0.8, 0.8, 0.0]);
    }
}
