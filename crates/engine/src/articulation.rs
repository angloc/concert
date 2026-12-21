//! Resolve phrase-local choices against already assigned words, before timing.
use crate::{
    diction::Syllable,
    score::{Connection, Stress},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub(crate) phrase: Option<Phrasing>,
    #[serde(default)]
    pub(crate) mappings: Vec<crate::assignment::Mapping>,
    stress: Option<bool>,
    glides: Option<bool>,
    syllables: Option<Vec<Choice>>,
}

#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Choice {
    delivery: Option<Delivery>,
    reading: Option<String>,
    stress: Option<Stress>,
    connection: Option<Connection>,
    word_emphasis: Option<Emphasis>,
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
    pub emphasis_source: &'static str,
    pub connection_source: &'static str,
    pub glide: bool,
    pub transition: Option<Transition>,
    #[serde(skip)]
    pub(crate) width: Option<f64>,
    #[serde(skip)]
    pub(crate) release: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) movement: Option<[f64; 2]>,
}

#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Delivery {
    gain_db: Option<f64>,
    late_seconds: Option<f64>,
    release_seconds: Option<f64>,
    join_next_as: Option<String>,
    vowel_pair: Option<Pair>,
    #[serde(default)]
    single_vowel: bool,
    target: Option<String>,
    movement: Option<[f64; 2]>,
}
#[derive(Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Pair {
    from: String,
    to: String,
    turn: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    width: Option<f64>,
}

#[derive(Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Phrasing {
    tempo_percent: Option<f64>,
    end_percent: Option<f64>,
    gain_db: Option<f64>,
}
impl Phrasing {
    pub(crate) fn apply(&self, line: &mut crate::expression::Line) -> Result<(), String> {
        let tempo = self.tempo_percent.unwrap_or(100.);
        let end = self.end_percent.unwrap_or(100.);
        let gain = self.gain_db.unwrap_or(0.);
        if !(50.0..=200.).contains(&tempo)
            || !(50.0..=200.).contains(&end)
            || !(-24.0..=12.).contains(&gain)
        {
            return Err("Phrase timing needs 50–200% and gain needs −24 to +12 dB".into());
        }
        for s in &mut line.syllables {
            s.stretch *= 100. / tempo;
            s.charge += gain;
        }
        line.rest_stretch *= 100. / tempo;
        if let Some(last) = line.syllables.last_mut() {
            last.stretch *= end / 100.;
        }
        Ok(())
    }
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
    pub(crate) fn active(&self, line: &crate::expression::Line) -> Result<Self, String> {
        self.check_count(line.syllables.len())?;
        let mut active = self.clone();
        let mut used = std::collections::BTreeSet::new();
        for m in &self.mappings {
            let span = m.range(line)?;
            for i in span.clone() {
                if !used.insert(i) {
                    return Err("Overlapping sung assignments".into());
                }
                let choices = active.syllables.as_mut().ok_or("Missing source choices")?;
                if choices[i] != Choice::default() && !m.set_aside {
                    return Err(format!(
                        "{}: confirm which choices to set aside",
                        line.syllables[i].anchor
                    ));
                }
                choices[i] = Choice::default();
            }
        }
        Ok(active)
    }

    pub(crate) fn has_delivery(&self) -> bool {
        !self.mappings.is_empty()
            || self
                .syllables
                .iter()
                .flatten()
                .any(|c| c.delivery.is_some())
    }

    pub(crate) fn overlay(
        &self,
        phrase: &mut serde_json::Value,
        line: &crate::expression::Line,
    ) -> Result<(), String> {
        self.check_count(line.syllables.len())?;
        let Some(choices) = &self.syllables else {
            return Ok(());
        };
        for (s, c) in line.syllables.iter().zip(choices) {
            let Some(d) = &c.delivery else { continue };
            let local = &mut phrase["syllables"][&s.anchor];
            if let Some(gain) = d.gain_db {
                if !(-24.0..=12.).contains(&gain) {
                    return Err("Gain must be between −24 and +12 dB".into());
                }
                local["gain_db"] = gain.into();
            }
            if let Some(offset) = d.late_seconds {
                local["late_seconds"] = offset.into();
            }
            if let Some(offset) = d.release_seconds {
                local["release_seconds"] = offset.into();
            }
            if let Some(key) = &d.join_next_as {
                if key.is_empty() {
                    if let Some(o) = local.as_object_mut() {
                        o.remove("join_next_as");
                    }
                } else {
                    local["join_next_as"] = key.clone().into();
                }
            }
            if d.movement.is_some()
                && let Some(fields) = local.as_object_mut()
            {
                fields.remove("vowel_pair");
            }
            if let Some(target) = &d.target {
                if d.vowel_pair.is_some() || d.single_vowel {
                    return Err("Choose a single target or a vowel pair".into());
                }
                if let Some(fields) = local.as_object_mut() {
                    fields.remove("vowel_pair");
                }
                local["target"] = target.clone().into();
            }
            if let Some(pair) = &d.vowel_pair {
                if pair
                    .width
                    .is_some_and(|w| w <= 0. || w / 2. > pair.turn.min(1. - pair.turn) + 1e-9)
                {
                    return Err("Keep vowel movement inside the vowel".into());
                }
                if d.single_vowel || !(0. < pair.turn && pair.turn < 1.) {
                    return Err("Choose one vowel or a turn between 0 and 100%".into());
                }
                local["vowel_pair"] = serde_json::json!(pair);
            } else if d.single_vowel
                && let Some(o) = local.as_object_mut()
            {
                o.remove("vowel_pair");
            }
        }
        for m in &self.mappings {
            let span = m.range(line)?;
            if span.start > 0
                && phrase["syllables"][&line.syllables[span.start - 1].anchor]["join_next_as"]
                    .is_string()
            {
                return Err("Sing the preceding pair separately first".into());
            }
            for at in &m.source {
                let item = &mut phrase["syllables"][at];
                if let Some(fields) = item.as_object_mut() {
                    fields.remove("join_next_as");
                    fields.remove("vowel_pair");
                    if fields.is_empty() {
                        *item = serde_json::Value::Null;
                    }
                }
            }
            if m.division.is_none() {
                phrase["syllables"][&m.source[0]]["join_next_as"] = serde_json::json!(m.reading);
            }
        }
        for (i, pair) in line.syllables.windows(2).enumerate() {
            if phrase["syllables"][&pair[0].anchor]["join_next_as"].is_string()
                && choices[i + 1] != Choice::default()
            {
                return Err("Edit the first word of the pair or sing the words separately".into());
            }
        }
        Ok(())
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
        self.guided_word(word, first, phones, &[])
    }

