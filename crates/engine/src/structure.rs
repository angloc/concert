//! Written time precedes rubato. Only the lead supplies the tempo and extent.
use crate::{
    interpretation::complete_phrases,
    score::{Clock, Fraction, Part, Score},
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub fn tempo(value: &str) -> Result<f64, String> {
    value
        .parse::<f64>()
        .or_else(|_| value.parse::<Fraction>().map(Fraction::as_f64))
        .ok()
        .filter(|b| b.is_finite() && *b > 0.)
        .ok_or_else(|| "Expected a positive written tempo".into())
}

pub fn lead(score: &Score, part: &Part, performance: &Value) -> Result<Value, String> {
    let clock = &part.clock;
    let end = clock.duration();
    let mut changes = BTreeMap::new();
    for mark in score.parts[0]
        .marks
        .iter()
        .chain(&part.marks)
        .map(|m| &m.value)
        .filter(|m| m.kind == "tempo")
    {
        changes.insert(clock.time(mark.position)?, tempo(&mark.value)?);
    }
    let mut bpm = *changes.values().next().ok_or("missing written tempo")?;
    let mut last = Fraction::default();
    let mut seconds = 0.;
    let mut map = vec![];
    for (at, next) in changes {
        seconds += at.sub_checked(last)?.as_f64() * 60. / bpm;
        map.push(json!({"quarter":at.to_string(),"seconds":seconds,"bpm":next}));
        last = at;
        bpm = next;
    }
    seconds += end.sub_checked(last)?.as_f64() * 60. / bpm;
    let mut sections = json!({});
    for item in performance["instrumental_sections"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let until = match item["before"].as_str() {
            Some(anchor) => clock.time(clock.position(anchor)?)?,
            None => end,
        };
        let duration = &item["duration_quarters"];
        let length = if let Some(s) = duration.as_str() {
            s.parse()?
        } else {
            let raw = duration.to_string();
            let (whole, decimal) = raw.split_once('.').unwrap_or((&raw, ""));
            Fraction::new(
                format!("{whole}{decimal}")
                    .parse()
                    .map_err(|_| "invalid section length")?,
                10i64
                    .checked_pow(decimal.len() as u32)
                    .ok_or("invalid section precision")?,
            )?
        };
        let start = until.sub_checked(length)?;
        if start < Fraction::default() || length <= Fraction::default() {
            return Err("section outside written clock".into());
        }
        sections[item["name"].as_str().ok_or("missing section name")?] = json!(start.to_string());
    }
    Ok(
        json!({"quarters":end.to_string(),"seconds":seconds,"tempo":map,"sections":sections,"voices":{}}),
    )
}

pub fn voice(clock: &Clock, part: &Part, performance: &Value) -> Result<Value, String> {
    let mut starts = BTreeMap::new();
    for phrase in performance["phrases"].as_array().into_iter().flatten() {
        let at = part
            .clock
            .position(phrase["start"].as_str().ok_or("missing start")?)?;
        starts.insert(clock.time(at)?, phrase.clone());
    }
    let breaks = part
        .marks
        .iter()
        .map(|m| &m.value)
        .filter(|m| {
            matches!(
                m.kind.as_str(),
                "breath" | "breath-mark" | "fermata" | "caesura"
            )
        })
        .map(|m| clock.time(m.position))
        .collect::<Result<BTreeSet<_>, _>>()?;
    let mut spans = BTreeMap::new();
    for word in part.words()? {
        let pos = part.notes[word.syllables[0].notes[0]].value.position;
        let start = clock.time(pos)?;
        let mut end = start;
        for &i in word.syllables.iter().flat_map(|s| &s.notes) {
            let n = &part.notes[i].value;
            end = end.max(clock.time(n.position)?.add_checked(n.duration)?);
        }
        let stop = word.text.ends_with(['.', '?', '!', ';', ':'])
            || breaks.range(start..end).next().is_some();
        let span = spans.entry(start).or_insert((pos, end, stop));
        span.1 = span.1.max(end);
        span.2 |= stop;
    }
    let mut gaps = vec![];
    let mut cursor = Fraction::default();
    let mut split = true;
    let automatic = !complete_phrases(performance);
    for (at, (pos, end, stop)) in spans {
        if at > cursor {
            gaps.push([cursor.to_string(), at.to_string()]);
        }
        if automatic && (split || at > cursor) && !starts.contains_key(&at) {
            starts.insert(at, json!({"start":part.clock.anchor(pos)?}));
        }
        split = stop;
        cursor = cursor.max(end);
    }
    if cursor < clock.duration() {
        gaps.push([cursor.to_string(), clock.duration().to_string()]);
    }
    let phrases = starts
        .into_iter()
        .map(|(at, mut p)| {
            p["quarter"] = json!(at.to_string());
            p
        })
        .collect::<Vec<_>>();
    Ok(json!({"phrases":phrases,"gaps":gaps}))
}
