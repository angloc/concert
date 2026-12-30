//! Prepare a short audition from the written melody, calibrated singer and line edit.
use super::{
    PhraseSources, resolve_score,
    timing::{Segment, line_segments},
};
use concert_voice::{Random, score::read_vocal_part};
use serde::Deserialize;
use serde_json::Value;

mod glottis;
pub(crate) mod packet;
pub(crate) mod performed;
mod singer;
pub(crate) mod tracks;

#[derive(Clone, PartialEq, Deserialize)]
pub struct Preview {
    #[serde(flatten)]
    pub sources: PhraseSources,
    #[serde(flatten)]
    pub voice: Voice,
    pub syllable_count: usize,
    pub production: Option<performed::Context>,
    pub variation: Option<crate::variation::Variation>,
    #[serde(default)]
    pub guide: Vec<crate::performance::Selection>,
}
#[derive(Clone, PartialEq, Deserialize)]
pub struct Voice {
    pub profile: Value,
    pub compiled: Vec<u8>,
    pub transpose: f64,
    #[serde(default = "crate::expression::preview_arc")]
    pub arc: [f64; 4],
}

#[derive(Clone)]
pub(crate) struct Note {
    pub(crate) midi: f64,
    pub(crate) time: f64,
    pub(crate) duration: f64,
    pub(crate) continuations: Vec<(f64, f64)>,
    pub(crate) weak: bool,
    pub(crate) word_start: bool,
    pub(crate) articulation: Option<crate::articulation::Resolved>,
    pub(crate) level_db: f64,
    pub(crate) level: Option<f64>,
}

impl Note {
    pub(crate) fn sung(s: &crate::SungSyllable, level_db: f64, level: Option<f64>) -> Self {
        let first = &s.notes[0];
        let last = s.notes.last().unwrap();
        Self {
            midi: first.midi,
            time: first.start,
            duration: last.start + last.duration - first.start,
            weak: s.weak,
            word_start: s.word_start,
            articulation: s.articulation,
            level_db,
            level,
            continuations: s.notes.iter().skip(1).map(|n| (n.start, n.midi)).collect(),
        }
    }
}

struct Prepared {
    notes: Vec<Note>,
    segments: Vec<Segment>,
    duration: f64,
}

fn prepare(request: &mut Preview) -> Result<Prepared, String> {
    let source = &mut request.sources;
    let voice_id = source
        .abc
        .lines()
        .filter_map(|line| line.strip_prefix("V:"))
        .find_map(|line| {
            let (id, attrs) = line.split_once(char::is_whitespace)?;
            let (_, name) = attrs.split_once("name=\"")?;
            (name.split('"').next()? == source.voice).then_some(id)
        })
        .unwrap_or(&source.voice);
    let score = read_vocal_part(&source.abc, voice_id)?;
    let start = score
        .notes
        .iter()
        .position(|n| (n.bar, n.beat) == source.start && n.lyric.is_some())
        .ok_or("missing preview anchor")?;
    source.end = score.notes[start..]
        .iter()
        .filter(|n| n.lyric.is_some_and(|s| s != "_" && s != "*"))
        .nth(request.syllable_count)
        .map(|n| (n.bar, n.beat));
    let quarter = 60.0 / score.quarter_bpm;
    if !quarter.is_finite() || quarter <= 0. {
        return Err("missing written tempo".into());
    }
    // Written-line auditions pronounce each word in isolation.
    source.accent.linking_r = false;
    let mut syllables = resolve_score(source, &score)?;
    if syllables.is_empty() || syllables.len() != request.syllable_count {
        return Err("preview does not match the written syllables".into());
    }
    let first = syllables[0].notes[0].start;
    let mut gains = vec![0.; syllables.len()];
    if let Some(edit) = &source.edit {
        let last = syllables.last().unwrap().notes.last().unwrap();
        let duration = last.start + last.duration - first;
        for (index, (s, item)) in syllables.iter().zip(&edit.syllables).enumerate() {
            if let Some(level) = &item.level {
                let level = ["ppp", "pp", "p", "mp", "mf", "f", "ff", "fff"]
                    .iter()
                    .position(|&v| v == level)
                    .ok_or("invalid dynamic")?;
                let base = (7.
                    * tracks::dynamic(request.voice.arc, (s.notes[0].start - first) / duration))
                .round();
                gains[index] = 2. * (level as f64 - base);
            }
        }
        super::timing::warp(&mut syllables, edit, first - source.start.1, 0., quarter)?;
    }
    let mut notes = Vec::new();
    for (i, syl) in syllables.iter_mut().enumerate() {
        for n in &mut syl.notes {
            n.start = 0.55 + (n.start - first) * quarter;
            n.duration *= quarter;
        }
        notes.push(Note::sung(syl, gains[i], None));
    }
    let end = notes.last().unwrap().time + notes.last().unwrap().duration;
    if !end.is_finite() || !(0.1..=180.).contains(&end) {
        return Err("invalid preview duration".into());
    }
    let segments = line_segments(&syllables, 1., &mut Random::seeded(11), true)?;
    let duration = end + 0.5;
    Ok(Prepared {
        notes,
        segments,
        duration,
    })
}

/// Validate the same assignment and timing used by the player before committing an edit.
pub fn inspect(mut request: Preview) -> Result<Vec<Value>, String> {
    if let Some(context) = request.production.take() {
        let mut result = context.plan(&request)?.inspect()?;
        let accent = &request.sources.accent;
        let mut examples = serde_json::json!({});
        for set in accent.targets() {
            examples[accent.target(set)?] = serde_json::json!(set);
        }
        for item in &mut result {
            if let Some((opening, _, _)) = item["units"][0]["phones"]["nucleus"]
                .as_str()
                .and_then(concert_voice::diphthong)
            {
                item["opening"] = examples[opening].clone();
            }
        }
        result[0]["examples"] = examples;
        result[0]["targets"] = serde_json::json!(accent.targets());
        return Ok(result);
    }
    let prepared = prepare(&mut request)?;
    let mut vowels = prepared.segments.iter().filter(|g| g.role == "nuc");
    let mut assignments = Vec::with_capacity(prepared.notes.len());
    for (i, note) in prepared.notes.iter().enumerate() {
        let vowel = vowels
            .next()
            .filter(|g| g.syl == i)
            .ok_or("missing vowel in preview")?;
        let vowel_ms = ((vowel.t1 - vowel.t0) * 1000.).round() as u32;
        assignments.push(serde_json::json!({
            "articulation": note.articulation,
            "notes": 1 + note.continuations.len(),
            "vowel_ms": vowel_ms
        }));
    }
    Ok(assignments)
}

pub fn render(mut request: Preview) -> Result<Vec<f64>, String> {
    if request.production.is_some() {
        return performed_audio(request).map(|(_, samples)| samples);
    }
    let Prepared {
        notes,
        segments,
        duration,
    } = prepare(&mut request)?;
    let samples = tracks::Clock::new(duration).controls(&request.voice, &notes, &segments, None)?;
    packet::synthesise(
        &request.voice,
        &segments,
        &notes,
        &samples,
        duration,
        0,
        &Value::Null,
    )
}

/// Return the production time of the first sample, including the breath lead-in.
pub fn performed_audio(mut request: Preview) -> Result<(f64, Vec<f64>), String> {
    let context = request
        .production
        .take()
        .ok_or("missing production context")?;
    let planned = context.plan(&request)?;
    let origin = planned.vocal.origin(planned.index)?;
    let samples =
        planned
            .vocal
            .audition(planned.index, request.voice.profile, request.voice.compiled)?;
    Ok((origin, samples))
}
