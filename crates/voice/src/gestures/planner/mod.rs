//! Replan one phrase from the saved score and connected-speech catalogue.

pub(super) mod feasibility;
mod rules;
mod timing;

use std::collections::{HashMap, HashSet};

use super::{Rules, Segment, Voice, string};
use crate::{Packet, curves::Performance, edit::EditClock};
use rules::Rule;

#[derive(Clone, PartialEq)]
struct Phone {
    name: String,
    multiplier: f64,
}

impl Phone {
    fn new(name: String) -> Self {
        Self {
            name,
            multiplier: 1.0,
        }
    }
}

#[derive(Clone, PartialEq)]
struct Syllable {
    word: String,
    word_index: usize,
    stress: u32,
    flags: u32,
    on: Vec<Phone>,
    nucleus: String,
    off: Vec<Phone>,
    carrier: bool,
    fit: Option<f64>,
    borrow_floor: Option<f64>,
    shorten: Option<(f64, f64)>,
    undershoot: bool,
    release: bool,
    final_hold: Option<f64>,
}

impl Syllable {
    fn initial(&self) -> bool {
        self.flags & 1 != 0
    }
    fn final_in_word(&self) -> bool {
        self.flags & 2 != 0
    }
    fn phrase_break(&self) -> bool {
        self.flags & 4 != 0
    }
    fn weak(&self) -> bool {
        self.flags & 8 != 0
    }
    fn emphasis(&self) -> bool {
        self.flags & 16 != 0
    }
}

struct Written {
    duration: f64,
    cut: f64,
    on_draw: Vec<f64>,
    off_draw: Vec<f64>,
}

pub(super) struct Planner {
    syllables: Vec<Syllable>,
    written: Vec<Written>,
    catalogue: Vec<Rule>,
    durations: HashMap<String, [f64; 2]>,
    advancement: HashMap<String, f64>,
    tuning: HashMap<String, [f64; 4]>,
    pitch: Performance,
    stacking_cost: f64,
    final_hold: f64,
    flags: u32,
}

