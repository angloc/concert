//! Partition a written span without changing score positions or cue identities.
use crate::{
    SungSyllable, articulation::Settings, diction::Accent, expression::Line, performance::Timeline,
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Mapping {
    pub source: Vec<String>,
    pub reading: Option<String>,
    pub division: Option<[u32; 2]>,
    pub targets: Option<[String; 2]>,
    #[serde(default)]
    pub set_aside: bool,
}

impl Mapping {
    pub fn range(&self, line: &Line) -> Result<std::ops::Range<usize>, String> {
        let first = line
            .syllables
            .iter()
            .position(|s| Some(&s.anchor) == self.source.first())
            .ok_or("Stale written position")?;
        let end = first + self.source.len();
        let error = || {
            format!(
                "{}: choose adjacent syllables in this phrase",
                self.source[0]
            )
        };
        let span = line.syllables.get(first..end).ok_or_else(error)?;
        if !matches!(span.len(), 1 | 2)
            || span.iter().map(|s| &s.anchor).ne(&self.source)
            || span
                .windows(2)
                .any(|p| (p[0].quarter + p[0].duration - p[1].quarter).abs() > 1e-9)
        {
            return Err(error());
        }
        match (
            span.len(),
            self.reading.as_deref(),
            self.division,
            self.targets.is_some(),
        ) {
            (2, Some(key), None, false) if !key.trim().is_empty() => {}
            (1, Some(_), Some([a, b]), _) | (2, None, Some([a, b]), false) if a > 0 && a < b => {}
            _ => {
                return Err(format!(
                    "{}: check the reading and division",
                    self.source[0]
                ));
            }
        }
        Ok(first..end)
    }

    // Work on the written clock. A note crossing the division contributes a
    // pitch to both units, and every other note stays on just one side.
    pub fn apply(
        &self,
        syllables: &mut Vec<SungSyllable>,
        line: &mut Line,
        events: &mut Vec<Value>,
        accent: &Accent,
        time: &Timeline,
    ) -> Result<(), String> {
        let span = self.range(line)?;
        let i = span.start;
        let at = &self.source[0];
        for e in &events[span.clone()] {
            if e["verse"] != events[i]["verse"] {
                return Err(format!("{at}: the assignment crosses a verse"));
            }
        }
        if self.division.is_none() {
            events[i]["unit"] = json!([at, 0]);
        }
        let Some([a, b]) = self.division else {
            return Ok(());
        };
        let left = &line.syllables[i];
        let right = &line.syllables[span.end - 1];
        let end = right.quarter + right.duration;
        let q = left.quarter + (end - left.quarter) * f64::from(a) / f64::from(b);
        let boundary = time.at(q, true) + events[i]["notes"][0]["start"].as_f64().unwrap()
            - time.at(left.quarter, true);
        let mut notes = vec![];
        let mut report = vec![];
        for j in span.clone() {
            notes.append(&mut syllables[j].notes);
            report.append(events[j]["notes"].as_array_mut().unwrap());
        }
        if report
            .windows(2)
            .any(|p| (p[0]["end"].as_f64().unwrap() - p[1]["start"].as_f64().unwrap()).abs() > 1e-8)
        {
            return Err(format!("{at}: a division cannot cross a rest"));
        }
        let cut = notes.partition_point(|n| n.start + n.duration <= boundary + 1e-9);
        let mut tail = notes.split_off(cut);
        let mut after = report.split_off(cut);
        let short = || format!("{at}: move the division inside the sung notes");
        let next = tail.first_mut().ok_or_else(short)?;
        if next.start < boundary - 1e-9 {
            let mut head = next.clone();
            head.duration = boundary - next.start;
            next.duration -= head.duration;
            next.start = boundary;
            notes.push(head);
            let mut piece = after[0].clone();
            piece["end"] = json!(boundary);
            after[0]["start"] = json!(boundary);
            report.push(piece);
        } else if next.start > boundary + 1e-9 {
            return Err(short());
        }
        if notes.is_empty() || tail.iter().any(|n| n.duration <= 0.) {
            return Err(short());
        }
        if let Some(reading) = &self.reading {
            let marks = crate::interpretation::reading(&json!({"reading":reading}), 2)
                .map_err(|(_, e)| e)?;
            if marks.len() != 2 {
                return Err(format!(
                    "{at}: enter two sung syllables separated by a hyphen"
                ));
            }
            let first = &mut syllables[i];
            let mut second = first.clone();
            second.word_start = false;
            second.phones.onset.clear();
            first.phones.coda.clear();
            second.phones.stress = 0;
            if let Some([from, to]) = &self.targets {
                first.phones.nucleus = accent.target(from)?;
                second.phones.nucleus = accent.target(to)?;
                if first
                    .phones
                    .onset
                    .last()
                    .is_some_and(|p| p == "Y" || p == "W")
                {
                    first.phones.onset.pop();
                }
            } else {
                second.phones.nucleus = accent.target("commA")?;
            }
            let sounds = [first.phones.clone(), second.phones.clone()];
            let art = Settings::default().guided_word(reading, 0, &sounds, &marks)?;
            first.articulation = Some(art[0]);
            second.articulation = Some(art[1]);
            first.weak = false;
            second.weak = false;
            syllables.insert(i + 1, second);
            line.syllables.insert(i + 1, line.syllables[i].clone());
            events.insert(i + 1, events[i].clone());
            for (j, label) in reading.split('-').enumerate() {
                events[i + j]["sung_as"] = json!(label);
                events[i + j]["weak"] = json!(false);
            }
        }
        line.syllables[i].duration = q - line.syllables[i].quarter;
        line.syllables[i + 1].quarter = q;
        line.syllables[i + 1].duration = end - q;
        syllables[i].notes = notes;
        syllables[i + 1].notes = tail;
        events[i]["notes"] = json!(report);
        events[i + 1]["notes"] = json!(after);
        events[i]["end"] = json!(boundary);
        events[i + 1]["start"] = json!(boundary);
        for j in 0..2 {
            events[i + j]["unit"] = json!([at, j]);
        }
        Ok(())
    }
}
