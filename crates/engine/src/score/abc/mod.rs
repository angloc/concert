//! Read one ABC tune. Each declared voice owns its written cursor and lyrics.
mod music;
mod words;
use super::*;
use std::collections::BTreeMap;

struct Input<'a> {
    name: &'a str,
    text: &'a str,
}
impl Input<'_> {
    fn span(&self, s: &str) -> Span {
        let start = s.as_ptr() as usize - self.text.as_ptr() as usize;
        Span {
            starts_lyric_line: false,
            source: self.name.into(),
            bytes: start..start + s.len(),
        }
    }
    fn located<T>(&self, s: &str, value: T) -> Located<T> {
        Located::new(value, self.span(s))
    }
}

#[derive(Default)]
struct Voice {
    id: String,
    name: String,
    percussion: bool,
    bars: Vec<Located<Bar>>,
    notes: Vec<Located<Note>>,
    marks: Vec<Located<Mark>>,
    chords: Vec<Located<Chord>>,
    beat: Fraction,
    first: usize,
    accidentals: BTreeMap<(u8, i32), i64>,
    ties: BTreeMap<(u8, i32), i64>,
    slurs: Vec<usize>,
    wedge: Option<usize>,
    sung: Vec<usize>,
    verse: usize,
    lines: BTreeMap<usize, words::Line>,
}

fn mark(position: Position, kind: &str, value: &str) -> Mark {
    Mark {
        position,
        kind: kind.into(),
        value: value.into(),
        staff: if matches!(kind, "metre" | "key") {
            0
        } else {
            1
        },
        voice: None,
        pitch: None,
        end: None,
    }
}

impl Voice {
    fn position(&self) -> Position {
        Position {
            bar: self.bars.len(),
            beat: self.beat,
        }
    }
    fn bar(&mut self, metre: Fraction) {
        if self.first == self.notes.len() {
            return;
        }
        let mut span = self.notes[self.first].span.clone();
        span.bytes.end = self.notes.last().unwrap().span.bytes.end;
        let implicit = self.bars.is_empty() && self.beat < metre;
        let pickup = implicit || self.bars.first().is_some_and(|b| b.value.implicit);
        let label = (self.bars.len() + usize::from(!pickup)).to_string();
        self.bars.push(Located::new(
            Bar {
                label,
                duration: self.beat,
                implicit,
            },
            span,
        ));
        self.first = self.notes.len();
        self.beat = Fraction::default();
        self.accidentals.clear();
    }
    fn finish(mut self, metre: Fraction) -> Result<Part, String> {
        self.bar(metre);
        if !self.ties.is_empty() || !self.slurs.is_empty() || self.wedge.is_some() {
            return Err(format!("{}: unfinished tie, slur or hairpin", self.id));
        }
        let part = Part {
            id: self.id,
            name: self.name,
            clock: Clock::new(self.bars)?,
            notes: self.notes,
            marks: self.marks,
            chords: self.chords,
        };
        part.words()?;
        Ok(part)
    }
}

fn positive(s: &str) -> Result<i64, String> {
    s.parse()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| format!("expected positive integer, found {s:?}"))
}
fn quarters(s: &str) -> Result<Fraction, String> {
    let (n, d) = s.split_once('/').ok_or("expected a fraction")?;
    Fraction::new(positive(n)?, positive(d)?)?.mul_checked(Fraction::new(4, 1)?)
}

#[derive(Default)]
struct Tune {
    title: String,
    voices: Vec<Voice>,
    current: usize,
    unit: Option<Fraction>,
    metre: Fraction,
    key: i64,
    headers: Vec<Located<Mark>>,
    body: bool,
    numbered: bool,
}

