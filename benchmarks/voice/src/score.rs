//! Read the monophonic ABC parts used by the Concert vocal planner.
//! Written time is measured in quarter notes, including rests and pickups.
use std::collections::BTreeMap;

#[derive(Debug, PartialEq)]
pub struct Note<'a> {
    pub bar: usize,
    pub beat: f64,
    pub start: f64,
    pub duration: f64,
    pub midi: Option<i16>,
    pub tied_forward: bool,
    pub decorations: Vec<&'a str>,
    pub lyric: Option<&'a str>,
}

#[derive(Debug, Default)]
pub struct VocalScore<'a> {
    pub notes: Vec<Note<'a>>,
    pub metre: (u32, u32),
    pub quarter_bpm: f64,
}

fn ratio(s: &str) -> Option<(u32, u32)> {
    let (a, b) = s.trim().split_once('/')?;
    Some((
        a.parse().ok().filter(|&v| v > 0)?,
        b.parse().ok().filter(|&v| v > 0)?,
    ))
}

fn digits<'a>(s: &mut &'a str) -> &'a str {
    let n = s.bytes().take_while(u8::is_ascii_digit).count();
    let (digits, rest) = s.split_at(n);
    *s = rest;
    digits
}

fn length(s: &mut &str) -> Result<f64, &'static str> {
    let n = digits(s);
    let mut value: f64 = if n.is_empty() {
        1.0
    } else {
        n.parse().map_err(|_| "invalid note length")?
    };
    while let Some(rest) = s.strip_prefix('/') {
        *s = rest;
        let d = digits(s);
        value /= if d.is_empty() {
            2.0
        } else {
            d.parse().map_err(|_| "invalid denominator")?
        };
    }
    if value > 0.0 && value.is_finite() {
        Ok(value)
    } else {
        Err("invalid note length")
    }
}

#[derive(Default)]
struct Position {
    start: f64,
    beat: f64,
    bar: usize,
    accidentals: BTreeMap<(u8, i16), i16>,
}

impl Position {
    fn music<'a>(
        &mut self,
        mut s: &'a str,
        key: i16,
        unit: f64,
        notes: &mut Vec<Note<'a>>,
    ) -> Result<(), &'static str> {
        let mut decorations = Vec::new();
        while !s.trim_start().is_empty() {
            s = s.trim_start();
            if let Some(rest) = s.strip_prefix('|') {
                self.beat = 0.0;
                self.bar += 1;
                self.accidentals.clear();
                s = rest.strip_prefix(']').unwrap_or(rest);
                continue;
            }
            if let Some(rest) = s.strip_prefix('!') {
                let (name, rest) = rest.split_once('!').ok_or("unterminated decoration")?;
                decorations.push(name);
                s = rest;
                continue;
            }
            if let Some(rest) = s.strip_prefix('[') {
                let (body, tail) = rest.split_once(']').ok_or("unterminated chord")?;
                if body.is_empty() || body.contains(['[', '|']) {
                    return Err("invalid chord");
                }
                let (start, beat, index) = (self.start, self.beat, notes.len());
                self.music(body, key, unit, notes)?;
                let chord = notes
                    .get_mut(index..)
                    .filter(|ns| !ns.is_empty())
                    .ok_or("empty chord")?;
                s = tail;
                let factor = length(&mut s)?;
                for n in chord.iter_mut() {
                    n.start = start;
                    n.beat = beat;
                    n.duration *= factor;
                    n.decorations.extend_from_slice(&decorations);
                }
                self.start = start + chord[0].duration;
                self.beat = beat + chord[0].duration;
                decorations.clear();
                continue;
            }
            let accidental = [("^^", 2), ("__", -2), ("^", 1), ("_", -1), ("=", 0)]
                .into_iter()
                .find_map(|(prefix, v)| {
                    s.strip_prefix(prefix).map(|tail| {
                        s = tail;
                        v
                    })
                });
            let letter = *s.as_bytes().first().ok_or("missing pitch")?;
            let midi = match letter {
                b'z' | b'x' => {
                    s = &s[1..];
                    None
                }
                b'A'..=b'G' | b'a'..=b'g' => {
                    s = &s[1..];
                    let mut octave: i16 = if letter.is_ascii_lowercase() { 5 } else { 4 };
                    while let Some(mark) = s.bytes().next().filter(|m| matches!(m, b',' | 39)) {
                        octave = octave
                            .checked_add(if mark == b',' { -1 } else { 1 })
                            .ok_or("invalid octave")?;
                        s = &s[1..];
                    }
                    let name = letter.to_ascii_uppercase();
                    if let Some(change) = accidental {
                        self.accidentals.insert((name, octave), change);
                    }
                    let circle = if key < 0 { b"BEADGCF" } else { b"FCGDAEB" };
                    let change = self
                        .accidentals
                        .get(&(name, octave))
                        .copied()
                        .unwrap_or_else(|| {
                            if circle[..key.unsigned_abs() as usize].contains(&name) {
                                key.signum()
                            } else {
                                0
                            }
                        });
                    let semitone = [9, 11, 0, 2, 4, 5, 7][usize::from(name - b'A')];
                    let pitch = 12 * (i32::from(octave) + 1) + semitone + i32::from(change);
                    Some(i16::try_from(pitch).map_err(|_| "invalid pitch")?)
                }
                _ => return Err("unsupported token in vocal part"),
            };
            let duration = unit * length(&mut s)?;
            let tied_forward = s.starts_with('-');
            if tied_forward {
                s = &s[1..];
            }
            notes.push(Note {
                bar: self.bar,
                beat: self.beat,
                start: self.start,
                duration,
                midi,
                tied_forward,
                decorations: std::mem::take(&mut decorations),
                lyric: None,
            });
            self.start += duration;
            self.beat += duration;
        }
        Ok(())
    }
}

