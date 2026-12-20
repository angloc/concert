//! Resolve phrase-local choices against already assigned words, before timing.
use crate::{
    diction::Syllable,
    score::{Connection, Stress},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    stress: Option<bool>,
    glides: Option<bool>,
    syllables: Option<Vec<Choice>>,
}

#[derive(Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Choice {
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
        let primary = choices.map_or(0, |s| {
            s.iter()
                .filter(|c| c.stress == Some(Stress::Primary))
                .count()
        });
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
                let choice = choices.map(|s| s[i]).unwrap_or_default();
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
                    glide,
                    transition: choice.transition,
                    emphasis: choice.emphasis.unwrap_or(Emphasis::Normal),
                })
            })
            .collect()
    }
}
