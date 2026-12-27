//! Resampling to the production clock and the note-level loudness response.

use std::f64::consts::TAU;

use crate::{FRAME, KERNEL_TAPS, Phrase, Request, SAMPLE_RATE};

pub(crate) fn finish(request: &Request, pressure: &[f64]) -> Phrase {
    let rate = f64::from(SAMPLE_RATE);
    let first = (request.frames[0].time * rate).ceil() as i32;
    let end = (request.frames.last().unwrap().time * rate) as i32;
    let mut samples = resample(request, pressure, first, end, rate);
    if request.settings.effort > 0.0 {
        effort(request, &mut samples, first, rate);
    }
    Phrase { first, samples }
}

fn resample(request: &Request, pressure: &[f64], first: i32, end: i32, rate: f64) -> Vec<f64> {
    let half = KERNEL_TAPS / 2;
    let mut padded = vec![0.0; pressure.len() + KERNEL_TAPS];
    padded[half..half + pressure.len()].copy_from_slice(pressure);
    let mut frame = 0;
    let mut samples = Vec::with_capacity((end - first) as usize);
    for n in first..end {
        let time = f64::from(n) / rate;
        while frame < request.frames.len() - 2 && request.frames[frame + 1].time <= time {
            frame += 1;
        }
        let f = &request.frames[frame];
        let position = (frame * FRAME) as f64 + (time - f.time) / f.period;
        let index = position as usize;
        let phase = ((position - index as f64) * 256.0 + 0.5) as usize;
        let Some(window) = padded.get(index + 1..index + 1 + KERNEL_TAPS) else {
            break;
        };
        let sample = window
            .iter()
            .zip(&request.kernel[phase])
            .map(|(a, b)| a * b)
            .sum();
        samples.push(sample);
    }
    samples
}

fn effort(request: &Request, samples: &mut [f64], first: i32, rate: f64) {
    let a = (-TAU * request.settings.effort_highpass / rate).exp();
    let (mut previous, mut filtered, mut square) = (0.0, 0.0, 0.0);
    let mut energy = Vec::with_capacity(samples.len() + 1);
    energy.push(0.0);
    for &input in samples.iter() {
        filtered = a * (filtered + input - previous);
        previous = input;
        square += filtered * filtered;
        energy.push(square);
    }

    // The tract clock varies with length and pitch. Its last timestamp closes
    // the final frame. Keep the frame containing the vowel for sub-frame spans.
    let frames = &request.frames[..request.frames.len() - 1];
    let boundary = |time| frames.partition_point(|frame| frame.time < time);
    let points: Vec<_> = request
        .nuclei
        .iter()
        .map(|&[start, end, vowel_level]| {
            let inset = (0.25 * (end - start)).min(0.05);
            let from = start + inset;
            let to = end - inset;
            let i = (((from * rate) as i32 - first).max(0) as usize).min(samples.len());
            let j = (((to * rate) as i32 - first).max(0) as usize)
                .min(samples.len())
                .max(i + 1);
            let measured = 10.0 * ((energy[j] - energy[i]) / (j - i) as f64 + 1e-9).log10();
            let k1 = boundary(to).max(1);
            let k0 = boundary(from).min(k1 - 1);
            let intended = frames[k0..k1].iter().map(|f| f.level + f.arc).sum::<f64>()
                / (k1 - k0) as f64
                + vowel_level;
            let correction = (intended + request.settings.loudness_reference - measured)
                .clamp(-12.0, 12.0)
                * request.settings.effort;
            (from, to, correction)
        })
        .collect();
    let mut point = 0;
    let mut previous_gain = None;
    for (index, block) in samples.chunks_mut(64).enumerate() {
        let time = (f64::from(first) + (index * 64) as f64) / rate;
        while point + 1 < points.len() && time > points[point + 1].0 {
            point += 1;
        }
        let (_, to, correction) = points[point];
        let gain_db = if time <= to || point + 1 == points.len() {
            correction
        } else {
            let (next, _, next_gain) = points[point + 1];
            let u = ((time - to) / (next - to).max(1e-3)).clamp(0.0, 1.0);
            correction + (next_gain - correction) * (u * u * (3.0 - 2.0 * u))
        };
        let target = 10_f64.powf(gain_db / 20.0);
        let mut gain = previous_gain.unwrap_or(target);
        let change = (target - gain) / 64.0;
        for sample in block {
            gain += change;
            *sample *= gain;
        }
        previous_gain = Some(target);
    }
}
