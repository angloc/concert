//! Time each selected phrase once, then rebase a copy for isolated playback.
use crate::{
    SungSyllable,
    expression::Line,
    preview::{Note, Voice, packet, tracks::Clock},
    timing::{Segment, line_segments},
};
use concert_voice::Random;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub struct VocalPlan {
    pub events: Vec<Value>,
    phrases: BTreeMap<usize, Phrase>,
}
struct Phrase {
    segments: Vec<Segment>,
    notes: Vec<Note>,
    expression: Line,
}

impl VocalPlan {
    pub(crate) fn new(
        mut events: Vec<Value>,
        sung: BTreeMap<usize, Vec<SungSyllable>>,
        lines: &[Line],
    ) -> Result<Self, String> {
        let mut phrases = BTreeMap::new();
        let mut timings = Random::seeded(11);
        let mut remaining = events.as_mut_slice();
        for (index, syllables) in sung {
            let line = &lines[index];
            if syllables.len() != line.syllables.len() {
                return Err("incomplete sung phrase".into());
            }
            let (current, rest) = remaining.split_at_mut(syllables.len());
            remaining = rest;
            let segments = line_segments(&syllables, 1., &mut timings, true)?;
            for segment in &segments {
                let event = &mut current[segment.syl];
                if event["acoustic_start"].is_null() {
                    event["acoustic_start"] = json!(segment.t0);
                }
                event["acoustic_end"] = json!(segment.t1);
            }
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
                    expression: line.clone(),
                },
            );
        }
        Ok(Self { events, phrases })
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
        // Leave room for the breath even if the attack precedes beat zero.
        let shift = 0.55 - segments[0].t0;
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
        let controls = Clock::new(duration).controls(&voice, &notes, &segments, Some(line));
        packet::synthesise(&voice, &segments, &notes, &controls, duration)
    }
}
