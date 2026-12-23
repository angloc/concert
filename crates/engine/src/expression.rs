//! Resolve written and authored expression without changing either document.
//! Rule units and coefficients follow concert.performance.rules.
use crate::{
    interpretation::{Mode, mode},
    score::{Fraction, Part, Pitch, Position},
};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

pub(crate) fn level(name: &str) -> Option<f64> {
    Some(match name {
        "ppp" => 0.20,
        "pp" => 0.29,
        "p" => 0.41,
        "mp" => 0.48,
        "mf" => 0.56,
        "f" => 0.66,
        "ff" => 0.77,
        "fff" => 0.86,
        _ => return None,
    })
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Line {
    pub start: String,
    #[serde(skip)]
    pub(crate) persona: Value,
    pub mood: String,
    pub colour: [f64; 2],
    pub arc: [f64; 6],
    pub high_loud: f64,
    pub rest_stretch: f64,
    pub syllables: Vec<Setting>,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Setting {
    #[serde(skip)]
    pub(crate) slide: f64,
    pub anchor: String,
    pub quarter: f64,
    pub duration: f64,
    pub stretch: f64,
    pub late_seconds: Option<f64>,
    pub vibrato: Option<[f64; 2]>,
    pub charge: f64,
    pub level: Option<f64>,
}

struct Entry<'a> {
    pos: Position,
    at: Fraction,
    length: f64,
    pitch: i32,
    text: &'a str,
}

pub fn resolve(part: &Part, perf: &Value, phrases: &[Value]) -> Result<Vec<Line>, String> {
    let words = part.words()?;
    let mut roots = BTreeMap::new();
    for m in part
        .marks
        .iter()
        .map(|m| &m.value)
        .filter(|m| m.kind == "key")
    {
        let mut fields = m.value.split_whitespace();
        if let Some(fifths) = fields.next().and_then(|s| s.parse::<i32>().ok()) {
            let offset = if fields.next() == Some("minor") { 9 } else { 0 };
            roots.insert(part.clock.time(m.position)?, (fifths % 12) * 7 + offset);
        }
    }
    for c in part.chords.iter().map(|c| &c.value) {
        roots.insert(part.clock.time(c.position)?, i32::from(c.root));
    }
    let mut entries = Vec::new();
    for syl in words.iter().flat_map(|w| &w.syllables) {
        let first = &part.notes[syl.notes[0]].value;
        let Pitch::Pitched { midi, .. } = first.pitch else {
            continue;
        };
        let at = part.clock.time(first.position)?;
        let mut end = at;
        for &i in &syl.notes {
            let n = &part.notes[i].value;
            end = end.max(part.clock.time(n.position)?.add_checked(n.duration)?);
        }
        entries.push(Entry {
            pos: first.position,
            at,
            length: end.sub_checked(at)?.as_f64(),
            pitch: midi.as_f64() as i32
                - roots.range(..=at).next_back().map_or(0, |(_, root)| *root),
            text: &syl.text,
        });
    }
    entries.sort_by_key(|s| s.at);
    entries.dedup_by_key(|s| s.at);
    let mut bounds = Vec::new();
    for p in phrases {
        let pos = part
            .clock
            .position(p["start"].as_str().ok_or("missing phrase start")?)?;
        let at = part.clock.time(pos)?;
        let i = entries
            .binary_search_by_key(&at, |s| s.at)
            .map_err(|_| "phrase start has no assigned syllable")?;
        if bounds.last().is_some_and(|b| *b >= i) {
            return Err("unordered phrase starts".into());
        }
        bounds.push(i);
    }
    bounds.push(entries.len());
    phrases
        .iter()
        .zip(bounds.windows(2))
        .map(|(p, b)| {
            let mut result = line(part, perf, p, &entries[b[0]..b[1]])?;
            if let Some(value) = perf["_editor_lines"].get(&result.start) {
                serde_json::from_value::<crate::articulation::Phrasing>(value.clone())
                    .map_err(|e| e.to_string())?
                    .apply(&mut result)?;
            }
            Ok(result)
        })
        .collect()
}

fn envelope(base: f64, arch: f64, wedge: f64) -> [f64; 6] {
    [
        base,
        base + arch * (0.13 + 0.03 * wedge),
        base + arch * (0.045 * wedge - 0.035),
        0.39 + 0.05 * wedge,
        0.7,
        0.45,
    ]
}

pub(crate) fn preview_arc() -> [f64; 4] {
    let [start, peak, end, at, ..] = envelope(0.45, 1., 0.);
    [start, peak, end, at]
}

fn line(part: &Part, perf: &Value, p: &Value, entries: &[Entry]) -> Result<Line, String> {
    let mood = p["mood"].as_str().unwrap_or("plain");
    let preset = &perf["mood_presets"][p["preset"].as_str().unwrap_or(mood)];
    let automatic = mode(perf) == Mode::Automatic;
    let weight = |key: &str, default: f64| {
        preset["weights"][key]
            .as_f64()
            .or_else(|| perf["rules"]["weights"][key].as_f64())
            .unwrap_or(if automatic { default } else { 0. })
    };
    let palette = &perf["colour"];
    let name = p["colour"].as_str().or_else(|| preset["colour"].as_str());
    let colours = match name {
        Some(key) => palette
            .get(key)
            .ok_or_else(|| format!("unknown voice colour {key}"))?,
        None => &palette[mood],
    };
    let colour = [
        colours[0].as_f64().unwrap_or(0.5),
        colours[1].as_f64().unwrap_or(0.5),
    ];
    let start = entries[0].at.as_f64();
    let last = entries.last().unwrap();
    let end = last.at.as_f64() + last.length;
    let mut base = 0.45;
    let mut wedge = 0.;
    let mut marks = Vec::new();
    for mark in part.marks.iter().map(|m| &m.value) {
        let at = part.clock.time(mark.position)?.as_f64();
        if mark.kind == "dynamic"
            && let Some(d) = level(&mark.value)
        {
            if at <= start {
                base = d
            } else if at < end {
                marks.push((at, d))
            }
        }
        if matches!(mark.kind.as_str(), "crescendo" | "diminuendo")
            && at < end
            && let Some(to) = mark.end
            && part.clock.time(to)?.as_f64() > start
        {
            wedge = if mark.kind == "crescendo" { 1. } else { -1. };
        }
    }
    let arch = weight("phrase_arch", 1.);
    let mut arc = envelope(base, arch, wedge);
    for (i, key) in ["start", "peak", "end", "peak_at", "scoop", "fall"]
        .iter()
        .enumerate()
    {
        if let Some(v) = p["arc"].get(*key).or_else(|| p["arc"].get(i)) {
            arc[i] = v.as_f64().ok_or("invalid phrase arc")?;
        }
    }
    if !(0. < arc[3] && arc[3] < 1.) {
        return Err("peak_at must lie inside the phrase".into());
    }
    let mut lengths: Vec<_> = entries.iter().map(|s| s.length).collect();
    lengths.sort_by(f64::total_cmp);
    let typical = (lengths[lengths.len() / 2] + lengths[(lengths.len() - 1) / 2]) / 2.;
    let tempo = &p["tempo"];
    let pickup = quarters(&tempo["pickup_quarters"])?.unwrap_or(0.);
    let mut syllables = vec![];
    for (i, s) in entries.iter().enumerate() {
        let anchor = part.clock.anchor(s.pos)?;
        let local = &p["syllables"][&anchor];
        let quarter = s.at.as_f64();
        let (key, default) = if quarter - start < pickup {
            ("pickup_stretch", 1.)
        } else if i + 1 == entries.len() {
            (
                "final_stretch",
                1. + weight("final_ritard", 0.055) * s.length.min(1.),
            )
        } else {
            ("body_stretch", 1.)
        };
        let mut punctuation: f64 = if s.text.ends_with(['!', '?', '.']) {
            1.
        } else if s.text.ends_with([',', ';', ':']) {
            0.5
        } else {
            0.
        };
        for m in part
            .marks
            .iter()
            .map(|m| &m.value)
            .filter(|m| m.position == s.pos)
        {
            punctuation = punctuation.max(match m.kind.as_str() {
                "breath" | "breath-mark" => 1.,
                "fermata" | "caesura" => 2.,
                _ => 0.,
            });
        }
        let contrast = (s.length / typical).log2().clamp(-1., 1.);
        let stretch = tempo[key].as_f64().unwrap_or(
            default
                + weight("punctuation", 0.012) * punctuation
                + weight("duration_contrast", 0.008) * contrast,
        );
        if !stretch.is_finite() || stretch <= 0. {
            return Err(format!("invalid stretch at {anchor}"));
        }
        let vib = local.get("vibrato").or_else(|| p.get("quiet_vibrato"));
        let vibrato = if let Some(v) = vib {
            Some([
                v["extent_semitones"]
                    .as_f64()
                    .ok_or("invalid vibrato extent")?,
                v["onset_seconds"].as_f64().ok_or("invalid vibrato onset")?,
            ])
        } else {
            None
        };
        let fifths = (s.pitch * 7).rem_euclid(12);
        let charge = weight("melodic_charge", 0.12) * f64::from(fifths.min(12 - fifths))
            + local["gain_db"].as_f64().unwrap_or_default();
        let level = marks
            .iter()
            .rev()
            .find(|(at, _)| *at <= quarter)
            .map(|(_, d)| *d);
        syllables.push(Setting {
            slide: local["pitch_slide_semitones"].as_f64().unwrap_or_default(),
            anchor,
            quarter,
            duration: s.length,
            stretch,
            late_seconds: local["late_seconds"].as_f64(),
            vibrato,
            charge,
            level,
        });
    }
    let start = part.clock.anchor(entries[0].pos)?;
    Ok(Line {
        persona: perf["personas"][&start].clone(),
        start,
        mood: mood.into(),
        colour,
        arc,
        high_loud: weight("high_loud", 0.18),
        rest_stretch: tempo["rest_stretch"].as_f64().unwrap_or(1.),
        syllables,
    })
}

pub(crate) fn quarters(v: &Value) -> Result<Option<f64>, String> {
    match v.as_str() {
        Some(s) => Ok(Some(s.parse::<Fraction>()?.as_f64())),
        None => Ok(v.as_f64()),
    }
}

/// Piecewise linear time, in quarter notes on input and seconds on output.
#[derive(Default, PartialEq, Clone)]
pub(crate) struct Map(Vec<(f64, f64, f64)>);
impl Map {
    pub fn new(
        quarter: f64,
        lines: &[Line],
        sections: &Value,
        performance: &Value,
    ) -> Result<Self, String> {
        let mut spans = vec![];
        for l in lines {
            for (i, s) in l.syllables.iter().enumerate() {
                let end = s.quarter + s.duration;
                if s.stretch != 1. {
                    spans.push((s.quarter, end, s.stretch));
                }
                if let Some(next) = l.syllables.get(i + 1)
                    && next.quarter > end
                    && l.rest_stretch != 1.
                {
                    spans.push((end, next.quarter, l.rest_stretch));
                }
            }
        }
        for section in performance["instrumental_sections"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let name = section["name"].as_str().ok_or("missing section name")?;
            let start = quarters(&sections[name])?.ok_or("unknown section")?;
            let length =
                quarters(&section["duration_quarters"])?.ok_or("missing section length")?;
            let performed = quarters(&section["performed_quarters"])?.unwrap_or(length);
            if let Some(cadence) = section["cadence_stretch"].as_f64() {
                if length <= 0.5 {
                    return Err("section too short for cadence".into());
                }
                spans.push((start, start + 0.5, cadence));
                spans.push((
                    start + 0.5,
                    start + length,
                    (performed - 0.5 * cadence) / (length - 0.5),
                ));
            } else if performed != length {
                spans.push((start, start + length, performed / length));
            }
        }
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut map = Self(vec![(0., 0., quarter)]);
        for (from, to, stretch) in spans {
            if !stretch.is_finite() || stretch <= 0. || from + 1e-9 < map.0.last().unwrap().0 {
                return Err("invalid or overlapping tempo spans".into());
            }
            let at = from.max(map.0.last().unwrap().0);
            let seconds = map.at(at);
            map.0.push((at, seconds, quarter * stretch));
            map.0
                .push((to, seconds + (to - at) * quarter * stretch, quarter));
        }
        Ok(map)
    }
    /// Integrate changes of written tempo even inside a stretched syllable.
    pub(crate) fn score(clock: &Value, lines: &[Line], perf: &Value) -> Result<Self, String> {
        let tempo = clock["tempo"].as_array().ok_or("missing tempo")?;
        let rate = |m: &Value| m["bpm"].as_f64().map(|b| 60. / b).ok_or("missing bpm");
        let initial = rate(tempo.first().ok_or("empty tempo")?)?;
        if tempo.len() == 1 {
            return Self::new(initial, lines, &clock["sections"], perf);
        }
        let stretches = Self::new(1., lines, &clock["sections"], perf)?;
        let mut changes = vec![];
        for m in tempo {
            changes.push((
                quarters(&m["quarter"])?.ok_or("missing tempo position")?,
                rate(m)?,
            ));
        }
        let mut points: Vec<_> = changes
            .iter()
            .map(|m| m.0)
            .chain(stretches.0.iter().map(|m| m.0))
            .collect();
        points.sort_by(f64::total_cmp);
        points.dedup();
        let mut map = Self::default();
        for at in points {
            let bpm_rate = changes[changes.partition_point(|m| m.0 <= at).saturating_sub(1)].1;
            let factor = stretches.0[stretches.0.partition_point(|m| m.0 <= at) - 1].2;
            let seconds = if map.0.is_empty() { 0. } else { map.at(at) };
            map.0.push((at, seconds, bpm_rate * factor));
        }
        Ok(map)
    }
    pub fn at(&self, beat: f64) -> f64 {
        let i = self.0.partition_point(|p| p.0 <= beat);
        let (start, seconds, rate) = self.0[i.saturating_sub(1)];
        seconds + (beat - start) * rate
    }
}
