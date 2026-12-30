//! ABC note groups share an onset. Only the first member advances the clock.
use super::*;

fn take(s: &mut &str, c: char) -> bool {
    if let Some(rest) = s.strip_prefix(c) {
        *s = rest;
        true
    } else {
        false
    }
}
fn number(s: &mut &str, default: i64) -> Result<i64, String> {
    let n = s.bytes().take_while(u8::is_ascii_digit).count();
    if n == 0 {
        return Ok(default);
    }
    let (digits, rest) = s.split_at(n);
    *s = rest;
    positive(digits)
}
fn length(s: &mut &str) -> Result<Fraction, String> {
    let mut factor = Fraction::new(number(s, 1)?, 1)?;
    while take(s, '/') {
        factor = factor.mul_checked(Fraction::new(1, number(s, 2)?)?)?;
    }
    Ok(factor)
}
fn quoted<'a>(s: &mut &'a str, c: char) -> Result<&'a str, String> {
    let (value, rest) = s[1..]
        .split_once(c)
        .ok_or_else(|| format!("missing closing {c}"))?;
    *s = rest;
    Ok(value)
}

impl Voice {
    fn pitch(&mut self, s: &mut &str, key: i64) -> Result<((u8, i32), i64, Pitch), String> {
        let accidental = [("^^", 2), ("__", -2), ("^", 1), ("_", -1), ("=", 0)]
            .into_iter()
            .find_map(|(prefix, v)| {
                let rest = s.strip_prefix(prefix)?;
                *s = rest;
                Some(v)
            });
        let Some(letter @ (b'A'..=b'G' | b'a'..=b'g')) = s.bytes().next() else {
            return Err(format!("expected note, found {s:?}"));
        };
        *s = &s[1..];
        let mut octave = if letter.is_ascii_lowercase() { 5 } else { 4 };
        while s.starts_with([',', '\'']) {
            octave += if s.starts_with(',') { -1 } else { 1 };
            if !(-1..=9).contains(&octave) {
                return Err("invalid octave".into());
            }
            *s = &s[1..];
        }
        let name = letter.to_ascii_uppercase();
        let written = (name, octave);
        if let Some(change) = accidental {
            self.accidentals.insert(written, change);
        }
        let circle = if key < 0 { b"BEADGCF" } else { b"FCGDAEB" };
        let default = if circle[..key.unsigned_abs() as usize].contains(&name) {
            key.signum()
        } else {
            0
        };
        let change = accidental
            .or_else(|| self.ties.get(&written).copied())
            .or_else(|| self.accidentals.get(&written).copied())
            .unwrap_or(default);
        let midi = 12 * i64::from(octave + 1) + harmony::natural(name) + change;
        if !(0..=127).contains(&midi) {
            return Err("pitch outside MIDI range".into());
        }
        let suffix = ["bb", "b", "", "#", "##"][(change + 2) as usize];
        let pitch = if self.percussion {
            Pitch::Unpitched
        } else {
            Pitch::Pitched {
                midi: Fraction::new(midi, 1)?,
                spelling: format!("{}{suffix}{octave}", name as char),
            }
        };
        Ok((written, change, pitch))
    }

    fn group(
        &mut self,
        input: &Input,
        s: &mut &str,
        key: i64,
        unit: Fraction,
    ) -> Result<(), String> {
        let start = *s;
        let chord = take(s, '[');
        let hidden = s.starts_with('x');
        let rest = !chord && (take(s, 'z') || take(s, 'x'));
        let mut pitches = vec![];
        if rest {
            pitches.push((None, Pitch::Rest))
        } else {
            loop {
                let (name, change, pitch) = self.pitch(s, key)?;
                pitches.push((Some((name, change)), pitch));
                if !chord || take(s, ']') {
                    break;
                }
            }
            self.sung.push(self.notes.len());
        }
        let duration = unit.mul_checked(length(s)?)?;
        let forward = take(s, '-');
        if rest && forward {
            return Err("rest cannot start a tie".into());
        }
        let span = input.span(&start[..start.len() - s.len()]);
        let mut outgoing = BTreeMap::new();
        for (written, pitch) in pitches {
            let mut incoming = false;
            if let Some((name, change)) = written {
                if let Some(previous) = self.ties.remove(&name) {
                    if previous != change {
                        return Err("tie changes pitch".into());
                    }
                    incoming = true;
                }
                if forward {
                    outgoing.insert(name, change);
                }
            }
            let tie = match (incoming, forward) {
                (true, true) => Some(Link::Continue),
                (true, false) => Some(Link::Stop),
                (false, true) => Some(Link::Start),
                _ => None,
            };
            self.notes.push(Located::new(
                Note {
                    position: self.position(),
                    duration,
                    pitch,
                    voice: "1".into(),
                    staff: 1,
                    hidden,
                    tie,
                    lyrics: vec![],
                },
                span.clone(),
            ));
        }
        if !self.ties.is_empty() {
            return Err("tie has no matching pitch".into());
        }
        self.ties = outgoing;
        self.beat = self.beat.add_checked(duration)?;
        Ok(())
    }

