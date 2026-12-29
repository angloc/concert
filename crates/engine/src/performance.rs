//! Plan the vocal cast on the lead's performed clock before synthesis.
use crate::{SungNote, SungSyllable, audition::VocalPlan};
use crate::{
    articulation::Settings,
    diction::{Accent, Lexicon},
    expression::{Line, Map, quarters},
    score::{Part, Pitch, Reading, Stress},
};
use serde_json::{Value, json};

#[derive(Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Selection {
    pub key: Option<String>,
    marks: Vec<Reading>,
}
impl Selection {
    pub fn overlay(&mut self, key: Option<&str>, marks: Vec<Reading>) {
        if let Some(key) = key {
            self.key = Some(key.to_owned())
        }
        if marks.iter().any(|m| m.stress == Some(Stress::Primary)) {
            for m in &mut self.marks {
                if m.stress == Some(Stress::Primary) {
                    m.stress = Some(Stress::Unstressed)
                }
            }
        }
        self.marks.resize(marks.len(), Reading::default());
        for (base, local) in self.marks.iter_mut().zip(marks) {
            base.stress = local.stress.or(base.stress);
            base.connection = local.connection.or(base.connection);
        }
    }
}

pub fn normal(text: &str) -> String {
    text.trim_matches(|c: char| " ,.;:!?\"“”".contains(c))
        .to_lowercase()
        .replace('’', "'")
}

pub fn section(phrases: &[Value], selectors: &Value) -> Result<Vec<usize>, String> {
    let mut selected = vec![false; phrases.len()];
    for [start, end] in ranges(phrases, selectors)? {
        selected[start.index()..end.index()].fill(true);
    }
    Ok(selected
        .iter()
        .enumerate()
        .filter_map(|(i, &yes)| yes.then_some(i))
        .collect())
}

// A phrase release and the next onset select the same vocal lines but
// differ for players attacking during the intervening rest.
#[derive(Clone, Copy)]
struct Edge {
    line: usize,
    end: bool,
}
impl Edge {
    fn index(self) -> usize {
        self.line + usize::from(self.end)
    }
    fn seconds(self, lines: &[Line], time: &Timeline) -> Result<f64, String> {
        let syllables = &lines[self.line].syllables;
        let s = if self.end {
            syllables.last()
        } else {
            syllables.first()
        }
        .ok_or("empty phrase")?;
        Ok(time.at(
            if self.end {
                s.quarter + s.duration
            } else {
                s.quarter
            },
            !self.end,
        ))
    }
}
fn ranges(phrases: &[Value], selectors: &Value) -> Result<Vec<[Edge; 2]>, String> {
    let mut spans = Vec::new();
    for sel in selectors.as_array().into_iter().flatten() {
        if sel.is_array() {
            let index = |v: &Value| {
                let anchor = v.as_str().ok_or("missing section anchor")?;
                let start = anchor.strip_suffix("@end").unwrap_or(anchor);
                phrases
                    .iter()
                    .position(|p| p["start"] == start)
                    .map(|line| Edge {
                        line,
                        end: start != anchor,
                    })
                    .ok_or_else(|| format!("Unknown section or phrase anchor '{anchor}'"))
            };
            let a = index(&sel[0])?;
            let b = index(&sel[1])?;
            if a.index() >= b.index() {
                return Err("Section ends before it starts".into());
            }
            spans.push([a, b]);
        } else if let Some(fields) = sel.as_object() {
            let matches = |p: &Value| fields.iter().all(|(k, v)| p[k] == *v);
            let mut first = 0;
            for group in phrases.chunk_by(|a, b| matches(a) == matches(b)) {
                let next = first + group.len();
                if matches(&group[0]) {
                    spans.push([
                        Edge {
                            line: first,
                            end: false,
                        },
                        Edge {
                            line: next - 1,
                            end: true,
                        },
                    ]);
                }
                first = next;
            }
        }
    }
    Ok(spans)
}

