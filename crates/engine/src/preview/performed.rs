//! The bundled editor retains written indices even when two words share one sound.
use super::Preview;
use crate::{
    audition::VocalPlan,
    diction::Lexicon,
    expression,
    performance::{Selection, Singer, Timeline},
    score, structure,
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Clone, PartialEq, Deserialize)]
pub struct Context {
    #[serde(default)]
    cues: Value,
    lead: String,
    anchor: String,
    performance: Value,
    #[serde(default)]
    selectors: Value,
    #[serde(default)]
    sections: Value,
    #[serde(default)]
    offset_ms: f64,
}

pub(super) struct Planned {
    pub vocal: VocalPlan,
    pub index: usize,
    anchors: Vec<String>,
    effective: Value,
    ruler: Value,
    suggestions: Vec<Option<String>>,
    cues: Value,
}

pub(crate) fn mix_phrase(
    req: &Preview,
    performance: &Value,
    line: &expression::Line,
) -> Result<crate::audition::Phrase, String> {
    let context = Context {
        cues: Value::Null,
        lead: req.sources.voice.clone(),
        anchor: line.start.clone(),
        performance: performance.clone(),
        selectors: Value::Null,
        sections: Value::Null,
        offset_ms: 0.,
    };
    let mut planned = context.plan(req)?;
    planned
        .vocal
        .phrases
        .remove(&planned.index)
        .ok_or_else(|| "missing mixed vocal phrase".into())
}

impl Context {
    pub(super) fn plan(&self, req: &Preview) -> Result<Planned, String> {
        let src = &req.sources;
        let score = score::read_abc("score.abc", &src.abc)?;
        let find = |name: &str| {
            score
                .parts
                .iter()
                .find(|p| p.name == name)
                .ok_or_else(|| format!("unknown vocal part {name}"))
        };
        let lead = find(&self.lead)?;
        let part = find(&src.voice)?;
        let mut adjusted;
        let perf = if let Some(shape) = src.articulation.as_ref().and_then(|a| a.phrase.as_ref()) {
            adjusted = self.performance.clone();
            adjusted["_editor_lines"][&self.anchor] = json!(shape);
            &adjusted
        } else {
            &self.performance
        };
        let mut clock = structure::lead(&score, lead, perf)?;
        clock["selectors"] = self.selectors.clone();
        let lead_structure = structure::voice(&lead.clock, lead, perf)?;
        let lead_lines =
            expression::resolve(lead, perf, lead_structure["phrases"].as_array().unwrap())?;
        let time = Timeline::new(&clock, &lead_lines, perf)?;
        let mut structure = structure::voice(&lead.clock, part, perf)?;
        let phrases = structure["phrases"].as_array_mut().unwrap();
        let index = phrases
            .iter()
            .position(|p| p["start"] == self.anchor)
            .ok_or("missing production phrase")?;
        let mut lines = if part.name == lead.name {
            lead_lines
        } else {
            expression::resolve(part, perf, phrases)?
        };
        let settings = &lines[index].syllables;
        if settings.len() != req.syllable_count || settings.is_empty() {
            return Err("preview does not match the written syllables".into());
        }
        let active = src
            .articulation
            .as_ref()
            .map(|a| a.active(&lines[index]))
            .transpose()?;
        if let Some(editor) = &active {
            editor.overlay(&mut phrases[index], &lines[index])?;
            lines = expression::resolve(part, perf, phrases)?;
        }
        let line = &mut lines[index];
        let mut ruler = json!({});
        if let Some(edit) = &src.edit {
            if edit.syllables.len() != line.syllables.len() {
                return Err("wrong syllable count in edit".into());
            }
            let origin = line.syllables[0].quarter - src.start.1;
            for (s, item) in line.syllables.iter_mut().zip(&edit.syllables) {
                if (s.quarter - origin - item.beat).abs() > 1e-8 {
                    let offset = time.at(origin + item.beat, true) - time.at(s.quarter, true);
                    ruler[&s.anchor] = json!(offset);
                    s.late_seconds = Some(offset);
                }
                if let Some(level) = &item.level {
                    s.level = Some(expression::level(level).ok_or("invalid dynamic")?);
                }
            }
        }
        let anchors: Vec<_> = line.syllables.iter().map(|s| s.anchor.clone()).collect();
        let defaults;
        let choices = if req.guide.is_empty() {
            defaults = vec![Selection::default(); part.words()?.len()];
            &defaults
        } else {
            &req.guide
        };
        let lex = Lexicon::parse(&src.lexicon)?;
        let singer = Singer {
            part,
            accent: &src.accent,
            choices,
            shift: req.voice.transpose,
            offset: self.offset_ms / 1000.,
            variation: req.variation,
            editor: active.as_ref().map(|a| (index, a)),
        };
        let vocal = singer.plan(&time, &lex, &lines, phrases, &self.sections)?;
        let cues = if part.name == lead.name && self.cues.is_object() {
            clock["cues"] = self.cues.clone();
            time.report(part, &clock, &vocal.events)?["acoustic_cues"].take()
        } else {
            Value::Null
        };
        let suggestions = anchors
            .windows(2)
            .map(|pair: &[String]| {
                let word = |at: &str| {
                    vocal
                        .events
                        .iter()
                        .find(|e| e["line"] == index && e["anchor"] == at)
                        .and_then(|e| e["word"].as_str())
                };
                let words = [word(&pair[0])?, word(&pair[1])?];
                lex.contraction(words[0], words[1], &src.accent)
            })
            .collect();
        Ok(Planned {
            ruler,
            suggestions,
            cues,
            vocal,
            index,
            anchors,
            effective: phrases[index]["syllables"].take(),
        })
    }
}