fn strings(input: &mut Packet<'_>) -> Result<Vec<String>, &'static str> {
    let [count] = input.u32s()?;
    (0..count).map(|_| string(input)).collect()
}

fn track(input: &mut Packet<'_>, count: u32) -> Result<Vec<f64>, &'static str> {
    input
        .rows(count as usize)
        .map(|rows| rows.into_iter().map(|[x]| x).collect())
}

fn rounded(value: f64, places: usize) -> f64 {
    // Decimal rounding of the represented float, matching the Python plan format.
    format!("{value:.places$}").parse().unwrap()
}

impl Planner {
    pub(super) fn decode(input: &mut Packet<'_>, rate: f64) -> Result<Self, &'static str> {
        let [count, rule_count, inventory, first, pitch_count] = input.u32s()?;
        let [stacking_cost, final_hold] = input.f64s()?;
        let [flags] = input.u32s()?;
        let pitch = input
            .rows(pitch_count as usize)?
            .into_iter()
            .map(|[f0]| [f0, 0.0, 0.0, 0.0])
            .collect();
        if pitch_count < 2 || count == 0 {
            return Err("missing phrase planning inputs");
        }
        let mut durations = HashMap::new();
        for _ in 0..inventory {
            durations.insert(string(input)?, input.f64s()?);
        }
        let [glides] = input.u32s()?;
        let mut advancement = HashMap::new();
        for _ in 0..glides {
            let phone = string(input)?;
            let [ms] = input.f64s()?;
            advancement.insert(phone, ms);
        }
        let [tuning_count] = input.u32s()?;
        let mut tuning = HashMap::new();
        for _ in 0..tuning_count {
            tuning.insert(string(input)?, input.f64s()?);
        }
        let mut written = Vec::new();
        let mut syllables = Vec::new();
        for _ in 0..count {
            let [word_index, stress, flags, on_count, off_count] = input.u32s()?;
            let [duration, cut] = input.f64s()?;
            let on_draw = track(input, on_count)?;
            let off_draw = track(input, off_count)?;
            written.push(Written {
                duration,
                cut,
                on_draw,
                off_draw,
            });
            syllables.push(Syllable {
                word: string(input)?,
                nucleus: string(input)?,
                word_index: word_index as usize,
                stress,
                flags,
                on: strings(input)?.into_iter().map(Phone::new).collect(),
                off: strings(input)?.into_iter().map(Phone::new).collect(),
                carrier: false,
                fit: None,
                borrow_floor: None,
                shorten: None,
                undershoot: false,
                release: false,
                final_hold: None,
            });
        }
        let words = syllables.iter().map(|s| s.word_index).max().unwrap() + 1;
        let catalogue = (0..rule_count)
            .map(|_| Rule::decode(input, words))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            syllables,
            written,
            catalogue,
            durations,
            advancement,
            tuning,
            stacking_cost,
            final_hold,
            flags,
            pitch: Performance {
                first,
                rate,
                points: pitch,
            },
        })
    }

    pub(super) fn choose(
        &self,
        voice: &Voice,
        rules: Rules,
        edit: &EditClock,
    ) -> Result<Vec<Segment>, &'static str> {
        let mut input = self.syllables.clone();
        let pitch = self.pitch.retimed(edit);
        let assess = |syllables: &[Syllable]| {
            let segments = self.time(syllables, edit)?;
            let deficits = self.assess(&segments, syllables, voice, rules, &pitch)?;
            Ok::<_, &'static str>((segments, deficits))
        };
        let (mut segments, mut deficits) = assess(&input)?;
        let mut used = HashSet::new();
        let mut used_emphasis = HashSet::new();
        let mut mandated_phones = HashSet::new();
        let mut stacked = HashMap::<usize, usize>::new();
        loop {
            let pressured = deficits.iter().any(|&d| d > 0.0);
            let mut choices = Vec::new();
            for (index, syllable) in input.iter().enumerate() {
                for (order, rule) in self.catalogue.iter().enumerate() {
                    if used.contains(&(index, order)) {
                        continue;
                    }
                    let mut proposed = input.clone();
                    if !rule.apply(&mut proposed, index) {
                        continue;
                    }
                    let words: HashSet<_> = input
                        .iter()
                        .zip(&proposed)
                        .filter(|(a, b)| a != b)
                        .map(|(s, _)| s.word_index)
                        .collect();
                    let mut scope = words.clone();
                    scope.insert(syllable.word_index);
                    if rule.id == 0 && !scope.is_disjoint(&mandated_phones) {
                        continue;
                    }
                    let emphasis: HashSet<_> = input
                        .iter()
                        .filter(|s| s.emphasis() && scope.contains(&s.word_index))
                        .map(|s| s.word_index)
                        .collect();
                    if !emphasis.is_empty()
                        && (rule.id == 0 || !emphasis.is_disjoint(&used_emphasis))
                    {
                        continue;
                    }
                    let permission = scope
                        .iter()
                        .map(|&word| rule.permission[word])
                        .max()
                        .unwrap_or(0);
                    let mandatory = permission == 1;
                    if permission == 2 || (!mandatory && !pressured) {
                        continue;
                    }
                    let premium = self.stacking_cost
                        * words
                            .iter()
                            .map(|w| stacked.get(w).copied().unwrap_or(0))
                            .sum::<usize>() as f64;
                    let priority = if mandatory {
                        order as f64
                    } else {
                        rule.cost + premium
                    };
                    choices.push((
                        !mandatory,
                        priority,
                        index,
                        rule.name(),
                        order,
                        proposed,
                        words,
                        emphasis,
                    ));
                }
            }
            choices.sort_by(|a, b| {
                (a.0, a.1, a.2, a.3)
                    .partial_cmp(&(b.0, b.1, b.2, b.3))
                    .unwrap()
            });
            let mut accepted = false;
            for (optional, _, index, _, order, proposed, words, emphasis) in choices {
                let (candidate, after) = assess(&proposed)?;
                let delta = || after.iter().zip(&deficits).map(|(new, old)| new - old);
                if optional && (delta().any(|d| d > 1e-9) || !delta().any(|d| d < -1e-9)) {
                    continue;
                }
                let id = self.catalogue[order].id;
                if optional {
                    for word in words {
                        *stacked.entry(word).or_default() += 1;
                    }
                } else if id > 0 && id < 8 {
                    mandated_phones.extend(words);
                }
                used_emphasis.extend(emphasis);
                used.insert((index, order));
                (segments, deficits, input) = (candidate, after, proposed);
                accepted = true;
                break;
            }
            if !accepted {
                return Ok(segments);
            }
        }
    }
}
