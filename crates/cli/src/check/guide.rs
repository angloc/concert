use super::*;
use concert_engine::{
    diction::{Accent, Lexicon},
    interpretation::{matches_spelling, reading},
    performance::Selection,
    score::Word,
};
use std::collections::HashMap;

pub(super) use concert_engine::performance::normal;

#[derive(Default)]
pub(super) struct Guide {
    file: PathBuf,
    entries: Vec<Value>,
    matched: Vec<bool>,
}
impl Guide {
    pub fn load(resource: &Value) -> Checked<Self> {
        if resource.is_null() {
            return Ok(Self::default());
        }
        let file = path(resource).to_owned();
        let entries = list(&document(&file, "guide")?["readings"]).to_vec();
        Ok(Self {
            file,
            matched: vec![false; entries.len()],
            entries,
        })
    }
    pub fn finish(&self) -> Checked<()> {
        if let Some(i) = self.matched.iter().position(|m| !*m) {
            return Err(error(
                &self.file,
                &format!("/readings/{i}"),
                "unavailable-reading",
                "No matching word, occurrence and accent in the vocal cast",
            ));
        }
        Ok(())
    }
    pub fn validate(
        &mut self,
        words: &[Word],
        accent_name: &str,
        lex: &Lexicon,
        accent: &Accent,
    ) -> Checked<Vec<Selection>> {
        let mut counts = HashMap::new();
        let mut selected = vec![];
        for word in words {
            let name = normal(&word.text);
            let count = counts.entry(name.clone()).or_insert(0u64);
            *count += 1;
            let mut layers = Vec::new();
            let mut priorities = [false; 5];

            for (i, item) in self.entries.iter().enumerate() {
                if normal(string(&item["word"])) != name
                    || item["accent"].as_str().is_some_and(|s| s != accent_name)
                    || item["occurrence"].as_u64().is_some_and(|n| n != *count)
                {
                    continue;
                }
                self.matched[i] = true;
                let fail = |key: &str, code: &str, msg: String| {
                    error(&self.file, &format!("/readings/{i}/{key}"), code, msg)
                };
                let guide = reading(item, word.syllables.len()).map_err(|(key, msg)| {
                    fail(
                        key,
                        if msg.contains("Conflicting") {
                            "conflicting-stress"
                        } else {
                            "invalid-reading"
                        },
                        msg,
                    )
                })?;
                word.align(&guide)
                    .map_err(|msg| fail("reading", "unassigned-syllable", msg))?;
                if !matches_spelling(&guide, &name) {
                    return Err(fail(
                        "reading",
                        "unavailable-reading",
                        format!("Reading does not spell '{name}'"),
                    ));
                }
                let key = item["pronunciation"].as_str().unwrap_or(&name);
                let source = if item.get("pronunciation").is_some() {
                    "pronunciation"
                } else {
                    "word"
                };
                let (phones, _) = lex
                    .pronounce(key, accent)
                    .map_err(|msg| fail(source, "unavailable-reading", msg))?;
                if phones.len() != guide.len() {
                    return Err(fail(
                        source,
                        "unavailable-reading",
                        format!(
                            "'{key}' has {} syllables, expected {}",
                            phones.len(),
                            guide.len()
                        ),
                    ));
                }
                let rank = 1
                    + u8::from(item.get("accent").is_some())
                    + 2 * u8::from(item.get("occurrence").is_some());
                if std::mem::replace(&mut priorities[rank as usize], true) {
                    return Err(fail(
                        "word",
                        "conflicting-reading",
                        format!("Multiple readings for '{name}'"),
                    ));
                }
                layers.push((rank, item["pronunciation"].as_str(), guide));
            }
            layers.sort_by_key(|layer| layer.0);
            let mut choice = Selection::default();
            for (_, key, marks) in layers {
                choice.overlay(key, marks);
            }
            selected.push(choice)
        }
        Ok(selected)
    }
}
