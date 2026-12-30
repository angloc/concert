//! Control-rate gain planning and stereo mastering.

use crate::{B, RATE, Stereo};

const BR: f64 = RATE as f64 / B as f64;
const HOP: usize = 4410;

pub type Filter = [f64; 5];

pub fn filter<const N: usize>(samples: &mut [f64], bank: &[Filter; N]) {
    filter_from(samples, bank, &mut [[0.; 2]; N]);
}

pub fn filter_from<const N: usize>(
    samples: &mut [f64],
    bank: &[Filter; N],
    state: &mut [[f64; 2]; N],
) {
    for (&[b0, b1, b2, a1, a2], history) in bank.iter().zip(state) {
        let [mut z1, mut z2] = *history;
        for x in samples.iter_mut() {
            let y = b0 * *x + z1;
            z1 = b1 * *x - a1 * y + z2;
            z2 = b2 * *x - a2 * y;
            *x = y;
        }
        *history = [z1, z2];
    }
}

fn mean_energy(samples: &[f64]) -> f64 {
    samples.iter().map(|x| x * x).sum::<f64>() / samples.len() as f64
}

fn envelope(samples: &[f64]) -> Vec<f64> {
    samples
        .chunks_exact(B)
        .map(|x| mean_energy(x).sqrt())
        .collect()
}

pub(super) fn db(level: f64) -> f64 {
    10.0_f64.powf(level / 20.0)
}

fn lufs(energy: f64) -> f64 {
    -0.691 + 10.0 * (energy + 1e-12).log10()
}

fn slide(values: &[f64], size: usize) -> impl Iterator<Item = f64> + '_ {
    (0..=values.len().saturating_sub(size))
        .map(move |i| values[i..(i + size).min(values.len())].iter().sum::<f64>() / size as f64)
}

fn integrated(energy: &[f64]) -> f64 {
    let gated: Vec<_> = slide(energy, 4).filter(|&x| lufs(x) > -70.0).collect();
    if gated.is_empty() {
        return -99.0;
    }
    let threshold = lufs(gated.iter().sum::<f64>() / gated.len() as f64) - 10.0;
    let (sum, n) = gated
        .into_iter()
        .filter(|&x| lufs(x) > threshold)
        .fold((0.0, 0), |(s, n), x| (s + x, n + 1));
    lufs(sum / n as f64)
}

fn follower(values: impl IntoIterator<Item = f64>, rise: f64, fall: f64) -> Vec<f64> {
    let up = 1.0 - (-1.0 / (rise * BR)).exp();
    let down = 1.0 - (-1.0 / (fall * BR)).exp();
    let mut state = None;
    values
        .into_iter()
        .map(|x| {
            let mut y = state.unwrap_or(x);
            y += (if x > y { up } else { down }) * (x - y);
            state = Some(y);
            y
        })
        .collect()
}

fn advance(values: &mut [f64], seconds: f64) {
    let lag = ((seconds * BR) as usize).min(values.len());
    let last = *values.last().unwrap();
    values.copy_within(lag.., 0);
    let length = values.len();
    values[length - lag..].fill(last);
}

