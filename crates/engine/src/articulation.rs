//! Resolve phrase-local choices against already assigned words, before timing.
use crate::{
    diction::Syllable,
    score::{Connection, Stress},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    stress: Option<bool>,
    glides: Option<bool>,
    syllables: Option<Vec<Choice>>,
}

#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Choice {
    reading: Option<String>,
    stress: Option<Stress>,
    connection: Option<Connection>,
    emphasis: Option<Emphasis>,
    transition: Option<Transition>,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Emphasis {
    Subdued,
    Normal,
    Emphasised,
    StronglyEmphasised,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Transition {
    Earlier,
    Later,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Resolved {
    pub stress: Stress,
    pub stress_source: &'static str,
    pub emphasis: Emphasis,
    pub glide: bool,
    pub transition: Option<Transition>,
}

impl Resolved {
    pub(crate) fn weight(self) -> f64 {
        match self.stress {
            Stress::Primary => 1.,
            Stress::Secondary => 0.5,
            Stress::Unstressed => 0.,
        }
    }
    pub(crate) fn focus(self) -> f64 {
        match self.emphasis {
            Emphasis::Subdued => -1.,
            Emphasis::Normal => 0.,
            Emphasis::Emphasised => 1.,
            Emphasis::StronglyEmphasised => 2.,
        }
    }
}

impl Settings {
    pub(crate) fn guided(marks: &[crate::score::Reading]) -> Self {
        Self {
            syllables: Some(
                marks
                    .iter()
                    .map(|mark| Choice {
                        stress: mark.stress,
                        connection: mark.connection,
                        ..Choice::default()
                    })
                    .collect(),
            ),
            ..Self::default()
        }
    }

    pub(crate) fn retain_phrase(
        &mut self,
        first: usize,
        count: usize,
        total: usize,
    ) -> Result<(), String> {
        self.check_count(total)?;
        if let Some(choices) = &mut self.syllables {
            *choices = choices[first..first + count].to_vec();
        }
        Ok(())
    }

    pub(crate) fn check_count(&self, count: usize) -> Result<(), String> {
        if self.syllables.as_ref().is_some_and(|s| s.len() != count) {
            return Err(format!("expected {count} articulation choices in phrase"));
        }
        Ok(())
    }

    pub(crate) fn word(
        &self,
        word: &str,
        first: usize,
        phones: &[Syllable],
    ) -> Result<Vec<Resolved>, String> {
        let choices = self
            .syllables
            .as_ref()
            .map(|s| &s[first..first + phones.len()]);
        let mut choices =
            choices.map_or_else(|| vec![Choice::default(); phones.len()], |s| s.to_vec());
        if choices.iter().skip(1).any(|c| c.reading.is_some()) {
            return Err(format!("{word}: put the reading on the first syllable"));
        }
        let mut sources = choices
            .iter()
            .map(|c| {
                if c.stress.is_some() {
                    "override"
                } else {
                    "lexicon"
                }
            })
            .collect::<Vec<_>>();
        if let Some(text) = choices[0].reading.take() {
            let guide =
                crate::interpretation::reading(&serde_json::json!({"reading":text}), phones.len())
                    .map_err(|(_, msg)| format!("{word}: {msg}"))?;
            if guide.len() != phones.len() {
                return Err(format!(
                    "{word}: {} syllables need a new assignment. The score has {}.",
                    guide.len(),
                    phones.len()
                ));
            }
            if !crate::interpretation::matches_spelling(&guide, word) {
                return Err(format!("The reading must spell {word}"));
            }
            for (i, mark) in guide.iter().enumerate() {
                if let Some(stress) = mark.stress {
                    if choices[i].stress.is_some_and(|s| s != stress) {
                        return Err(format!("{word}: conflicting stress on syllable {}", i + 1));
                    }
                    choices[i].stress = Some(stress);
                    sources[i] = "reading";
                }
            }
        }
        let primary = choices
            .iter()
            .filter(|c| c.stress == Some(Stress::Primary))
            .count();
        if primary > 1 {
            return Err(format!(
                "{word} at syllable {}: conflicting primary stresses",
                first + 1
            ));
        }
        phones
            .iter()
            .enumerate()
            .map(|(i, ph)| {
                let choice = &choices[i];
                let stress = choice.stress.unwrap_or(match ph.stress {
                    _ if self.stress == Some(false) => Stress::Unstressed,
                    1 if primary == 0 => Stress::Primary,
                    2 => Stress::Secondary,
                    _ => Stress::Unstressed,
                });
                let fail = |reason: &str| format!("{word} at syllable {}: {reason}", first + i + 1);
                let sliding = matches!(ph.onset.last().map(String::as_str), Some("Y" | "W"));
                let glide = match choice.connection {
                    Some(Connection::Glide) if !sliding => {
                        return Err(fail("reading has no glide into this vowel"));
                    }
                    Some(Connection::Separate) if sliding => {
                        return Err(fail(
                            "separate vowels need a compatible reading and note assignment",
                        ));
                    }
                    Some(Connection::Glide) => true,
                    Some(Connection::Separate) => false,
                    None => sliding && i > 0 && self.glides != Some(false),
                };
                if choice.transition.is_some() && !concert_voice::is_diphthong(&ph.nucleus) {
                    return Err(fail("transition requires a diphthong in this accent"));
                }
                Ok(Resolved {
                    stress,
                    stress_source: if choice.stress.is_some() {
                        sources[i]
                    } else if self.stress == Some(false) {
                        "disabled"
                    } else if primary > 0 && ph.stress == 1 {
                        "moved primary"
                    } else {
                        "lexicon"
                    },
                    glide,
                    transition: choice.transition,
                    emphasis: choice.emphasis.unwrap_or(Emphasis::Normal),
                })
            })
            .collect()
    }
}
