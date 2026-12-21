//! Derive whole words without discarding the notation that supplied them.
use super::{Link, Part, Pitch};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Syllabic {
    Single,
    Begin,
    Middle,
    End,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lyric {
    pub verse: String,
    pub text: String,
    pub syllabic: Option<Syllabic>,
    pub extend: Option<Link>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Syllable {
    pub text: String,
    /// Indices in the part's written note list, including held notes.
    pub notes: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub part: String,
    pub voice: String,
    pub verse: String,
    pub text: String,
    pub syllables: Vec<Syllable>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stress {
    Unstressed,
    Secondary,
    Primary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Connection {
    Glide,
    Separate,
}

/// Sparse guide for one sung syllable. Missing choices inherit independently.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Reading {
    pub pronunciation: Option<String>,
    pub stress: Option<Stress>,
    pub connection: Option<Connection>,
}

impl Word {
    /// Pair a proposed reading with this occurrence without moving any notes.
    pub fn align<'a>(
        &'a self,
        guide: &'a [Reading],
    ) -> Result<Vec<(&'a Syllable, &'a Reading)>, String> {
        if guide.len() != self.syllables.len() {
            return Err(format!(
                "{} voice {} verse {}: {:?} has {} syllables, guide has {}",
                self.part,
                self.voice,
                self.verse,
                self.text,
                self.syllables.len(),
                guide.len()
            ));
        }
        Ok(self.syllables.iter().zip(guide).collect())
    }
}

type Assignment = (usize, usize); // word, syllable

#[derive(Default)]
struct Line {
    unfinished: Option<usize>,
    extension: Option<Assignment>,
}

impl Line {
    fn assign(
        &mut self,
        words: &mut Vec<Word>,
        part: &str,
        voice: &str,
        lyric: &Lyric,
    ) -> Result<Assignment, String> {
        if lyric.text.is_empty() {
            let held = self.extension.ok_or("extension without a syllable")?;
            if lyric.extend == Some(Link::Stop) {
                self.extension = None;
            }
            return Ok(held);
        }
        let boundary = lyric.syllabic.unwrap_or(Syllabic::Single);
        let index = match boundary {
            Syllabic::Begin | Syllabic::Single => {
                if self.unfinished.is_some() {
                    return Err("new word before previous word ended".into());
                }
                words.push(Word {
                    part: part.into(),
                    voice: voice.into(),
                    verse: lyric.verse.clone(),
                    text: String::new(),
                    syllables: vec![],
                });
                words.len() - 1
            }
            Syllabic::Middle | Syllabic::End => {
                self.unfinished.ok_or("missing beginning of word")?
            }
        };
        self.unfinished = matches!(boundary, Syllabic::Begin | Syllabic::Middle).then_some(index);
        let word = &mut words[index];
        word.text.push_str(&lyric.text);
        let assignment = (index, word.syllables.len());
        word.syllables.push(Syllable {
            text: lyric.text.clone(),
            notes: vec![],
        });
        self.extension = (lyric.extend == Some(Link::Start)).then_some(assignment);
        Ok(assignment)
    }
}

impl Part {
    /// Keep verses independent even when a tie and an explicit extension coincide.
    pub fn words(&self) -> Result<Vec<Word>, String> {
        let mut words: Vec<Word> = vec![];
        let mut voices = BTreeMap::<_, BTreeMap<&str, Line>>::new();
        let mut ties = BTreeMap::new();
        for (i, located) in self.notes.iter().enumerate() {
            let note = &located.value;
            let time = self.clock.time(note.position)?;
            let lines = voices.entry(&note.voice).or_default();
            let pitch = match note.pitch {
                Pitch::Pitched { midi, .. } => Some(midi),
                Pitch::Unpitched => None,
                Pitch::Rest => {
                    for line in lines.values_mut() {
                        line.extension = None;
                    }
                    continue;
                }
            };
            let mut assignments = BTreeMap::<&str, Assignment>::new();
            if matches!(note.tie, Some(Link::Continue | Link::Stop)) {
                assignments = ties.remove(&(&note.voice, pitch, time)).unwrap_or_default();
            }
            // A start and stop may enclose notes with no lyric element.
            for (&verse, line) in lines.iter() {
                if let Some((w, s)) = line.extension {
                    let first = words[w].syllables[s].notes[0];
                    if self.notes[first].value.position != note.position {
                        assignments.entry(verse).or_insert((w, s));
                    }
                }
            }
            let mut written = BTreeSet::new();
            for raw in &note.lyrics {
                let lyric = &raw.value;
                if !written.insert(&lyric.verse) {
                    return Err(format!(
                        "{} verse {} at {:?}: duplicate lyric",
                        self.id, lyric.verse, raw.span
                    ));
                }
                let line = lines.entry(&lyric.verse).or_default();
                let assignment = line
                    .assign(&mut words, &self.id, &note.voice, lyric)
                    .map_err(|e| {
                        format!("{} verse {} at {:?}: {e}", self.id, lyric.verse, raw.span)
                    })?;
                assignments.insert(&lyric.verse, assignment);
            }
            for &(w, s) in assignments.values() {
                words[w].syllables[s].notes.push(i);
            }
            if matches!(note.tie, Some(Link::Start | Link::Continue)) {
                ties.insert(
                    (&note.voice, pitch, time.add_checked(note.duration)?),
                    assignments,
                );
            }
        }
        for line in voices.values().flat_map(|lines| lines.values()) {
            if let Some(i) = line.unfinished {
                let word = &words[i];
                return Err(format!(
                    "{} verse {}: unfinished word {:?}",
                    self.id, word.verse, word.text
                ));
            }
        }
        Ok(words)
    }
}
