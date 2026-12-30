//! Time each selected phrase once, then rebase a copy for isolated playback.
use crate::{
    SungSyllable,
    articulation::Settings,
    diction::{Accent, Lexicon},
    expression::Line,
    preview::{Note, Voice, packet, tracks::Clock},
    timing::{Segment, line_segments},
};
use concert_voice::Random;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub struct VocalPlan {
    pub events: Vec<Value>,
    pub(crate) windows: Option<Vec<[f64; 2]>>,
    pub(crate) phrases: BTreeMap<usize, Phrase>,
}
pub(crate) struct Phrase {
    pub segments: Vec<Segment>,
    pub notes: Vec<Note>,
    pub expression: Line,
}

// Contract words only after their score positions and cue identities have
// been resolved. A held pitch changes the melody without a new vowel attack.
fn readings(
    syllables: &mut Vec<SungSyllable>,
    line: &mut Line,
    current: &mut Vec<Value>,
    local: &Value,
    lex: &Lexicon,
    accent: &Accent,
) -> Result<BTreeMap<usize, (String, f64)>, String> {
    let mut pairs = BTreeMap::new();
    let mut i = 0;
    while i < syllables.len() {
        let anchor = &line.syllables[i].anchor;
        let choice = &local[anchor];
        if let Some(key) = choice["join_next_as"].as_str() {
            if !syllables[i].word_start
                || syllables.get(i + 1).is_none()
                || syllables.get(i + 2).is_some_and(|s| !s.word_start)
                || (line.syllables[i].quarter + line.syllables[i].duration
                    - line.syllables[i + 1].quarter)
                    .abs()
                    > 1e-9
                || !local[&line.syllables[i + 1].anchor].is_null()
            {
                return Err(format!(
                    "{anchor}: join needs two adjacent syllables covering complete words and no override on the second"
                ));
            }
            let reading = lex.resolve_word(key, accent)?;
            let [phones] = reading.syllables.as_slice() else {
                return Err(format!("{anchor}: join needs a single-syllable reading"));
            };
            let mut art = Settings::default().word(key, 0, &reading.syllables)?[0];
            if let Some(original) = syllables[i].articulation {
                art.emphasis = original.emphasis;
                art.emphasis_source = original.emphasis_source;
                art.release = original.release;
                art.width = original.width;
                if original.stress_source != "lexicon" {
                    art.stress = original.stress;
                    art.stress_source = original.stress_source;
                }
            }
            let next = syllables.remove(i + 1);
            let item = &mut syllables[i];
            item.notes.extend(next.notes);
            item.phones = phones.clone();
            item.articulation = Some(art);
            item.weak = reading.weak
                && current[i..=i + 1]
                    .iter()
                    .all(|e| e["permissions"]["weak-forms"] != "forbidden");
            let removed = line.syllables.remove(i + 1);
            line.syllables[i].duration += removed.duration;
            let mut joined = current.remove(i + 1);
            let event = &mut current[i];
            event["notes"]
                .as_array_mut()
                .unwrap()
                .append(joined["notes"].as_array_mut().unwrap());
            event["end"] = joined["end"].clone();
            event["joined"] = json!({"anchor":joined["anchor"],"word":joined["word"],"occurrence":joined["occurrence"]});
            event["sung_as"] = json!(key);
            event["weak"] = json!(item.weak);
        }
        if let Some(set) = choice["target"].as_str() {
            syllables[i].phones.nucleus = accent.target(set)?;
        }
        if let Some(pair) = choice.get("vowel_pair") {
            let target =
                |name: &str| accent.target(pair[name].as_str().ok_or("missing vowel set")?);
            let first = target("from")?;
            let last = target("to")?;
            let turn = pair["turn"].as_f64().ok_or("missing vowel turn")?;
            let (before, after) = syllables.split_at_mut(i);
            let item = &mut after[0];
            if let Some(art) = &mut item.articulation
                && art.glide
            {
                item.phones.onset.pop();
                art.glide = false;
                if !item.word_start
                    && let Some(previous) = before.last_mut()
                {
                    previous.phones.redistribute(&mut item.phones);
                    current[i - 1]["phones"] = json!(previous.phones);
                }
            }
            item.phones.nucleus = first;
            pairs.insert(i, (last, turn));
        }
        current[i]["phones"] = json!(syllables[i].phones);
        current[i]["articulation"] = json!(syllables[i].articulation);
        i += 1;
    }

    Ok(pairs)
}

