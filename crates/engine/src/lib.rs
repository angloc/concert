//! Resolve the selected vocal phrase directly from authored score and diction.
pub mod articulation;
mod assignment;
pub mod audition;
pub mod diction;
pub mod expression;
pub mod interpretation;
pub mod performance;
pub mod preview;
pub mod production;
pub mod score;
pub mod structure;
pub mod timing;
pub mod variation;
use concert_voice::score::{Note, VocalScore, read_vocal_part};
use diction::{Accent, Lexicon, Syllable};
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Deserialize)]
pub struct PhraseSources {
    pub abc: String,
    pub voice: String,
    pub lexicon: String,
    pub accent: Accent,
    pub articulation: Option<articulation::Settings>,
    pub edit: Option<timing::LineEdit>,
    /// Start and exclusive end as written (bar, quarter notes within the bar).
    pub start: (usize, f64),
    pub end: Option<(usize, f64)>,
}

#[derive(Clone, Serialize)]
pub struct SungNote {
    pub midi: f64,
    pub start: f64,
    pub duration: f64,
}
#[derive(Clone, Serialize)]
pub struct SungSyllable<'a> {
    pub text: &'a str,
    pub word: String,
    pub weak: bool,
    #[serde(skip)]
    pub(crate) word_start: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub articulation: Option<articulation::Resolved>,
    pub phones: Syllable,
    pub notes: Vec<SungNote>,
}

pub fn resolve(sources: &PhraseSources) -> Result<Vec<SungSyllable<'_>>, String> {
    let score = read_vocal_part(&sources.abc, &sources.voice)?;
    resolve_score(sources, &score)
}

fn resolve_score<'a>(
    sources: &PhraseSources,
    score: &VocalScore<'a>,
) -> Result<Vec<SungSyllable<'a>>, String> {
    let lexicon = Lexicon::parse(&sources.lexicon)?;
    let at = |position| {
        score
            .notes
            .iter()
            .position(|n| {
                (n.bar, n.beat) == position && n.midi.is_some() && n.lyric.is_some_and(|t| t != "_")
            })
            .ok_or_else(|| format!("no sung syllable at {position:?}"))
    };
    let first = at(sources.start)?;
    if score.notes[..first]
        .iter()
        .rev()
        .filter(|n| n.midi.is_some())
        .filter_map(|n| n.lyric)
        .find(|&text| text != "_" && text != "*")
        .is_some_and(|text| text.ends_with('-'))
    {
        return Err("phrase begins inside a word".into());
    }
    let end = sources
        .end
        .map(at)
        .transpose()?
        .unwrap_or(score.notes.len());
    let phrase = score
        .notes
        .get(first..end)
        .filter(|s| !s.is_empty())
        .ok_or("empty vocal phrase")?;
    let mut pieces: Vec<(&str, Vec<SungNote>)> = Vec::new();
    let mut tied = false;
    for Note {
        midi,
        lyric,
        tied_forward,
        start,
        duration,
        ..
    } in phrase
    {
        let Some(midi) = *midi else { continue };
        if let Some(text) = lyric.filter(|s| *s != "_" && *s != "*") {
            pieces.push((text, Vec::new()));
        } else if !tied && lyric != &Some("_") {
            return Err(format!("missing lyric at quarter {start}"));
        }
        let (_, notes) = pieces.last_mut().ok_or("phrase begins inside a syllable")?;
        if tied {
            let note = notes.last_mut().ok_or("unexpected tie")?;
            if note.midi != f64::from(midi) {
                return Err("tie changes pitch".into());
            }
            note.duration += duration;
        } else {
            notes.push(SungNote {
                midi: f64::from(midi),
                start: *start,
                duration: *duration,
            });
        }
        tied = *tied_forward;
    }

    if let Some(settings) = &sources.articulation {
        settings.check_count(pieces.len())?;
    }
    let mut result = Vec::new();
    let mut word = String::new();
    let mut pending = Vec::new();
    let mut links = false;
    for (text, notes) in pieces {
        let piece = text
            .trim_end_matches('-')
            .trim_matches([',', '.', ';', ':', '!', '?']);
        word.push_str(piece);
        pending.push((text, notes));
        if text.ends_with('-') {
            continue;
        }
        let pronunciation = lexicon.resolve_word(&word, &sources.accent)?;
        let mut sounds = pronunciation.syllables;
        if sounds.len() != pending.len() {
            return Err(format!("syllable count differs for {word}"));
        }
        if links && sounds[0].onset.is_empty() {
            sounds[0].onset.push(sources.accent.r_phone().into());
        }
        links = pronunciation.links_next && !text.ends_with([',', '.', ';', ':', '!', '?']);
        let choices = sources
            .articulation
            .as_ref()
            .map(|settings| settings.word(&word, result.len(), &sounds))
            .transpose()?;
        for (index, ((text, notes), phones)) in pending.drain(..).zip(sounds).enumerate() {
            let articulation = choices.as_ref().map(|s| s[index]);
            result.push(SungSyllable {
                text,
                word: word.clone(),
                word_start: index == 0,
                weak: pronunciation.weak
                    && !articulation.is_some_and(|a| a.weight() > 0. || a.focus() > 0.),
                articulation,
                phones,
                notes,
            });
        }
        word.clear();
    }
    if !pending.is_empty() {
        return Err("phrase ends inside a word".into());
    }
    Ok(result)
}

/// A singer design and its resolved sound targets, independent of file layout.
#[derive(Deserialize)]
pub struct SingerDesign {
    pub profile: serde_json::Value,
    pub targets: serde_json::Value,
}

impl SingerDesign {
    pub fn fit(&self) -> Result<Vec<u8>, String> {
        concert_fit::compile(&self.profile, &self.targets)
    }
}
