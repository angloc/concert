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
pub(crate) mod tracks;

#[derive(Clone, PartialEq, Deserialize)]
pub struct Preview {
    #[serde(flatten)]
    pub sources: PhraseSources,
    pub profile: Value,
    pub compiled: Vec<u8>,
    pub transpose: f64,
    pub arc: [f64; 4],
    pub syllable_count: usize,
}
pub(crate) struct Note {
    pub(crate) midi: f64,
    pub(crate) time: f64,
    pub(crate) duration: f64,
    pub(crate) continuations: Vec<(f64, f64)>,
    pub(crate) weak: bool,
    pub(crate) level_db: f64,
    pub(crate) level: Option<f64>,
}

pub fn render(mut request: Preview) -> Result<Vec<f64>, String> {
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
                    * tracks::dynamic(request.arc, (s.notes[0].start - first) / duration))
                .round();
                gains[index] = 2. * (level as f64 - base);
            }
        }
        super::timing::warp(&mut syllables, edit, first - source.start.1, 0., quarter)?;
    }
    let mut notes = Vec::new();
    for (i, syl) in syllables.iter_mut().enumerate() {
        let weak = matches!(
            syl.text
                .trim_matches(|c: char| c.is_ascii_punctuation())
                .to_ascii_lowercase()
                .as_str(),
            "the"
                | "and"
                | "are"
                | "in"
                | "or"
                | "as"
                | "to"
                | "am"
                | "an"
                | "at"
                | "for"
                | "that"
                | "it's"
                | "with"
        );
        let continuations = syl
            .notes
            .iter()
            .skip(1)
            .map(|n| (0.55 + (n.start - first) * quarter, f64::from(n.midi)))
            .collect();
        for n in &mut syl.notes {
            n.start = 0.55 + (n.start - first) * quarter;
            n.duration *= quarter;
        }
        let start = &syl.notes[0];
        let last = syl.notes.last().unwrap();
        notes.push(Note {
            midi: f64::from(start.midi),
            time: start.start,
            duration: last.start + last.duration - start.start,
            continuations,
            weak,
            level_db: gains[i],
            level: None,
        });
    }
    let end = notes.last().unwrap().time + notes.last().unwrap().duration;
    if !end.is_finite() || !(0.1..=180.).contains(&end) {
        return Err("invalid preview duration".into());
    }
    let segments = line_segments(&syllables, 1., &mut Random::seeded(11), true)?;
    let duration = end + 0.5;
    let samples = tracks::Clock::new(duration).controls(&request, &notes, &segments, [0.5, 0.5]);
    packet::synthesise(&request, &segments, &notes, &samples, duration)
}