impl Tune {
    fn select(&mut self, id: &str) -> Result<(), String> {
        self.current = self
            .voices
            .iter()
            .position(|v| v.id == id)
            .ok_or_else(|| format!("unknown voice {id:?}"))?;
        Ok(())
    }
    fn header(&mut self, input: &Input, line: &str) -> Result<(), String> {
        let value = line[2..].trim();
        let (kind, display) = match &line[..2] {
            "X:" if !self.numbered => {
                self.numbered = true;
                return Ok(());
            }
            "T:" => {
                self.title = value.into();
                return Ok(());
            }
            "C:" | "S:" => return Ok(()),
            "V:" => {
                let id = value.split_whitespace().next().ok_or("missing voice ID")?;
                if self.voices.iter().any(|v| v.id == id) {
                    return Err(format!("duplicate voice {id}"));
                }
                let mut name = id;
                let mut attrs = value[id.len()..].trim();
                let mut percussion = false;
                while !attrs.is_empty() {
                    if let Some(rest) = attrs.strip_prefix("name=\"") {
                        (name, attrs) = rest.split_once('"').ok_or("unfinished voice name")?;
                    } else {
                        let attr = attrs.split_whitespace().next().unwrap();
                        match attr {
                            "clef=perc" => percussion = true,
                            "clef=bass" | "clef=treble" | "stafflines=1" => (),
                            _ => return Err(format!("unsupported voice attribute {attr}")),
                        }
                        attrs = &attrs[attr.len()..];
                    }
                    attrs = attrs.trim();
                }
                self.voices.push(Voice {
                    id: id.into(),
                    name: name.into(),
                    percussion,
                    ..Voice::default()
                });
                return Ok(());
            }
            "M:" => {
                self.metre = quarters(value)?;
                ("metre", value.to_owned())
            }
            "L:" if self.unit.is_none() => {
                self.unit = Some(quarters(value)?);
                return Ok(());
            }
            "Q:" => {
                let (unit, bpm) = value.split_once('=').unwrap_or(("1/4", value));
                let tempo =
                    quarters(unit.trim())?.mul_checked(Fraction::new(positive(bpm.trim())?, 1)?)?;
                (
                    "tempo",
                    if tempo.to_string().contains('/') {
                        tempo.to_string()
                    } else {
                        format!("{tempo}.00")
                    },
                )
            }
            "K:" => {
                let (keys, mode) = if value.ends_with('m') {
                    (
                        "Abm Ebm Bbm Fm Cm Gm Dm Am Em Bm F#m C#m G#m D#m A#m",
                        "minor",
                    )
                } else {
                    ("Cb Gb Db Ab Eb Bb F C G D A E B F# C#", "major")
                };
                self.key = keys
                    .split_whitespace()
                    .position(|k| k == value)
                    .ok_or("unsupported key")? as i64
                    - 7;
                self.body = true;
                if self.voices.is_empty() {
                    self.voices.push(Voice {
                        id: "1".into(),
                        name: "1".into(),
                        ..Voice::default()
                    })
                }
                self.unit.get_or_insert(Fraction::new(
                    1,
                    if self.metre < Fraction::new(3, 1)? {
                        4
                    } else {
                        2
                    },
                )?);
                ("key", format!("{} {mode}", self.key))
            }
            _ => return Err(format!("unsupported field {line:?}")),
        };
        if self.headers.iter().any(|m| m.value.kind == kind) {
            return Err(format!("duplicate {kind}"));
        }
        self.headers.push(input.located(
            line,
            mark(
                Position {
                    bar: 0,
                    beat: Fraction::default(),
                },
                kind,
                &display,
            ),
        ));
        if self.body {
            self.headers.sort_by_key(|m| match m.value.kind.as_str() {
                "tempo" => 0,
                "key" => 1,
                _ => 2,
            });
            for (i, v) in self.voices.iter_mut().enumerate() {
                v.marks.extend(
                    self.headers
                        .iter()
                        .filter(|m| i == 0 || m.value.kind != "tempo")
                        .cloned(),
                );
            }
        }
        Ok(())
    }
    fn line(&mut self, input: &Input, raw: &str) -> Result<(), String> {
        let raw = raw.trim_start_matches('\u{feff}').trim();
        if raw.starts_with("%%") && !raw.starts_with("%%score ") {
            return Err(format!("unsupported directive {raw}"));
        }
        let mut line = raw.split('%').next().unwrap().trim();
        if line.is_empty() {
            return Ok(());
        }
        if !self.body {
            if line.as_bytes().get(1) != Some(&b':') {
                return Err("expected header ending in K:".into());
            }
            return self.header(input, line);
        }
        if let Some(id) = line.strip_prefix("V:") {
            return self.select(id.trim());
        }
        if let Some(rest) = line.strip_prefix("[V:") {
            let (id, tail) = rest.split_once(']').ok_or("unclosed voice selector")?;
            self.select(id)?;
            line = tail.trim();
        }
        let voice = &mut self.voices[self.current];
        if let Some(words) = line.strip_prefix("w:") {
            return voice.lyrics(input, words);
        }
        if let Some(mapping) = line.strip_prefix("I:percmap ") {
            let fields: Vec<_> = mapping.split_whitespace().collect();
            if !voice.percussion
                || !matches!(fields.as_slice(), [_, _, midi, "normal"] if midi.parse::<u8>().is_ok_and(|n|n<128))
            {
                return Err("invalid percussion mapping".into());
            }
            voice
                .marks
                .push(input.located(line, mark(voice.position(), "percmap", &line[2..])));
        } else if !line.is_empty() {
            voice.music(input, line, self.unit.unwrap(), self.metre, self.key)?;
        }
        Ok(())
    }
}

/// Read one UTF-8 ABC score without accessing files or following includes.
pub fn read_abc(source: &str, text: &str) -> Result<Score, String> {
    let input = Input { name: source, text };
    let mut tune = Tune {
        metre: Fraction::new(4, 1)?,
        ..Tune::default()
    };
    for (i, line) in text.lines().enumerate() {
        tune.line(&input, line)
            .map_err(|e| format!("{source}:{}: {e}", i + 1))?;
    }
    if !tune.body {
        return Err(format!("{source}: missing K: field"));
    }
    let end = text.lines().count();
    let parts = tune
        .voices
        .into_iter()
        .map(|v| {
            v.finish(tune.metre)
                .map_err(|e| format!("{source}:{end}: {e}"))
        })
        .collect::<Result<_, _>>()?;
    Ok(Score {
        title: tune.title,
        parts,
    })
}
