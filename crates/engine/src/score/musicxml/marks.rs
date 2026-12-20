//! Interpret directions at the written offset without moving the note cursor.
use super::*;

pub(super) fn mark(position: Position, kind: &str, value: &str, staff: u32) -> Mark {
    Mark {
        position,
        kind: kind.into(),
        value: value.into(),
        staff,
        end: None,
        voice: None,
        pitch: None,
    }
}
pub(super) fn dynamic_mark(n: Node<'_>, pos: Position, staff: u32) -> Mark {
    mark(
        pos,
        "dynamic",
        if tag(n) == "other-dynamics" {
            text(n)
        } else {
            tag(n)
        },
        staff,
    )
}

impl Reader<'_> {
    pub(super) fn attributes(&mut self, n: Node<'_>, pos: Position) -> Result<(), String> {
        for c in elements(n) {
            let number = c
                .attribute("number")
                .unwrap_or("0")
                .parse()
                .map_err(error)?;
            let m = match tag(c) {
                "divisions" => {
                    self.divisions = positive(text(c))?;
                    continue;
                }
                "key" => {
                    let mut key = integer(text(one(c, "fifths")?))?.to_string();
                    if let Some(mode) = field(c, "mode") {
                        key.push(' ');
                        key.push_str(mode)
                    }
                    mark(pos, "key", &key, number)
                }
                "time" => {
                    let mut ratio = vec![];
                    let mut groups = elements(c);
                    while let Some(beats) = groups.next() {
                        if tag(beats) == "senza-misura" {
                            ratio.push("senza misura".into());
                            continue;
                        }
                        let unit = groups
                            .next()
                            .filter(|u| tag(*u) == "beat-type")
                            .ok_or("missing beat-type")?;
                        if tag(beats) != "beats" {
                            return Err("invalid metre".into());
                        }
                        for count in text(beats).split('+') {
                            ratio.push(format!("{}/{}", positive(count)?, positive(text(unit))?))
                        }
                    }
                    if ratio.is_empty() {
                        return Err("empty metre".into());
                    }
                    mark(pos, "metre", &ratio.join("+"), number)
                }
                "clef" | "staff-details" | "staves" => continue,
                name => return Err(format!("unsupported attribute {name}")),
            };
            self.marks.push(located(self.source, c, m));
        }
        Ok(())
    }

    pub(super) fn direction(&mut self, n: Node<'_>, pos: Position) -> Result<(), String> {
        let staff = staff(n)?;
        if tag(n) == "harmony" {
            let chord = super::chords::read(n, pos, staff)?;
            self.chords.push(located(self.source, n, chord));
            return Ok(());
        }
        let sound = if tag(n) == "sound" {
            Some(n)
        } else {
            child(n, "sound")
        };
        let tempo = sound.and_then(|s| s.attribute("tempo"));
        for c in children(n, "direction-type").flat_map(elements) {
            let m = match tag(c) {
                "dynamics" => {
                    for d in elements(c) {
                        self.marks
                            .push(located(self.source, d, dynamic_mark(d, pos, staff)))
                    }
                    continue;
                }
                "wedge" => {
                    let key = (staff, c.attribute("number").unwrap_or("1").to_string());
                    match attr(c, "type")? {
                        "stop" => {
                            let i = self.wedges.remove(&key).ok_or("unmatched hairpin stop")?;
                            self.marks[i].value.end = Some(pos);
                            self.marks[i].span.bytes.end = c.range().end;
                            continue;
                        }
                        kind @ ("crescendo" | "diminuendo") => {
                            if self.wedges.insert(key, self.marks.len()).is_some() {
                                return Err("duplicate hairpin".into());
                            }
                            mark(pos, kind, "", staff)
                        }
                        _ => return Err("unsupported wedge".into()),
                    }
                }
                "words" => {
                    let lower = text(c).to_lowercase();
                    let technique = lower.trim_end_matches('.');
                    let mut m = if matches!(technique, "pizz" | "arco") {
                        mark(pos, "string-technique", technique, staff)
                    } else {
                        mark(pos, "words", text(c), staff)
                    };
                    m.voice = field(n, "voice").map(String::from);
                    m
                }
                "metronome" if tempo.is_some() => continue,
                "metronome" => {
                    let factor = match field(c, "beat-unit") {
                        Some("whole") => 4.,
                        Some("half") => 2.,
                        Some("quarter") => 1.,
                        Some("eighth") => 0.5,
                        Some("16th") => 0.25,
                        _ => return Err("unsupported metronome unit".into()),
                    };
                    let dots = children(c, "beat-unit-dot").count() as i32;
                    let bpm = rate(text(one(c, "per-minute")?))? * factor * (2. - 2f64.powi(-dots));
                    mark(pos, "tempo", &bpm.to_string(), staff)
                }
                name => return Err(format!("unsupported direction {name}")),
            };
            self.marks.push(located(self.source, c, m));
        }
        if let Some(value) = tempo {
            rate(value)?;
            self.marks
                .push(located(self.source, n, mark(pos, "tempo", value, staff)));
        }
        Ok(())
    }
}
fn rate(s: &str) -> Result<f64, String> {
    s.parse::<f64>()
        .ok()
        .filter(|n| n.is_finite() && *n > 0.)
        .ok_or_else(|| format!("invalid tempo {s}"))
}
