//! Place the chosen phones around the syllable starts on the edited score clock.

use super::{Phone, Planner, Syllable, rounded};
use crate::{
    edit::EditClock,
    gestures::{Role, Segment},
};

pub(super) const ON_CLUSTER: [f64; 4] = [1.0, 1.0, 0.80, 0.70];
pub(super) const OFF_CLUSTER: [f64; 4] = [1.0, 1.0, 0.78, 0.66];

impl Planner {
    pub(super) fn nominal(&self, name: &str, coda: bool) -> Result<f64, &'static str> {
        self.durations
            .get(name)
            .map(|v| v[usize::from(coda)])
            .ok_or("missing nominal phone duration")
    }

    fn durations(
        &self,
        phones: &[Phone],
        draws: &[f64],
        factor: f64,
        coda: bool,
    ) -> Result<Vec<f64>, &'static str> {
        if phones.len() > draws.len() {
            return Err("missing consonant timing draws");
        }
        phones
            .iter()
            .zip(draws)
            .map(|(phone, &draw)| {
                let nominal = self.nominal(&phone.name, coda)? * draw;
                // Python applies the duration factor on opposite sides of the multiplier
                // for the two consonant roles.
                Ok(if coda {
                    nominal * factor * phone.multiplier
                } else {
                    nominal * phone.multiplier * factor
                })
            })
            .collect()
    }

    pub(super) fn time(
        &self,
        syllables: &[Syllable],
        edit: &EditClock,
    ) -> Result<Vec<Segment>, &'static str> {
        if syllables.len() + 1 != edit.target.len() {
            return Err("phoneme plan and editor disagree about syllable count");
        }
        let options = |i: usize| {
            let duration = self.written[i].duration
                * ((edit.target[i + 1] - edit.target[i])
                    / (edit.original[i + 1] - edit.original[i]));
            let factor = if self.flags & 1 != 0 {
                (duration / 0.35).clamp(0.6, 1.0)
            } else {
                1.0
            };
            (duration, factor)
        };
        let mut onset = Vec::new();
        for (i, syl) in syllables.iter().enumerate() {
            let mut durations =
                self.durations(&syl.on, &self.written[i].on_draw, options(i).1, false)?;
            let factor = ON_CLUSTER[durations.len().min(3)];
            for duration in &mut durations {
                *duration *= factor;
            }
            onset.push(durations);
        }
        let mut out = Vec::new();
        for (i, syl) in syllables.iter().enumerate() {
            let last = i + 1 == syllables.len();
            let t = edit.target[i];
            let (duration, factor) = options(i);
            let end = if last {
                t + duration
            } else {
                edit.target[i + 1] - onset[i + 1].iter().sum::<f64>()
            };
            let end = end - self.written[i].cut;
            let mut off = self.durations(&syl.off, &self.written[i].off_draw, factor, true)?;
            if last {
                for d in &mut off {
                    *d *= 1.25;
                }
            }
            let hold = syl.final_hold.unwrap_or(self.final_hold);
            if last
                && hold != 0.0
                && syl
                    .off
                    .last()
                    .is_some_and(|p| matches!(p.name.as_str(), "B" | "D" | "G"))
            {
                *off.last_mut().unwrap() *= hold;
            } else if self.flags & 4 != 0 && syl.phrase_break() {
                for d in &mut off {
                    *d *= 1.25;
                }
            }
            let cluster = OFF_CLUSTER[off.len().min(3)];
            for d in &mut off {
                *d *= cluster;
            }
            let available = end - t;
            let (mut min, mut floor) = if self.flags & 2 != 0 {
                ((0.15 * available).max(0.05), 0.70)
            } else {
                ((0.42 * available).max(0.10), 0.35)
            };
            if let Some(borrow) = syl.borrow_floor {
                min = (0.15 * available).max(0.05);
                floor = borrow;
            }
            if let Some((shorten, vowel_share)) = syl.shorten {
                min = min.max(available * vowel_share);
                floor = shorten;
            }
            let off_total = off.iter().sum::<f64>();
            if !off.is_empty() && available - off_total < min {
                let factor = floor.max((available - min) / off_total);
                for d in &mut off {
                    *d *= factor;
                }
            }
            let mut place = t - onset[i].iter().sum::<f64>();
            for (phone, &duration) in syl.on.iter().zip(&onset[i]) {
                out.push(segment(
                    syl,
                    i,
                    &phone.name,
                    Role::Onset,
                    place,
                    place + duration,
                ));
                place += duration;
            }
            let mut vowel_end = end - off.iter().sum::<f64>();
            if syl.carrier {
                let placeholder =
                    (end - t - off[1..].iter().sum::<f64>() - 0.001).clamp(0.001, 0.02);
                off[0] = (off[0] + vowel_end - t - placeholder).max(0.001);
                vowel_end = t + placeholder;
            }
            let mut nucleus = segment(syl, i, &syl.nucleus, Role::Nucleus, t, vowel_end);
            nucleus.acoustic = self.tuning.get(&syl.nucleus).copied().unwrap_or([0.0; 4]);
            nucleus.advance_ms = self.advancement.get(&syl.nucleus).copied().unwrap_or(0.0);
            out.push(nucleus);
            place = vowel_end;
            for (phone, &duration) in syl.off.iter().zip(&off) {
                out.push(segment(
                    syl,
                    i,
                    &phone.name,
                    Role::Coda,
                    place,
                    place + duration,
                ));
                place += duration;
            }
        }
        out.sort_by(|a, b| a.start.total_cmp(&b.start));
        for i in 1..out.len() {
            if out[i - 1].end > out[i].start {
                out[i - 1].end = out[i].start;
            }
        }
        for segment in &mut out {
            segment.start = rounded(segment.start, 4);
            segment.end = rounded(segment.end, 4);
        }
        Ok(out)
    }
}

fn segment(syl: &Syllable, index: usize, phone: &str, role: Role, start: f64, end: f64) -> Segment {
    Segment {
        phone: phone.to_owned(),
        role,
        syllable: index as u32,
        start,
        end,
        weak: syl.carrier || syl.weak(),
        undershoot: syl.undershoot,
        final_release: syl.release,
        fit: syl.fit,
        advance_ms: 0.0,
        word_onset: syl.initial() && role == Role::Onset,
        turn: 0,
        window: None,
        movement: None,
        pitch: 0.0,
        acoustic: [0.0; 4],
    }
}