pub fn gains(
    voice: &[f64],
    sibilant: &[f64],
    voice_k: &[f64],
    voice_presence: &[f64],
    band_presence: &[f64],
    target: f64,
) -> [Vec<f64>; 3] {
    let step = (HOP as f64 / B as f64).round() as usize;
    let powers: Vec<_> = voice_k.chunks_exact(B).map(mean_energy).collect();
    let sub: Vec<_> = powers
        .chunks_exact(step)
        .map(|x| x.iter().sum::<f64>() / step as f64)
        .collect();
    let g = db(target - integrated(&sub));
    let wide = envelope(voice);
    let ess = follower(envelope(sibilant).into_iter().map(|x| x * g), 0.002, 0.035);
    let full = follower(wide.iter().map(|x| x * g), 0.004, 0.09);
    let deess = follower(
        ess.into_iter().zip(full).map(|(h, f)| {
            let over = 20.0 * ((h + 1e-7) / (f + 2e-4)).log10() + 13.0;
            let level = 20.0 * (h + 1e-7).log10() + 38.0;
            db(-(0.62 * over.min(level).max(0.0)).min(8.0))
        }),
        0.030,
        0.0025,
    );
    let level = follower(wide.iter().map(|x| (x * g).powi(2)), 0.012, 0.060);
    let mut reduction = follower(
        level.into_iter().map(|p| {
            let d = 10.0 * (p + 1e-10).log10() + 21.0;
            if d <= -6.0 {
                0.0
            } else if d < 6.0 {
                0.5 * (d + 6.0).powi(2) / 24.0
            } else {
                0.5 * d
            }
        }),
        0.018,
        0.22,
    );
    advance(&mut reduction, 0.006);
    let compression: Vec<_> = reduction.into_iter().map(|r| g * db(1.6 - r)).collect();
    let eb = follower(envelope(band_presence), 0.10, 0.35);
    let ev = follower(
        envelope(voice_presence)
            .into_iter()
            .zip(&compression)
            .map(|(p, c)| p * c),
        0.04,
        0.22,
    );
    let mut active = follower(
        ev.iter().map(|x| {
            if 20.0 * (x + 1e-8).log10() > -46.0 {
                1.0
            } else {
                0.0
            }
        }),
        0.10,
        0.55,
    );
    let mut need = follower(
        ev.into_iter().zip(eb).zip(&active).map(|((v, b), a)| {
            ((9.0 - 20.0 * ((v + 1e-6) / (b + 1e-6)).log10()) / 7.0).clamp(0.0, 1.0) * a
        }),
        0.30,
        0.80,
    );
    advance(&mut need, 0.22);
    advance(&mut active, 0.10);
    let gv = compression
        .into_iter()
        .zip(&need)
        .map(|(c, n)| c * db(1.5 * n))
        .collect();
    let gb = active
        .into_iter()
        .zip(need)
        .map(|(a, n)| db(-(1.4 * a + 2.0 * n)))
        .collect();
    [gv, deess, gb]
}

/// Interpolate gain over each 64-sample block.
pub fn apply(samples: &mut [f64], gains: &[f64], mut previous: f64) {
    for (i, block) in samples.chunks_mut(B).enumerate() {
        let gain = gains.get(i).copied().unwrap_or(previous);
        let step = (gain - previous) / B as f64;
        for (j, x) in block.iter_mut().enumerate() {
            *x *= previous + step * j as f64;
        }
        previous = gain;
    }
}

fn meter(channels: &[Vec<f64>], k: &[Filter; 2]) -> Vec<f64> {
    let mut energy = vec![0.0; channels[0].len() / HOP];
    for channel in channels {
        let mut signal = channel.clone();
        filter(&mut signal, k);
        for (out, block) in energy.iter_mut().zip(signal.chunks_exact(HOP)) {
            *out += mean_energy(block);
        }
    }
    energy
}

// Match the active part of a dry recording. A mono backing voice is
// duplicated across two channels after metering.
pub fn recording_gain(
    channels: &[Vec<f64>],
    weighting: &[Filter; 2],
    level: f64,
    windows: Option<&[[f64; 2]]>,
    duplicate: bool,
) -> Result<(f64, f64), &'static str> {
    let selected: Option<Vec<Vec<f64>>> = windows.map(|spans| {
        channels
            .iter()
            .map(|samples| {
                let frame = |t: f64| ((t * RATE as f64) as usize).min(samples.len());
                spans
                    .iter()
                    .flat_map(|&[from, to]| samples[frame(from)..frame(to)].iter().copied())
                    .collect()
            })
            .collect()
    });
    let measured = integrated(&meter(selected.as_deref().unwrap_or(channels), weighting));
    let mut gain = db(level - measured);
    if duplicate {
        gain /= std::f64::consts::SQRT_2;
    }
    let peak = channels
        .iter()
        .flatten()
        .map(|x| x.abs())
        .fold(0., f64::max)
        * gain;
    let headroom = (0.95 / peak.max(1e-9)).min(1.);
    if !gain.is_finite() || gain == 0. || headroom == 0. {
        return Err("invalid level_lufs");
    }
    Ok((gain, headroom))
}

