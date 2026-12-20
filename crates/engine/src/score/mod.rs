//! Written notation shared by native and offline readers, before performance edits.
mod abc;
mod harmony;
mod lyrics;
mod time;
pub use abc::read_abc;
pub use lyrics::*;
use std::{collections::BTreeSet, ops::Range};
pub use time::*;

/// Half-open byte range in an input document or unpacked archive member.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub source: String,
    bytes: Range<usize>,
}

impl Span {
    pub fn new(source: &str, bytes: Range<usize>) -> Result<Self, String> {
        if bytes.start > bytes.end {
            return Err(format!("reversed source range in {source}"));
        }
        Ok(Self {
            source: source.into(),
            bytes,
        })
    }
    pub fn text<'a>(&self, source: &'a str) -> Option<&'a str> {
        source.get(self.bytes.clone())
    }
}

/// Source locations are diagnostic metadata and do not affect score comparison.
#[derive(Clone, Debug)]
pub struct Located<T> {
    pub value: T,
    pub span: Span,
}
impl<T> Located<T> {
    pub fn new(value: T, span: Span) -> Self {
        Self { value, span }
    }
}
impl<T: PartialEq> PartialEq for Located<T> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}
impl<T: Eq> Eq for Located<T> {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Score {
    pub title: String,
    pub parts: Vec<Part>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub id: String,
    pub name: String,
    pub clock: Clock,
    /// Preserve document order, including simultaneous notes and staff changes.
    pub notes: Vec<Located<Note>>,
    pub marks: Vec<Located<Mark>>,
    pub chords: Vec<Located<Chord>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pitch {
    Rest,
    Unpitched,
    Pitched { midi: Fraction, spelling: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    Start,
    Continue,
    Stop,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub position: Position,
    pub duration: Fraction,
    pub pitch: Pitch,
    pub voice: String,
    pub staff: u32,
    pub hidden: bool,
    pub tie: Option<Link>,
    pub lyrics: Vec<Located<Lyric>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub position: Position,
    pub kind: String,
    pub value: String,
    pub staff: u32,
    pub end: Option<Position>,
    pub voice: Option<String>,
    pub pitch: Option<Fraction>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chord {
    pub position: Position,
    pub symbol: String,
    pub root: u8,
    pub bass: u8,
    pub staff: u32,
    pub pitch_classes: BTreeSet<u8>,
}