    pub(crate) fn guided_word(
        &self,
        word: &str,
        first: usize,
        phones: &[Syllable],
        marks: &[crate::score::Reading],
    ) -> Result<Vec<Resolved>, String> {
        if !marks.is_empty() && marks.len() != phones.len() {
            return Err(format!("{word}: wrong number of guide marks"));
        }
        let choices = self
            .syllables
            .as_ref()
            .map(|s| {
                s.get(first..first + phones.len())
                    .ok_or("word extends beyond this phrase")
            })
            .transpose()?;
        let mut choices =
            choices.map_or_else(|| vec![Choice::default(); phones.len()], |s| s.to_vec());
        if choices.iter().skip(1).any(|c| c.reading.is_some()) {
            return Err(format!("{word}: put the reading on the first syllable"));
        }
        if choices.iter().skip(1).any(|c| c.word_emphasis.is_some()) {
            return Err(format!("{word}: put word emphasis on the first syllable"));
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
        let moved = choices.iter().any(|c| c.stress == Some(Stress::Primary));
        for (i, mark) in marks.iter().enumerate() {
            let local = &mut choices[i];
            local.connection = local.connection.or(mark.connection);
            if local.stress.is_none() && mark.stress.is_some() {
                local.stress = if moved && mark.stress == Some(Stress::Primary) {
                    Some(Stress::Unstressed)
                } else {
                    mark.stress
                };
                sources[i] = if local.stress == mark.stress {
                    "guide"
                } else {
                    "moved primary"
                };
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
        let stresses: Vec<_> = phones
            .iter()
            .zip(&choices)
            .map(|(ph, choice)| {
                choice.stress.unwrap_or(match ph.stress {
                    _ if self.stress == Some(false) => Stress::Unstressed,
                    1 if primary == 0 => Stress::Primary,
                    2 => Stress::Secondary,
                    _ => Stress::Unstressed,
                })
            })
            .collect();
        // Follow the effective primary, then the first secondary. A word with
        // no stress can still be emphasised without inventing lexical stress.
        let focus = stresses
            .iter()
            .position(|s| *s == Stress::Primary)
            .or_else(|| stresses.iter().position(|s| *s == Stress::Secondary))
            .unwrap_or(0);
        phones
            .iter()
            .enumerate()
            .map(|(i, ph)| {
                let stress = stresses[i];
                let choice = &choices[i];
                let (emphasis, emphasis_source) = match (choice.emphasis, choices[0].word_emphasis)
                {
                    (Some(e), _) => (e, "syllable"),
                    (None, Some(e)) if i == focus => (e, "word"),
                    _ => (Emphasis::Normal, "default"),
                };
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
                let movement = choice.delivery.as_ref().and_then(|d| d.movement);
                if let Some([left, right]) = movement
                    && (!(0.0..right).contains(&left)
                        || right > 1.
                        || !concert_voice::is_diphthong(&ph.nucleus)
                        || choice.transition.is_some()
                        || choice
                            .delivery
                            .as_ref()
                            .is_some_and(|d| d.vowel_pair.is_some() || d.target.is_some()))
                {
                    return Err(fail(
                        "choose an ordered movement inside a natural diphthong",
                    ));
                }
                Ok(Resolved {
                    movement,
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
                    release: choice
                        .delivery
                        .as_ref()
                        .is_some_and(|d| d.release_seconds.is_some()),
                    width: choice
                        .delivery
                        .as_ref()
                        .and_then(|d| d.vowel_pair.as_ref())
                        .and_then(|p| p.width),
                    transition: choice.transition,
                    emphasis,
                    emphasis_source,
                    connection_source: if marks.get(i).is_some_and(|m| m.connection.is_some()) {
                        "guide"
                    } else {
                        "pronunciation"
                    },
                })
            })
            .collect()
    }
}
