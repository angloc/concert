//! Initial phone timing on the written clock, before performance compromises.
//! Onsets anticipate the sung beat. Codas share time with the preceding vowel.
use crate::{PhraseSources, SungSyllable, resolve_score};
use concert_voice::{Random, score::read_vocal_part};
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Deserialize)]
pub struct LineEdit {
    pub(crate) syllables: Vec<OnsetEdit>,
}

#[derive(Clone, PartialEq, Deserialize)]
pub(crate) struct OnsetEdit {
    pub(crate) beat: f64,
    pub(crate) level: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Segment {
    pub ph: String,
    pub syl: usize,
    pub role: &'static str,
    pub t0: f64,
    pub t1: f64,
}

// Nominal onset and coda lengths, in seconds, from performance/perform.py.
fn lengths(phone: &str) -> Result<(f64, f64), String> {
    Ok(match phone {
        "P" => (0.115, 0.085),
        "B" => (0.085, 0.07),
        "T" => (0.1, 0.075),
        "D" => (0.07, 0.065),
        "K" => (0.11, 0.085),
        "G" => (0.085, 0.07),
        "S" => (0.125, 0.115),
        "Z" => (0.09, 0.095),
        "SH" => (0.125, 0.12),
        "ZH" => (0.095, 0.1),
        "CH" => (0.13, 0.12),
        "JH" => (0.1, 0.095),
        "F" => (0.105, 0.095),
        "V" => (0.075, 0.08),
        "TH" => (0.1, 0.09),
        "DH" => (0.06, 0.07),
        "HH" => (0.07, 0.06),
        "M" => (0.085, 0.1),
        "N" => (0.078, 0.095),
        "NG" => (0.085, 0.15),
        "L" => (0.08, 0.105),
        "R" => (0.085, 0.11),
        "W" => (0.085, 0.07),
        "Y" => (0.075, 0.07),
        "T_DENTAL" => (0.1, 0.075),
        "D_DENTAL" => (0.07, 0.065),
        "X" => (0.11, 0.12),
        "WH" => (0.09, 0.07),
        _ => return Err(format!("unknown consonant: {phone}")),
    })
}

fn draw(random: &mut Random) -> f64 {
    0.94 + (1.08 - 0.94) * random.uniform()
}

// Formatting uses the exact binary input and round-to-nearest-even, as in Python round(x, 4).
pub(crate) fn rounded(time: f64) -> f64 {
    format!("{time:.4}").parse().expect("formatted seconds")
}

pub fn plan(sources: &PhraseSources) -> Result<Vec<Segment>, String> {
    let score = read_vocal_part(&sources.abc, &sources.voice)?;
    if score.quarter_bpm <= 0.0 {
        return Err("missing written tempo".into());
    }
    let mut syllables = resolve_score(sources, &score)?;
    let quarter = 60.0 / score.quarter_bpm;
    if let Some(edit) = &sources.edit {
        let first = syllables[0].notes[0].start;
        let earliest = score
            .notes
            .iter()
            .take_while(|note| note.start < first)
            .filter(|note| note.midi.is_some())
            .map(|note| note.start + note.duration)
            .last()
            .unwrap_or(0.0);
        warp(
            &mut syllables,
            edit,
            first - sources.start.1,
            earliest,
            quarter,
        )?;
    }
    line_segments(&syllables, quarter, &mut Random::seeded(11), false)
}

/// A single-line preview starts at seed 11. A full plan can pass the same
/// generator through successive lines to retain Python's draw order.
pub fn line_segments(
    syllables: &[SungSyllable],
    seconds_per_quarter: f64,
    random: &mut Random,
    honour_rests: bool,
) -> Result<Vec<Segment>, String> {
    if !(seconds_per_quarter > 0.0 && seconds_per_quarter.is_finite()) {
        return Err("invalid quarter-note duration".into());
    }
    let mut attacks = Vec::with_capacity(syllables.len());
    for syllable in syllables {
        let onset = &syllable.phones.onset;
        let cluster = [1., 1., 0.80, 0.70][onset.len().min(3)];
        let mut durations = Vec::with_capacity(onset.len());
        for ph in onset {
            let mut duration = lengths(ph)?.0 * draw(random) * cluster;
            if syllable.articulation.is_some_and(|a| a.glide) && durations.len() + 1 == onset.len()
            {
                // A short approach to the vowel, with no new attack or pitch.
                duration = duration.min(0.032);
            }
            durations.push(duration);
        }
        attacks.push(durations);
    }
    let mut result = Vec::new();
    for (i, syllable) in syllables.iter().enumerate() {
        let first = syllable.notes.first().ok_or("syllable without a note")?;
        let last = syllable.notes.last().unwrap();
        let beat = first.start * seconds_per_quarter;
        let onset_length: f64 = attacks[i].iter().sum();
        let last_in_line = i + 1 == syllables.len();
        let end = if let Some(next) = syllables.get(i + 1) {
            next.notes.first().ok_or("syllable without a note")?.start * seconds_per_quarter
                - attacks[i + 1].iter().sum::<f64>()
        } else {
            (last.start + last.duration) * seconds_per_quarter
        };
        let end = if honour_rests {
            end.min((last.start + last.duration) * seconds_per_quarter)
        } else {
            end
        };
        let mut t = beat - onset_length;
        for (ph, &d) in syllable.phones.onset.iter().zip(&attacks[i]) {
            result.push(Segment {
                ph: ph.clone(),
                syl: i,
                role: "on",
                t0: t,
                t1: t + d,
            });
            t += d;
        }
        let off = &syllable.phones.coda;
        let cluster = [1., 1., 0.78, 0.66][off.len().min(3)];
        let mut tails = Vec::with_capacity(off.len());
        for ph in off {
            let mut d = lengths(ph)?.1 * draw(random);
            if last_in_line {
                d *= 1.25;
            }
            tails.push(d * cluster);
        }
        let available = end - beat;
        let minimum = (0.42 * available).max(0.10);
        let total: f64 = tails.iter().sum();
        if total > 0.0 && available - total < minimum {
            let scale = ((available - minimum) / total).max(0.35);
            for d in &mut tails {
                *d *= scale;
            }
        }
        // Give a short stressed vowel more of its own coda time. Never
        // shrink a consonant below the existing 35% duration floor.
        if let Some(a) = syllable.articulation {
            let tail: f64 = tails.iter().sum();
            let need = (0.20 - (available - tail)).max(0.) * 0.55 * a.weight();
            if need > 0. && tail > 0. {
                let scale = (1. - need / tail).max(0.35 * total / tail).min(1.);
                for d in &mut tails {
                    *d *= scale;
                }
            }
        }
        t = end - tails.iter().sum::<f64>();
        result.push(Segment {
            ph: syllable.phones.nucleus.clone(),
            syl: i,
            role: "nuc",
            t0: beat,
            t1: t,
        });
        for (ph, d) in off.iter().zip(tails) {
            result.push(Segment {
                ph: ph.clone(),
                syl: i,
                role: "off",
                t0: t,
                t1: t + d,
            });
            t += d;
        }
    }
    result.sort_by(|a, b| a.t0.total_cmp(&b.t0));
    for i in 1..result.len() {
        result[i - 1].t1 = result[i - 1].t1.min(result[i].t0);
    }
    for segment in &mut result {
        segment.t0 = rounded(segment.t0);
        segment.t1 = rounded(segment.t1);
        let syllable = &syllables[segment.syl];
        if segment.role == "nuc"
            && let Some(a) = syllable.articulation
        {
            let duration = segment.t1 - segment.t0;
            // A manual turn spans at most 38% of the vowel. The gesture
            // renderer needs at least four milliseconds for a move.
            if a.transition.is_some() && 0.38 * duration < 0.004 {
                return Err(format!(
                    "{} at syllable {}: too short for a diphthong transition",
                    syllable.word,
                    segment.syl + 1
                ));
            }
            if a.movement.is_some_and(|[l, r]| (r - l) * duration < 0.004)
                || a.width.is_some_and(|w| w * duration < 0.004)
            {
                return Err(format!(
                    "{}: allow at least 4 ms for vowel movement",
                    syllable.word
                ));
            }
            if duration <= 0. {
                return Err(format!(
                    "{} at syllable {}: no time for the vowel",
                    syllable.word,
                    segment.syl + 1
                ));
            }
        }
    }
    Ok(result)
}

/// The editor measures onsets from the first bar of the phrase. Moving a
/// syllable scales all of its notes proportionally, keeping the phrase end fixed.
pub(crate) fn warp(
    syllables: &mut [SungSyllable],
    edit: &LineEdit,
    bar_start: f64,
    earliest: f64,
    quarter: f64,
) -> Result<(), String> {
    if syllables.len() != edit.syllables.len() {
        return Err("wrong syllable count in timing edit".into());
    }
    let mut original: Vec<_> = syllables.iter().map(|s| s.notes[0].start).collect();
    let last = syllables.last().unwrap().notes.last().unwrap();
    let end = last.start + last.duration;
    let mut target = Vec::with_capacity(original.len() + 1);
    for (&old, item) in original.iter().zip(&edit.syllables) {
        if !item.beat.is_finite() || item.beat < 0.0 || bar_start + item.beat >= end {
            return Err("edited beat outside phrase".into());
        }
        let start = if item.beat == old - bar_start {
            old
        } else {
            rounded((bar_start + item.beat) * quarter) / quarter
        };
        target.push(start);
    }
    original.push(end);
    target.push(end);
    warp_spans(syllables, &original, &target, earliest)
}

pub(crate) fn warp_spans(
    syllables: &mut [SungSyllable],
    original: &[f64],
    target: &[f64],
    earliest: f64,
) -> Result<(), String> {
    if target[0] < earliest || target.windows(2).any(|pair| pair[0] >= pair[1]) {
        return Err("edited syllables overlap".into());
    }
    for (i, syllable) in syllables.iter_mut().enumerate() {
        if original[i..=i + 1] == target[i..=i + 1] {
            continue;
        }
        let scale = (target[i + 1] - target[i]) / (original[i + 1] - original[i]);
        for note in &mut syllable.notes {
            note.start = target[i] + (note.start - original[i]) * scale;
            note.duration *= scale;
        }
    }
    Ok(())
}
