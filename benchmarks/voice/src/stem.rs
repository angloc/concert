//! Place microphone-processed phrases on the production sample clock.

use crate::{Packet, Phrase, Request, SAMPLE_RATE};
use std::f64::consts::TAU;

const MAGIC: &[u8] = b"STEM";

pub fn is_stem(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC)
}

/// Render the requested span from prepared phrase packets in score order.
pub fn render_stem(bytes: &[u8]) -> Result<Phrase, &'static str> {
    render_stem_edited(bytes, &[], 2)
}

pub struct StemEdit<'a> {
    pub line: usize,
    pub saved: &'a [u8],
    pub controls: &'a [u8],
}

/// Replan changed phrases at render time before placing them on the stem clock.
pub fn render_stem_edited(
    bytes: &[u8],
    edits: &[StemEdit<'_>],
    step: u32,
) -> Result<Phrase, &'static str> {
    let mut input = Packet(bytes.strip_prefix(MAGIC).ok_or("invalid stem packet")?);
    let [origin, frames, count, offset] = input.u32s()?;
    let origin = origin as i32;
    let mut samples = vec![0.0; frames as usize];
    if edits.iter().any(|edit| edit.line >= count as usize)
        || edits.windows(2).any(|items| items[0].line >= items[1].line)
    {
        return Err("invalid production edit line order");
    }
    let mut edits = edits.iter().peekable();
    for line in 0..count as usize {
        let [size, mic] = input.u32s()?;
        let (phrase, tail) = input
            .0
            .split_at_checked(size as usize)
            .ok_or("truncated stem phrase")?;
        input.0 = tail;
        let mut phrase = if edits.peek().is_some_and(|edit| edit.line == line) {
            let edit = edits.next().unwrap();
            crate::render_edit(edit.saved, edit.controls, step)?
        } else {
            let mut request = Request::decode(phrase)?;
            request.prepare();
            request.render()
        };
        microphone(&mut phrase.samples, mic != 0);
        let start = i64::from(phrase.first) + i64::from(offset as i32) - i64::from(origin);
        let left = (-start).max(0) as usize;
        let right = (i64::from(frames) - start).clamp(0, phrase.samples.len() as i64) as usize;
        for index in left..right {
            samples[(start + index as i64) as usize] += phrase.samples[index];
        }
    }
    if !input.0.is_empty() {
        return Err("unexpected data after stem phrases");
    }
    Ok(Phrase {
        first: origin,
        samples,
    })
}

fn biquad(samples: &mut [f64], [b0, b1, b2, a1, a2]: [f64; 5]) {
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    for v in samples {
        let y = b0 * *v + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        (x1, x2, y1, y2) = (*v, x1, y, y1);
        *v = y;
    }
}

fn cutoff(hz: f64, q: f64, high_pass: bool) -> [f64; 5] {
    let angle = TAU * hz / f64::from(SAMPLE_RATE);
    let c = angle.cos();
    let alpha = angle.sin() / (2.0 * q);
    let a0 = 1.0 + alpha;
    let edge = if high_pass { 1.0 + c } else { 1.0 - c };
    let centre = if high_pass { -edge } else { edge };
    [
        edge / 2.0 / a0,
        centre / a0,
        edge / 2.0 / a0,
        -2.0 * c / a0,
        (1.0 - alpha) / a0,
    ]
}

fn microphone(samples: &mut [f64], female: bool) {
    biquad(samples, cutoff(11000.0, 0.62, false));
    biquad(samples, cutoff(75.0, 0.7, true));
    let (hz, db) = if female { (330.0, 1.4) } else { (260.0, 3.2) };
    let gain = 10_f64.powf(db / 40.0);
    let angle = TAU * hz / f64::from(SAMPLE_RATE);
    let c = angle.cos();
    let alpha = angle.sin() / 2.0 * 2_f64.sqrt();
    let r = 2.0 * gain.sqrt() * alpha;
    let plus = gain + 1.0;
    let minus = gain - 1.0;
    let a0 = plus + minus * c + r;
    biquad(
        samples,
        [
            gain * (plus - minus * c + r) / a0,
            2.0 * gain * (minus - plus * c) / a0,
            gain * (plus - minus * c - r) / a0,
            -2.0 * (minus + plus * c) / a0,
            (plus + minus * c - r) / a0,
        ],
    );
}