impl Planned {
    pub(super) fn inspect(&self) -> Result<Vec<Value>, String> {
        let mut result = self
            .anchors
            .iter()
            .map(|anchor| self.assignment(anchor))
            .collect::<Result<Vec<_>, _>>()?;
        result[0]["suggestions"] = json!(self.suggestions);
        result[0]["positions"] = json!(self.anchors);
        result[0]["cues"] = self.cues.clone();
        Ok(result)
    }

    fn assignment(&self, anchor: &str) -> Result<Value, String> {
        let event = self
            .vocal
            .events
            .iter()
            .find(|e| e["anchor"] == anchor || e["joined"]["anchor"] == anchor)
            .ok_or("line outside selected vocal part")?;
        let matching = || {
            self.vocal
                .events
                .iter()
                .filter(|e| e["line"] == self.index && e["anchor"] == event["anchor"])
        };
        let units: Vec<_> = matching()
            .enumerate()
            .map(|(i, e)| {
                json!({
                    "id":[e["verse"],e["anchor"],i],
                    "begin":e["acoustic_start"],"finish":e["acoustic_end"],
                    "reading":e["sung_as"].as_str().or(e["text"].as_str()),
                    "notes":e["notes"],"phones":e["phones"],"stress":e["articulation"]["stress"]
                })
            })
            .collect();
        let vowels: Vec<u32> = matching()
            .flat_map(|e| e["segments"].as_array().unwrap())
            .filter(|g| g["role"] == "nuc")
            .map(|g| {
                ((g["t1"].as_f64().unwrap() - g["t0"].as_f64().unwrap()) * 1000.).round() as u32
            })
            .collect();
        let last = matching().next_back().unwrap();
        let written = last["notes"].as_array().unwrap().last().unwrap();
        let start = event["anchor"].as_str().unwrap();
        let phones = &event["phones"];
        let diphthong = phones["nucleus"]
            .as_str()
            .is_some_and(concert_voice::is_diphthong);
        let glide = phones["onset"]
            .as_array()
            .and_then(|on| on.last())
            .is_some_and(|v| v == "W" || v == "Y");
        Ok(json!({
            "begin":event["acoustic_start"], "finish":last["acoustic_end"],
            "written_start":event["notes"][0]["start"], "written_end":written["end"],
            "vowel_start":event["start"],
            "ruler_offset":self.ruler[start], "can_turn":diphthong, "can_glide":glide,
            "source":event["anchor"],"joined":event["joined"]["anchor"],"units":units,
            "articulation":event["articulation"], "notes":event["notes"].as_array().unwrap().len(),
            "sung_as":event["sung_as"], "delivery":self.effective[start],
            "vowels":vowels, "vowel_ms":vowels.iter().sum::<u32>()
        }))
    }
}
