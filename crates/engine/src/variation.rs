//! Stable draws indexed by the written performance, never by cast order.
use crate::SungSyllable;
use concert_voice::Random;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha512};

#[derive(Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Variation {
    seed: i64,
    #[serde(deserialize_with = "pitch_spread")]
    pitch_cents: f64,
    #[serde(deserialize_with = "timing_spread")]
    timing_ms: f64,
}

// Keep extreme input away from the exponential frequency conversion and
// the string model's frequency-dependent delay allocation.
fn pitch_spread<'de, D: serde::Deserializer<'de>>(input: D) -> Result<f64, D::Error> {
    let cents = f64::deserialize(input)?;
    if !(0.0..=1200.0).contains(&cents) {
        return Err(serde::de::Error::custom("pitch_cents must be in 0..=1200"));
    }
    Ok(cents)
}

fn timing_spread<'de, D: serde::Deserializer<'de>>(input: D) -> Result<f64, D::Error> {
    let ms = f64::deserialize(input)?;
    if ms < 0. {
        return Err(serde::de::Error::custom("timing_ms must be non-negative"));
    }
    Ok(ms)
}

impl Variation {
    // Python Random(str) appends the SHA-512 digest to the UTF-8 seed,
    // then initialises MT19937 with the least significant word first.
    fn draw(self, amount: f64, key: impl std::fmt::Display) -> f64 {
        if amount == 0. {
            return 0.;
        }
        let mut bytes = format!("{}:{key}", self.seed).into_bytes();
        bytes.extend(Sha512::digest(&bytes));
        let words: Vec<_> = bytes
            .rchunks(4)
            .map(|chunk| chunk.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)))
            .collect();
        let span = amount * 3f64.sqrt();
        -span + 2. * span * Random::from_words(&words).uniform()
    }

    pub(crate) fn pitch(self, key: impl std::fmt::Display) -> f64 {
        self.draw(self.pitch_cents, format_args!("pitch:{key}"))
    }

    pub(crate) fn has_timing(self) -> bool {
        self.timing_ms != 0.
    }
    pub(crate) fn timing(self, key: impl std::fmt::Display, shortest: f64) -> f64 {
        let limit = shortest.max(0.) * 0.2;
        self.draw(self.timing_ms / 1000., format_args!("timing:{key}"))
            .clamp(-limit, limit)
    }

    pub(crate) fn sing(
        self,
        line: usize,
        syllables: &mut [SungSyllable],
        mut events: Option<&mut [Value]>,
    ) {
        for i in 0..syllables.len() {
            let (before, after) = syllables.split_at_mut(i);
            let notes = &mut after[0].notes;
            if self.has_timing()
                && let Some(prev) = before.last_mut()
            {
                let last = prev.notes.last_mut().unwrap();
                let first = &mut notes[0];
                let delta = self.timing(
                    format_args!("{line}:{i}"),
                    first.duration.min(last.duration),
                );
                first.start += delta;
                first.duration -= delta;
                last.duration += delta;
                if let Some(report) = events.as_deref_mut() {
                    report[i]["start"] = json!(first.start);
                    report[i - 1]["end"] = json!(last.start + last.duration);
                }
            }
            if self.pitch_cents != 0. {
                for (j, note) in notes.iter_mut().enumerate() {
                    let cents = self.pitch(format_args!("{line}:{i}:{j}"));
                    note.midi += cents / 100.;
                    if let Some(report) = events.as_deref_mut() {
                        report[i]["notes"][j]["pitch_error_cents"] = json!(cents);
                    }
                }
            }
        }
    }
}
