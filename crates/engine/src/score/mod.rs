//! Written notation shared by native and offline readers, before performance edits.
mod abc;
mod harmony;
mod lyrics;
mod musicxml;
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
    // Layout evidence belongs to the source, outside musical equality.
    pub(crate) starts_lyric_line: bool,
}

impl Span {
    pub fn new(source: &str, bytes: Range<usize>) -> Result<Self, String> {
        if bytes.start > bytes.end {
            return Err(format!("reversed source range in {source}"));
        }
        Ok(Self {
            source: source.into(),
            bytes,
            starts_lyric_line: false,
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

pub const MAX_SCORE_BYTES: usize = 16 * 1024 * 1024;

/// Read one authored score from memory. The caller retains the bytes for diagnostics.
pub fn read_score(source: &str, data: &[u8]) -> Result<Score, String> {
    if data.len() > MAX_SCORE_BYTES {
        return Err(format!("{source}: score exceeds 16 MiB input limit"));
    }
    let ext = source.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if ext == "mxl" || data.starts_with(b"PK\x03\x04") {
        return musicxml::archive(source, data).map_err(|e| format!("{source}: {e}"));
    }
    let text = std::str::from_utf8(data).map_err(|e| format!("{source}: {e}"))?;
    if matches!(ext.as_str(), "xml" | "musicxml")
        || text
            .trim_start_matches('\u{feff}')
            .trim_start()
            .starts_with('<')
    {
        musicxml::read(source, text).map_err(|e| format!("{source}: {e}"))
    } else {
        read_abc(source, text)
    }
}

/// The two hosts expose the same part list before a production is selected.
pub fn catalogue(source: &str, data: &[u8]) -> Result<Vec<u8>, String> {
    let score = read_score(source, data)?;
    // Keep wire order stable with or without serde_json preserve_order on the host.
    let parts: Vec<_> = score
        .parts
        .iter()
        .map(|p| {
            serde_json::json!({
                "bars":p.clock.bars().len(),"id":p.id,"name":p.name,"notes":p.notes.len()
            })
        })
        .collect();
    serde_json::to_vec(&serde_json::json!({"parts":parts,"title":score.title}))
        .map_err(|e| e.to_string())
}