    fn decoration(&mut self, name: &str, span: Span) -> Result<(), String> {
        let position = self.position();
        let (kind, value) = match name {
            "p" | "pp" | "ppp" | "mp" | "mf" | "f" | "ff" | "fff" => ("dynamic", name),
            "breath" | "accent" | "arpeggio" | "fermata" | "harmonic" | "open" => (name, ""),
            "." => ("staccato", ""),
            "u" => ("upbow", ""),
            "v" => ("downbow", ""),
            "(" => {
                self.slurs.push(self.marks.len());
                ("slur", "")
            }
            ")" => {
                let i = self.slurs.pop().ok_or("unmatched slur end")?;
                self.marks[i].value.end = Some(
                    self.notes
                        .last()
                        .ok_or("slur without notes")?
                        .value
                        .position,
                );
                self.marks[i].span.bytes.end = span.bytes.end;
                return Ok(());
            }
            "<(" | ">(" if self.wedge.is_none() => {
                self.wedge = Some(self.marks.len());
                (
                    if name == "<(" {
                        "crescendo"
                    } else {
                        "diminuendo"
                    },
                    &name[..1],
                )
            }
            "<)" | ">)" => {
                let i = self.wedge.take().ok_or("unmatched hairpin end")?;
                if self.marks[i].value.value != name[..1] {
                    return Err("mismatched hairpin".into());
                }
                self.marks[i].value.end = Some(position);
                self.marks[i].span.bytes.end = span.bytes.end;
                return Ok(());
            }
            _ => return Err(format!("unsupported decoration {name:?}")),
        };
        self.marks
            .push(Located::new(mark(position, kind, value), span));
        Ok(())
    }

    pub(super) fn music(
        &mut self,
        input: &Input,
        mut s: &str,
        unit: Fraction,
        metre: Fraction,
        key: i64,
    ) -> Result<(), String> {
        self.sung.clear();
        self.verse = 0;
        let mut pending = false;
        while !s.is_empty() {
            let start = s;
            match s.as_bytes()[0] {
                b'|' if !pending => {
                    s = &s[1..];
                    take(&mut s, ']');
                    self.bar(metre);
                }
                b'"' => {
                    let symbol = quoted(&mut s, '"')?;
                    let token = &start[..start.len() - s.len()];
                    if let Some(text) = symbol.strip_prefix('^') {
                        self.marks
                            .push(input.located(token, mark(self.position(), "text", text)));
                    } else {
                        self.chords
                            .push(input.located(token, harmony::chord(symbol, self.position())?));
                    }
                    pending = true;
                }
                b'!' | b'.' | b'u' | b'v' | b'(' | b')' => {
                    let name = if s.starts_with('!') {
                        quoted(&mut s, '!')?
                    } else {
                        let c = &s[..1];
                        s = &s[1..];
                        c
                    };
                    self.decoration(name, input.span(&start[..start.len() - s.len()]))?;
                    pending = name != ")";
                }
                _ => {
                    self.group(input, &mut s, key, unit)?;
                    pending = false;
                }
            }
            s = s.trim_start();
        }
        if pending {
            return Err("direction without a note".into());
        }
        Ok(())
    }
}