// Each insertion extends a short vocal rest up to the declared instrumental
// length. The preceding release stays on the near side of the insertion.
#[derive(Default, PartialEq)]
struct Insertions(Vec<(f64, f64)>);
impl Insertions {
    fn position(&self, q: f64, onset: bool) -> f64 {
        q + self
            .0
            .iter()
            .filter(|(at, _)| *at < q || (onset && *at == q))
            .map(|(_, extra)| extra)
            .sum::<f64>()
    }
}
#[derive(Default, PartialEq)]
pub struct Timeline {
    pub(crate) map: Map,
    insertions: Insertions,
    sections: Value,
    selectors: Value,
}
impl Timeline {
    pub fn new(clock: &Value, lines: &[Line], performance: &Value) -> Result<Self, String> {
        let mut expanded = clock.clone();
        let mut insertions = Insertions::default();
        let mut spans = vec![];
        for section in performance["instrumental_sections"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let name = section["name"].as_str().ok_or("missing section name")?;
            let start = quarters(&clock["sections"][name])?.ok_or("missing section")?;
            let length = quarters(&section["duration_quarters"])?.ok_or("missing duration")?;
            let until = start + length;
            let release = lines
                .iter()
                .flat_map(|l| &l.syllables)
                .filter(|s| s.quarter < until - 1e-9)
                .map(|s| s.quarter + s.duration)
                .fold(0., f64::max);
            if release > until + 1e-9 {
                return Err(format!("section {name} splits a syllable"));
            }
            if release > start + 1e-9 {
                insertions.0.push((until, release - start));
            }
            spans.push((name, until, length));
        }
        for (name, until, length) in spans {
            expanded["sections"][name] = json!(insertions.position(until, true) - length);
        }
        for mark in expanded["tempo"].as_array_mut().ok_or("missing tempo")? {
            let q = quarters(&mark["quarter"])?.ok_or("missing tempo position")?;
            mark["quarter"] = json!(insertions.position(q, true));
        }
        let mut shifted = lines.to_vec();
        for s in shifted.iter_mut().flat_map(|l| &mut l.syllables) {
            s.quarter = insertions.position(s.quarter, true);
        }
        let map = Map::score(&expanded, &shifted, performance)?;
        Ok(Self {
            map,
            insertions,
            selectors: expanded["selectors"].take(),
            sections: expanded["sections"].take(),
        })
    }
    pub(crate) fn at(&self, q: f64, onset: bool) -> f64 {
        self.map.at(self.insertions.position(q, onset))
    }
    pub fn windows(
        &self,
        phrases: &[Value],
        lines: &[Line],
        names: &Value,
    ) -> Result<Vec<[f64; 2]>, String> {
        if phrases.len() != lines.len() {
            return Err("missing phrase settings".into());
        }
        let mut spans = Vec::new();
        for name in names.as_array().ok_or("sections must be an array")? {
            let key = name.as_str().ok_or("missing section name")?;
            let selected = ranges(phrases, &self.selectors[key])?;
            if selected.is_empty() {
                return Err(format!("no vocal phrases in section {key}"));
            }
            for [start, end] in selected {
                spans.push([start.seconds(lines, self)?, end.seconds(lines, self)?]);
            }
        }
        spans.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut merged: Vec<[f64; 2]> = Vec::new();
        for [start, end] in spans {
            if let Some(last) = merged.last_mut()
                && start <= last[1]
            {
                last[1] = last[1].max(end);
            } else {
                merged.push([start, end]);
            }
        }
        Ok(merged)
    }
    pub fn report(&self, part: &Part, clock: &Value, events: &[Value]) -> Result<Value, String> {
        let mut cues = json!({});
        let mut acoustic = json!({});
        for (name, cue) in clock["cues"].as_object().into_iter().flatten() {
            let seconds = if let Some(at) = cue["at"].as_str() {
                self.at(part.clock.time(part.clock.position(at)?)?.as_f64(), true)
            } else if let Some(key) = cue["section"].as_str() {
                let start = quarters(&self.sections[key])?.ok_or("unknown section")?;
                self.map
                    .at(start + quarters(&cue["offset_quarters"])?.unwrap_or_default())
            } else if let Some(word) = cue["word"].as_str() {
                let n = cue["occurrence"].as_u64().unwrap_or(1);
                let edge = if cue["edge"] == "end" { "end" } else { "start" };
                let word = normal(word);
                let mut event = events.iter().filter(|e| {
                    [*e, &e["joined"]]
                        .iter()
                        .any(|source| source["word"] == word && source["occurrence"] == n)
                });
                let e = if edge == "end" {
                    event.next_back()
                } else {
                    event.next()
                };
                let event = e.ok_or_else(|| format!("cue '{name}' has no sung word"))?;
                acoustic[name] = event[format!("acoustic_{edge}")].clone();
                event[edge]
                    .as_f64()
                    .ok_or_else(|| format!("missing {edge} for cue '{name}'"))?
            } else {
                cue["elapsed_seconds"]
                    .as_f64()
                    .or_else(|| cue["elapsed"].as_f64())
                    .ok_or_else(|| format!("unsupported cue '{name}'"))?
            };
            cues[name] = json!(seconds);
            if acoustic[name].is_null() {
                acoustic[name] = json!(seconds);
            }
        }
        Ok(
            json!({"seconds":self.at(part.clock.duration().as_f64(),true),"cues":cues,"acoustic_cues":acoustic}),
        )
    }
}

