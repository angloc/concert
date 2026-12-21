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
}

pub(crate) fn mix_phrase(
    req: &Preview,
    performance: &Value,
    line: &expression::Line,
) -> Result<crate::audition::Phrase, String> {
    let context = Context {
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
        let perf = &self.performance;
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
        if let Some(editor) = &src.articulation {
            editor.overlay(&mut phrases[index], &lines[index])?;
            lines = expression::resolve(part, perf, phrases)?;
        }
        let line = &mut lines[index];
        if let Some(edit) = &src.edit {
            if edit.syllables.len() != line.syllables.len() {
                return Err("wrong syllable count in edit".into());
            }
            let origin = line.syllables[0].quarter - src.start.1;
            for (s, item) in line.syllables.iter_mut().zip(&edit.syllables) {
                if (s.quarter - origin - item.beat).abs() > 1e-8 {
                    s.late_seconds =
                        Some(time.at(origin + item.beat, true) - time.at(s.quarter, true));
                }
                if let Some(level) = &item.level {
                    s.level = Some(expression::level(level).ok_or("invalid dynamic")?);
                }
            }
        }
        let anchors = line.syllables.iter().map(|s| s.anchor.clone()).collect();
        let defaults;
        let choices = if req.guide.is_empty() {
            defaults = vec![Selection::default(); part.words()?.len()];
            &defaults
        } else {
            &req.guide
        };
        let singer = Singer {
            part,
            accent: &src.accent,
            choices,
            shift: req.voice.transpose,
            offset: self.offset_ms / 1000.,
            editor: src.articulation.as_ref().map(|a| (index, a)),
        };
        let vocal = singer.plan(
            &time,
            &Lexicon::parse(&src.lexicon)?,
            &lines,
            phrases,
            &self.sections,
        )?;
        Ok(Planned {
            vocal,
            index,
            anchors,
            effective: phrases[index]["syllables"].take(),
        })
    }
}

impl Planned {
    pub(super) fn inspect(&self) -> Result<Vec<Value>, String> {
        self.anchors
            .iter()
            .map(|anchor| self.assignment(anchor))
            .collect()
    }

    fn assignment(&self, anchor: &str) -> Result<Value, String> {
        let event = self
            .vocal
            .events
            .iter()
            .find(|e| e["anchor"] == anchor || e["joined"]["anchor"] == anchor)
            .ok_or("line outside selected vocal part")?;
        let vowels: Vec<u32> = event["segments"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|g| g["role"] == "nuc")
            .map(|g| {
                ((g["t1"].as_f64().unwrap() - g["t0"].as_f64().unwrap()) * 1000.).round() as u32
            })
            .collect();
        let start = event["anchor"].as_str().unwrap();
        Ok(json!({
            "articulation":event["articulation"], "notes":event["notes"].as_array().unwrap().len(),
            "sung_as":event["sung_as"], "delivery":self.effective[start],
            "vowels":vowels, "vowel_ms":vowels.iter().sum::<u32>()
        }))
    }
}