fn peak(channels: &Stereo, kernels: &[[f64; 24]; 3]) -> f64 {
    channels
        .iter()
        .map(|x| {
            let peak = x.iter().map(|v| v.abs()).fold(0.0, f64::max);
            let mut best = peak;
            for i in 12..x.len().saturating_sub(13) {
                if x[i].abs() > 0.6 * peak {
                    for kernel in kernels {
                        let interpolated: f64 = x[i - 11..i + 13]
                            .iter()
                            .zip(kernel)
                            .map(|(a, b)| a * b)
                            .sum();
                        best = best.max(interpolated.abs());
                    }
                }
            }
            best
        })
        .fold(0.0, f64::max)
}

pub fn f32_round(samples: &mut [f64]) {
    for x in samples {
        *x = f64::from(*x as f32);
    }
}

pub fn master(
    channels: &mut Stereo,
    tone: &[Filter; 2],
    k: &[Filter; 2],
    kernels: &[[f64; 24]; 3],
    target: f64,
    fade: Option<[usize; 2]>,
) {
    for channel in channels.iter_mut() {
        filter(channel, tone);
        f32_round(channel);
        if let Some([start, end]) = fade {
            let stop = end.min(channel.len());
            for (i, sample) in channel[..stop].iter_mut().enumerate().skip(start) {
                let remaining = (end - i) as f64 / (end - start) as f64;
                *sample = f64::from((*sample * super::smooth(remaining)) as f32);
            }
            channel[stop..].fill(0.);
        }
    }
    let energy = meter(channels, k);
    let initial = target - integrated(&energy);
    let raw: Vec<_> = slide(&energy, 12)
        .map(|x| {
            let d = lufs(x) + initial - (target - 0.5);
            -0.48
                * if d > 3.0 {
                    d
                } else {
                    (d + 3.0).max(0.0).powi(2) / 12.0
                }
        })
        .collect();
    let mut smooth: Vec<_> = (0..raw.len())
        .map(|i| {
            let range = &raw[i.saturating_sub(9)..(i + 10).min(raw.len())];
            range.iter().sum::<f64>() / range.len() as f64
        })
        .collect();
    smooth.splice(0..0, [smooth[0]; 6]);
    smooth.extend([*smooth.last().unwrap(); 12]);
    let level: Vec<_> = (0..=channels[0].len() / B)
        .map(|i| {
            let x = i as f64 / BR * 10.0;
            let j = (x as usize).min(smooth.len() - 2);
            db(smooth[j] + (smooth[j + 1] - smooth[j]) * (x - j as f64))
        })
        .collect();
    for channel in channels.iter_mut() {
        apply(channel, &level, level[0]);
        f32_round(channel);
    }
    let gain = db(target - integrated(&meter(channels, k)));
    scale(channels, gain);
    let limit = db(-1.2);
    if peak(channels, kernels) <= limit {
        return;
    }
    let need: Vec<_> = channels[0]
        .chunks(B)
        .zip(channels[1].chunks(B))
        .map(|(a, b)| {
            let p = a.iter().chain(b).map(|x| x.abs()).fold(0.0, f64::max) * 1.03;
            (limit / p).min(1.0)
        })
        .collect();
    let horizon = (0.008 * BR) as usize + 1;
    let wanted = (0..need.len()).map(|i| {
        need[i.saturating_sub(1)..(i + horizon + 1).min(need.len())]
            .iter()
            .copied()
            .fold(1.0, f64::min)
    });
    let gain = follower(std::iter::once(1.0).chain(wanted), 0.16, 0.0022);
    for channel in channels.iter_mut() {
        apply(channel, &gain[1..], gain[1]);
        f32_round(channel);
    }
    let measured = peak(channels, kernels);
    if measured > db(-1.02) {
        scale(channels, db(-1.05) / measured);
    }
}

fn scale(channels: &mut Stereo, value: f64) {
    for x in channels.iter_mut().flatten() {
        *x = f64::from((*x * value) as f32);
    }
}

#[cfg(test)]
#[path = "../tests/unit/dynamics.rs"]
mod tests;
