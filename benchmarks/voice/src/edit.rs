//! Apply a browser timing and dynamics edit to one saved phrase.

use crate::{FRAME, Packet, Phrase, Request};

pub(crate) struct EditClock {
    pub original: Vec<f64>,
    pub target: Vec<f64>,
}

impl EditClock {
    pub(crate) fn forward(&self, time: f64) -> f64 {
        map_time(&self.original, &self.target, time)
    }

    pub(crate) fn inverse(&self, time: f64) -> f64 {
        map_time(&self.target, &self.original, time)
    }
}

pub fn render(saved: &[u8], edits: &[u8], step: u32) -> Result<Phrase, &'static str> {
    if !matches!(step, 0 | 2 | 3) {
        return Err("Invalid comparison scale");
    }
    let mut saved = Packet(saved);
    let [count, knots] = saved.u32s()?;
    let [origin, limit, earliest, end] = saved.f64s()?;
    let levels: [f64; 8] = saved.f64s()?;
    let (written, mut original): (Vec<_>, Vec<_>) = saved
        .rows(count as usize)?
        .into_iter()
        .map(|[beat, time]| (beat, time))
        .unzip();
    original.push(end);
    let clock: Vec<[f64; 2]> = saved.rows(knots as usize)?;
    if !ordered(&written)
        || !ordered(&original)
        || clock.len() < 2
        || clock
            .windows(2)
            .any(|pair| pair[0][0] >= pair[1][0] || pair[0][1] >= pair[1][1])
    {
        return Err("Invalid saved phrase clock");
    }

    let mut edits = Packet(edits);
    let (beats, changes): (Vec<_>, Vec<_>) = edits
        .rows(count as usize)?
        .into_iter()
        .map(|[beat, before, after]| {
            let level = |index: f64| {
                if !(0.0..8.0).contains(&index) || index.fract() != 0.0 {
                    return Err("Invalid dynamic marking");
                }
                Ok(index as usize)
            };
            let before = level(before)?;
            let after = level(after)?;
            let change = if step == 0 {
                13.5 * (levels[after] - levels[before])
            } else {
                f64::from(step) * (after as f64 - before as f64)
            };
            Ok((beat, change))
        })
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .unzip();
    if !edits.0.is_empty() || !ordered(&beats) || beats[0] < 0.0 || *beats.last().unwrap() >= limit
    {
        return Err("Syllable timings must stay within the phrase and in order");
    }
    let target = targets(&written, &original, &beats, |beat| {
        let position = origin + 2.0 * (beat - written[0]);
        let i = clock
            .partition_point(|point| point[0] < position)
            .clamp(1, clock.len() - 1);
        let ([a, start], [b, end]) = (clock[i - 1], clock[i]);
        let time = start + (end - start) * (position - a) / (b - a);
        (time * 10_000.0).round_ties_even() / 10_000.0
    });
    if target[0] < earliest || !ordered(&target) {
        return Err("Syllable timing overlaps another syllable or phrase");
    }

    let plan = if saved.0.starts_with(b"PLAN") {
        saved.0 = &saved.0[4..];
        let [length] = saved.u32s()?;
        let (plan, voice) = saved
            .0
            .split_at_checked(length as usize)
            .ok_or("truncated phrase plan")?;
        saved.0 = voice;
        Some(plan)
    } else {
        None
    };
    let mut request = if target != original {
        if let Some(plan) = plan {
            let clock = EditClock {
                original,
                target: target.clone(),
            };
            Request::decode_with_plan(saved.0, Some((plan, &clock)))?
        } else {
            let mut request = Request::decode(saved.0)?;
            retime(&mut request, &original, &target);
            request
        }
    } else {
        Request::decode(saved.0)?
    };
    request.prepare();
    let mut phrase = request.render();
    if changes.iter().any(|&change| change != 0.0) {
        // Apply the authored gain after the renderer's vocal-effort adjustment.
        let rate = f64::from(crate::SAMPLE_RATE);
        for (i, sample) in phrase.samples.iter_mut().enumerate() {
            let time = (f64::from(phrase.first) + i as f64) / rate;
            *sample *= 10.0_f64.powf(level_at(time, &target, &changes) / 20.0);
        }
    }
    Ok(phrase)
}