// Both targets share the same syllable and the same pitch control track.
fn divide_vowels(
    segments: &mut Vec<Segment>,
    pairs: BTreeMap<usize, (String, f64)>,
    line: &Line,
) -> Result<(), String> {
    for (i, (target, turn)) in pairs.into_iter().rev() {
        let pos = segments
            .iter()
            .position(|g| g.syl == i && g.role == "nuc")
            .unwrap();
        let g = &mut segments[pos];
        let mut second = g.clone();
        let boundary = g.t0 + (g.t1 - g.t0) * turn;
        if (boundary - g.t0).min(g.t1 - boundary) < 0.04 {
            return Err(format!(
                "{}: too short for two vowels",
                line.syllables[i].anchor
            ));
        }
        g.t1 = boundary;
        second.t0 = boundary;
        second.ph = target;
        segments.insert(pos + 1, second);
    }

    Ok(())
}

impl VocalPlan {
    pub(crate) fn new(
        written: Vec<Value>,
        sung: BTreeMap<usize, Vec<SungSyllable>>,
        lines: &[Line],
        settings: &[Value],
        lex: &Lexicon,
        accent: &Accent,
        editor: Option<(
            usize,
            &[crate::assignment::Mapping],
            &crate::performance::Timeline,
        )>,
    ) -> Result<Self, String> {
        let mut phrases = BTreeMap::new();
        let mut timings = Random::seeded(11);
        let mut source = written.into_iter();
        let mut events = Vec::new();
        for (index, mut syllables) in sung {
            let mut line = lines[index].clone();
            if syllables.len() != line.syllables.len() {
                return Err("incomplete sung phrase".into());
            }
            let mut current: Vec<_> = source.by_ref().take(syllables.len()).collect();
            // An anticipated beat borrows the end of the preceding pitch.
            // Retain the notated spans in the source notes of the report.
            for i in 1..syllables.len() {
                let at = syllables[i].notes[0].start;
                let last = syllables[i - 1].notes.last_mut().unwrap();
                if at < last.start + last.duration {
                    if at <= last.start {
                        return Err(format!(
                            "anticipation consumes a pitch at {}",
                            line.syllables[i].anchor
                        ));
                    }
                    last.duration = at - last.start;
                    current[i - 1]["end"] = json!(at);
                }
            }
            let local = &settings[index]["syllables"];
            // Consume the written phrase's draws even when a local reading
            // removes consonants. Later phrases retain their original timing.
            let mut replay = timings.clone();
            let mut segments = line_segments(&syllables, 1., &mut timings, true)?;
            let mut mapped = false;
            if let Some((_, mappings, time)) = editor.filter(|(i, _, _)| *i == index) {
                for m in mappings {
                    m.apply(&mut syllables, &mut line, &mut current, accent, time)?;
                    mapped = true;
                }
            }
            let mut divisions = BTreeMap::new();
            if mapped
                || local.as_object().is_some_and(|fields| {
                    fields.values().any(|v| {
                        v.get("join_next_as").is_some()
                            || v.get("vowel_pair").is_some()
                            || v.get("target").is_some()
                    })
                })
            {
                divisions = readings(&mut syllables, &mut line, &mut current, local, lex, accent)?;
                segments = line_segments(&syllables, 1., &mut replay, true)?;
            }
            for (i, event) in current.iter_mut().enumerate() {
                let at = &line.syllables[i].anchor;
                let Some(delta) = local[at]["release_seconds"].as_f64() else {
                    continue;
                };
                let end = event["notes"].as_array().unwrap().last().unwrap()["end"]
                    .as_f64()
                    .unwrap()
                    + delta;
                let last = syllables[i].notes.last_mut().unwrap();
                let next = segments.iter().find(|g| g.syl == i + 1);
                let limit = next.map_or(last.start + last.duration, |g| {
                    g.t0.min(last.start + last.duration)
                });
                if end > limit + 0.00001 || end <= last.start {
                    return Err(format!(
                        "{at}: release must keep the final pitch and respect the next attack or rest"
                    ));
                }
                let old = segments.iter().rev().find(|g| g.syl == i).unwrap().t1;
                for g in segments.iter_mut().filter(|g| g.syl == i && g.role != "on") {
                    if g.role == "off" {
                        g.t0 += end - old;
                    }
                    g.t1 += end - old;
                    if g.role == "nuc" && g.t1 - g.t0 < 0.04 {
                        return Err(format!(
                            "{at}: leave 40 ms for the vowel plus closing consonants"
                        ));
                    }
                }
                last.duration = end - last.start;
                event["end"] = json!(end);
            }
            divide_vowels(&mut segments, divisions, &line)?;
            if mapped {
                for g in &segments {
                    if current[g.syl]["unit"].is_array() && g.role == "nuc" && g.t1 - g.t0 < 0.04 {
                        return Err(format!(
                            "{}: move the division to leave at least 40 ms per vowel",
                            line.syllables[g.syl].anchor
                        ));
                    }
                }
            }
            for segment in &segments {
                let event = &mut current[segment.syl];
                if event["acoustic_start"].is_null() {
                    event["acoustic_start"] = json!(segment.t0);
                    event["segments"] = json!([]);
                }
                event["acoustic_end"] = json!(segment.t1);
                event["segments"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!(segment));
            }
            events.extend(current);
            let notes = syllables
                .iter()
                .zip(&line.syllables)
                .map(|(s, setting)| Note::sung(s, setting.charge, setting.level))
                .collect();
            phrases.insert(
                index,
                Phrase {
                    segments,
                    notes,
                    expression: line,
                },
            );
        }
        Ok(Self {
            events,
            phrases,
            windows: None,
        })
    }

