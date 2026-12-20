//! Structural input shared by checking and subsequent performance planning.
use crate::score::{Connection, Reading, Stress};
use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Automatic,
    Explicit,
}

/// Preserve the old no-rules timing of fully authored performances.
pub fn mode(document: &Value) -> Mode {
    if document.get("rules").is_none()
        && document.get("colour").is_some()
        && complete_phrases(document)
    {
        Mode::Explicit
    } else {
        Mode::Automatic
    }
}

fn marked(s: &str) -> Result<Option<Stress>, String> {
    let mut vowel = false;
    let mut stress = None;
    for c in s.nfd() {
        let mark = match c {
            '\u{301}' => Stress::Primary,
            '\u{300}' => Stress::Secondary,
            _ => {
                if !unicode_normalization::char::is_combining_mark(c) {
                    vowel = "aeiouyAEIOUY".contains(c)
                }
                continue;
            }
        };
        if !vowel {
            return Err("Stress must mark a vowel".into());
        }
        if stress.replace(mark).is_some() {
            return Err("Conflicting stress marks".into());
        }
    }
    Ok(stress)
}

/// Decode only the guide. The written word and its notation remain untouched.
pub fn reading(entry: &Value, count: usize) -> Result<Vec<Reading>, (&'static str, String)> {
    let parts: Vec<_> = entry["reading"]
        .as_str()
        .map_or_else(|| vec![""; count], |s| s.split('-').collect());
    if entry.get("reading").is_some() && parts.iter().any(|s| s.trim().is_empty()) {
        return Err(("reading", "Empty sung syllable".into()));
    }
    for key in ["stress", "connection"] {
        if let Some(values) = entry[key].as_array()
            && values.len() != parts.len()
        {
            return Err((key, "Expected one choice per sung syllable".into()));
        }
    }
    let mut primary = false;
    parts
        .into_iter()
        .enumerate()
        .map(|(i, s)| {
            let mark = marked(s).map_err(|msg| ("reading", msg))?;
            let stress = match entry["stress"][i].as_str() {
                Some("primary") => Some(Stress::Primary),
                Some("secondary") => Some(Stress::Secondary),
                Some("unstressed") => Some(Stress::Unstressed),
                _ => None,
            };
            if stress.is_some() && mark.is_some() && stress != mark {
                return Err(("stress", "Conflicting stress marks".into()));
            }
            if stress.or(mark) == Some(Stress::Primary) && std::mem::replace(&mut primary, true) {
                return Err((
                    if stress.is_some() {
                        "stress"
                    } else {
                        "reading"
                    },
                    "Conflicting primary stresses".into(),
                ));
            }
            let connection = match entry["connection"][i].as_str() {
                Some("glide") => Some(Connection::Glide),
                Some("separate") => Some(Connection::Separate),
                _ => None,
            };
            Ok(Reading {
                stress: stress.or(mark),
                pronunciation: (!s.is_empty()).then(|| s.into()),
                connection,
            })
        })
        .collect()
}

/// Compare only the guide spelling, leaving the original score text intact.
pub fn matches_spelling(guide: &[Reading], word: &str) -> bool {
    fn letters(text: &str) -> String {
        text.to_lowercase()
            .nfd()
            .filter(|c| !matches!(c, '\u{300}' | '\u{301}' | '-'))
            .collect()
    }
    let spelling: String = guide
        .iter()
        .filter_map(|s| s.pronunciation.as_deref())
        .collect();
    spelling.is_empty() || letters(&spelling) == letters(word)
}

// A fully labelled phrase list remains authoritative even with expressive rules.
pub(crate) fn complete_phrases(document: &Value) -> bool {
    document["phrases"].as_array().is_some_and(|p| {
        !p.is_empty()
            && p.iter()
                .all(|v| v.get("mood").is_some() && v.get("verse").is_some())
    })
}