pub struct Singer<'a> {
    pub part: &'a Part,
    pub accent: &'a Accent,
    pub choices: &'a [Selection],
    pub shift: f64,
    pub offset: f64,
    pub variation: Option<crate::variation::Variation>,
    pub editor: Option<(usize, &'a Settings)>,
}
impl Singer<'_> {
    pub fn plan(
        &self,
        timeline: &Timeline,
        lex: &Lexicon,
        lines: &[Line],
        phrases: &[Value],
        sections: &Value,
    ) -> Result<VocalPlan, String> {
        let mut sung = std::collections::BTreeMap::<usize, Vec<SungSyllable>>::new();
        let mut events = vec![];
        let mut counts = std::collections::BTreeMap::new();
        let mut link = None;
        let part = self.part;
        let words = part.words()?;
        if words.len() != self.choices.len() {
            return Err("missing word readings".into());
        }
        let mut settings = std::collections::BTreeMap::new();
        if phrases.len() != lines.len() {
            return Err("missing phrase settings".into());
        }
        let windows = if sections.is_null() {
            None
        } else {
            Some(timeline.windows(phrases, lines, sections)?)
        };
        for line in 0..lines.len() {
            if let Some(spans) = &windows {
                let start = Edge { line, end: false }.seconds(lines, timeline)?;
                if !spans.iter().any(|&[a, b]| a <= start && start < b) {
                    continue;
                }
            }
            for (i, s) in lines[line].syllables.iter().enumerate() {
                settings.insert(&s.anchor, (line, s, i));
            }
        }
        for (w, choice) in words.iter().zip(self.choices) {
            let first = &part.notes[w.syllables[0].notes[0]].value;
            let anchor = part.clock.anchor(first.position)?;
            let Some(&(line, _, first_index)) = settings.get(&anchor) else {
                if !sections.is_array() {
                    return Err(format!("no phrase covers {anchor}"));
                }
                continue;
            };
            let word = normal(&w.text);
            let occurrence = counts.entry(word.clone()).or_insert(0usize);
            *occurrence += 1;
            let key = choice.key.as_deref().unwrap_or(&word);
            let mut pronunciation = lex
                .resolve_word(key, self.accent)
                .or_else(|_| lex.resolve_word(key.trim_matches('\''), self.accent))?;
            let sounds = &mut pronunciation.syllables;
            if sounds.len() != w.syllables.len() {
                return Err(format!("syllable count differs for {word}"));
            }
            if link == Some((line, part.clock.time(first.position)?)) && sounds[0].onset.is_empty()
            {
                sounds[0].onset.push(self.accent.r_phone().into());
            }
            let defaults = Settings::default();
            let (controls, start) =
                if let Some((_, editor)) = self.editor.filter(|(selected, _)| *selected == line) {
                    editor.check_count(lines[line].syllables.len())?;
                    (editor, first_index)
                } else {
                    (&defaults, 0)
                };
            let resolved = controls.guided_word(&word, start, sounds, &choice.marks)?;
            let permissions = &phrases[line]["words"][&anchor]["permissions"];
            for (index_in_word, ((s, phones), art)) in
                w.syllables.iter().zip(sounds).zip(resolved).enumerate()
            {
                let pos = part.notes[s.notes[0]].value.position;
                let at = part.clock.anchor(pos)?;
                let &(index, setting, _) =
                    settings.get(&at).ok_or("word crosses cast selection")?;
                if index != line {
                    return Err(format!("phrase splits {word}"));
                }
                let mut notes = vec![];
                let mut pitches = vec![];
                let mut end = part.clock.time(pos)?;
                for &i in &s.notes {
                    let note = &part.notes[i].value;
                    let Pitch::Pitched { midi, .. } = note.pitch else {
                        return Err("expected sung pitch".into());
                    };
                    let q = part.clock.time(note.position)?;
                    let to = q.add_checked(note.duration)?;
                    end = end.max(to);
                    let midi = midi.as_f64() + self.shift;
                    let start = timeline.at(q.as_f64(), true) + self.offset;
                    let stop = timeline.at(to.as_f64(), false) + self.offset;
                    pitches.push(SungNote {
                        midi,
                        start,
                        duration: stop - start,
                    });
                    notes.push(json!({
                        "midi":midi,"start":start,"end":stop,
                        "tie":note.tie.is_some()
                    }));
                }
                link = (pronunciation.links_next
                    && !w.text.ends_with([',', '.', ';', ':', '!', '?']))
                .then_some((line, end));
                let start = timeline.at(setting.quarter, true)
                    + setting.late_seconds.unwrap_or_default()
                    + self.offset;
                let stop = timeline.at(end.as_f64(), false) + self.offset;
                if start >= stop {
                    return Err(format!("delay consumes syllable at {at}"));
                }
                let weak = pronunciation.weak
                    && art.weight() == 0.
                    && permissions["weak-forms"] != "forbidden";
                let first = &mut pitches[0];
                first.duration += first.start - start;
                first.start = start;
                sung.entry(line).or_default().push(SungSyllable {
                    text: &s.text,
                    word: word.clone(),
                    weak,
                    word_start: index_in_word == 0,
                    articulation: Some(art),
                    phones: phones.clone(),
                    notes: pitches,
                });
                events.push(json!({
                    "line":line,"anchor":at,"verse":w.verse,
                    "word":word,"occurrence":*occurrence,"text":s.text,
                    "start":start,"end":stop,"phones":phones,"articulation":art,
                    "weak":weak,"permissions":permissions,"notes":notes
                }));
            }
        }
        if let Some(variation) = self.variation {
            let mut rest = events.as_mut_slice();
            for (&line, syllables) in &mut sung {
                let (current, next) = rest.split_at_mut(syllables.len());
                variation.sing(line, syllables, Some(current));
                rest = next;
            }
        }
        let mut plan = VocalPlan::new(
            events,
            sung,
            lines,
            phrases,
            lex,
            self.accent,
            self.editor.map(|(i, s)| (i, &s.mappings[..], timeline)),
        )?;
        plan.windows = windows;
        Ok(plan)
    }
}