fn ordered(values: &[f64]) -> bool {
    !values.is_empty() && values.windows(2).all(|pair| pair[0] < pair[1])
}

fn targets(written: &[f64], original: &[f64], beats: &[f64], at: impl Fn(f64) -> f64) -> Vec<f64> {
    written
        .iter()
        .zip(beats)
        .zip(original)
        .map(
            |((&written, &beat), &time)| {
                if beat == written { time } else { at(beat) }
            },
        )
        .chain(original.last().copied())
        .collect()
}

fn map_time(from: &[f64], to: &[f64], time: f64) -> f64 {
    let i = from.partition_point(|&boundary| boundary <= time);
    if i == 0 || i == from.len() {
        let edge = i.saturating_sub(1);
        return time + (to[edge] - from[edge]);
    }
    let fraction = (time - from[i - 1]) / (from[i] - from[i - 1]);
    to[i - 1] + (to[i] - to[i - 1]) * fraction
}

fn level_at(time: f64, target: &[f64], changes: &[f64]) -> f64 {
    let index = target
        .partition_point(|&boundary| boundary <= time)
        .saturating_sub(1);
    let gain = |i| changes.get(i).copied().unwrap_or(0.0);
    // Crossfade changes around each onset to avoid steps in the level track.
    let width = |i: usize| {
        let left = i
            .checked_sub(1)
            .map_or(0.02, |j| (target[i] - target[j]) / 2.0);
        let right = target
            .get(i + 1)
            .map_or(0.02, |next| (next - target[i]) / 2.0);
        0.02_f64.min(left).min(right)
    };
    let blend = |i, a, b| {
        let half = width(i);
        let t = ((time - target[i] + half) / (2.0 * half)).clamp(0.0, 1.0);
        a + (b - a) * t * t * (3.0 - 2.0 * t)
    };
    if time < target[index] + width(index) {
        return blend(index, index.checked_sub(1).map_or(0.0, gain), gain(index));
    }
    if index + 1 < target.len() && time > target[index + 1] - width(index + 1) {
        return blend(index + 1, gain(index), gain(index + 1));
    }
    gain(index)
}

fn retime(request: &mut Request, original: &[f64], target: &[f64]) {
    let forward = |time| map_time(original, target, time);
    let mut frames = Vec::with_capacity(request.frames.len());
    let mut coefficients = Vec::with_capacity(request.coefficients.len());
    let mut constants = Vec::with_capacity(request.constants.len());
    let mut articulation = Vec::new();
    let mut time = forward(request.frames[0].time);
    let end = forward(request.frames.last().unwrap().time);
    loop {
        let old_time = map_time(target, original, time);
        let index = request
            .frames
            .partition_point(|frame| frame.time <= old_time)
            .saturating_sub(1);
        let mut frame = request.frames[index];
        frame.time = time;
        frames.push(frame);
        if let Some(input) = &request.articulation {
            articulation.push(input.rows[index]);
        } else {
            coefficients.push(request.coefficients[index]);
            constants.push(request.constants[index]);
        }
        if time >= end {
            break;
        }
        time = (time + FRAME as f64 * frame.period).min(end);
    }
    request.frames = frames;
    if let Some(input) = &mut request.articulation {
        input.rows = articulation;
    }
    request.coefficients = coefficients;
    request.constants = constants;
    request.settings.onset = forward(request.settings.onset);
    request.settings.end = forward(request.settings.end);
    request.settings.stop = forward(request.settings.stop);
    for [start, end, _] in &mut request.nuclei {
        *start = forward(*start);
        *end = forward(*end);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_a_truncated_packet() {
        assert!(render(&[], &[], 0).is_err());
    }

    #[test]
    fn edit_moves_one_syllable_and_preserves_the_other_boundaries() {
        assert_eq!(
            targets(&[1.0, 2.0], &[5.0123, 6.01, 8.0], &[1.0, 2.25], |beat| 4.0
                + beat),
            [5.0123, 6.25, 8.0],
        );
        assert_eq!(map_time(&[1.0, 2.0, 3.0], &[1.0, 2.5, 3.0], 2.5), 2.75);
        assert_eq!(level_at(2.5, &[1.0, 2.5, 3.0], &[0.0, 5.0]), 2.5);
    }
}