/// Select a part by its ABC voice ID. Lyric tokens retain hyphens and melisma marks.
pub fn read_vocal_part<'a>(abc: &'a str, voice: &str) -> Result<VocalScore<'a>, &'static str> {
    let mut score = VocalScore::default();
    let mut unit = None;
    let mut key = None;
    let mut selected = false;
    let mut position = Position {
        bar: 1,
        ..Default::default()
    };
    let mut line_start = 0;
    let mut tunes = 0;
    for raw in abc.trim_start_matches('\u{feff}').lines() {
        let raw = raw.trim();
        if raw.starts_with("%%abc-include") || raw.starts_with("I:abc-include") {
            return Err("expand ABC includes first");
        }
        let line = raw.split('%').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("[V:") {
            let (id, tail) = rest.split_once(']').ok_or("unterminated voice selector")?;
            selected = id == voice;
            if !selected || tail.trim().is_empty() {
                continue;
            }
            line_start = score.notes.len();
            position.music(
                tail,
                key.ok_or("missing key")?,
                unit.ok_or("missing unit length")?,
                &mut score.notes,
            )?;
        } else if line.as_bytes().get(1) == Some(&b':') {
            let value = line[2..].trim();
            match line.as_bytes()[0] {
                b'X' => {
                    tunes += 1;
                    if tunes > 1 {
                        return Err("read one ABC tune at a time");
                    }
                }
                b'M' => score.metre = ratio(value).ok_or("invalid metre")?,
                b'L' => {
                    let (a, b) = ratio(value).ok_or("invalid unit length")?;
                    unit = Some(4. * f64::from(a) / f64::from(b));
                }
                b'Q' => {
                    let (beat, rate) = value.split_once('=').ok_or("invalid tempo")?;
                    let (a, b) = ratio(beat).ok_or("invalid tempo unit")?;
                    score.quarter_bpm = rate.trim().parse::<f64>().map_err(|_| "invalid tempo")?
                        * 4.
                        * f64::from(a)
                        / f64::from(b);
                    if !(score.quarter_bpm.is_finite() && score.quarter_bpm > 0.) {
                        return Err("invalid tempo");
                    }
                }
                b'K' => {
                    let keys = [
                        "Cb", "Gb", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B",
                        "F#", "C#",
                    ];
                    key = Some(
                        keys.iter()
                            .position(|&k| k == value)
                            .ok_or("unsupported vocal key")? as i16
                            - 7,
                    );
                }
                b'w' if selected => {
                    let mut notes = score.notes[line_start..]
                        .iter_mut()
                        .filter(|n| n.midi.is_some());
                    for token in value
                        .split_whitespace()
                        .flat_map(|word| word.split_inclusive('-'))
                    {
                        notes.next().ok_or("too many lyric syllables")?.lyric = Some(token);
                    }
                }
                _ => {}
            }
        } else if selected {
            line_start = score.notes.len();
            position.music(
                line,
                key.ok_or("missing key")?,
                unit.ok_or("missing unit length")?,
                &mut score.notes,
            )?;
        }
    }
    if score.notes.is_empty() {
        Err("vocal part has no notes")
    } else {
        Ok(score)
    }
}