    pub(crate) fn origin(&self, index: usize) -> Result<f64, String> {
        // Leave room for the breath even if the attack precedes beat zero.
        Ok(self
            .phrases
            .get(&index)
            .ok_or("no sung phrase at this line")?
            .segments[0]
            .t0
            - 0.55)
    }

    pub fn audition(
        &self,
        index: usize,
        profile: Value,
        compiled: Vec<u8>,
    ) -> Result<Vec<f64>, String> {
        let phrase = self
            .phrases
            .get(&index)
            .ok_or("no sung phrase at this line")?;
        let mut segments = phrase.segments.clone();
        let mut notes = phrase.notes.clone();
        let shift = -self.origin(index)?;
        for s in &mut segments {
            s.t0 += shift;
            s.t1 += shift;
        }
        for n in &mut notes {
            n.time += shift;
            for (t, _) in &mut n.continuations {
                *t += shift;
            }
        }
        let duration = segments.last().unwrap().t1 + 0.5;
        if !(0.1..=180.).contains(&duration) {
            return Err("invalid audition duration".into());
        }
        let line = &phrase.expression;
        // Pitches already include the production's transposition.
        let voice = Voice {
            profile,
            compiled,
            transpose: 0.,
            arc: line.arc[..4].try_into().unwrap(),
        };
        let controls = Clock::new(duration).controls(&voice, &notes, &segments, Some(line))?;
        packet::synthesise(
            &voice,
            &segments,
            &notes,
            &controls,
            duration,
            index,
            &line.persona,
        )
    }
}
