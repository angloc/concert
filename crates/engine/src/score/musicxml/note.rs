//! Written note identity, ties, lyric boundaries and note-attached marks.
use super::*;

fn link(s: &str) -> Result<Link, String> {
    match s {
        "start" => Ok(Link::Start),
        "continue" => Ok(Link::Continue),
        "stop" => Ok(Link::Stop),
        _ => Err(format!("invalid link {s:?}")),
    }
}

fn lyric(n: Node<'_>) -> Result<Lyric, String> {
    if elements(n).any(|c| !matches!(tag(c), "text" | "extend" | "syllabic"))
        || children(n, "text").count() > 1
    {
        return Err("unsupported lyric structure".into());
    }
    let syllabic = match field(n, "syllabic") {
        None => None,
        Some("single") => Some(Syllabic::Single),
        Some("begin") => Some(Syllabic::Begin),
        Some("middle") => Some(Syllabic::Middle),
        Some("end") => Some(Syllabic::End),
        _ => return Err("invalid syllabic boundary".into()),
    };
    let extend = child(n, "extend")
        .map(|e| link(e.attribute("type").unwrap_or("start")))
        .transpose()?;
    let text = field(n, "text").unwrap_or("");
    if text.is_empty() && extend.is_none() {
        return Err("empty lyric".into());
    }
    Ok(Lyric {
        verse: n.attribute("number").unwrap_or("1").into(),
        text: text.into(),
        syllabic,
        extend,
    })
}

fn pitch(n: Node<'_>) -> Result<Pitch, String> {
    let mut kinds = elements(n).filter(|c| matches!(tag(*c), "pitch" | "rest" | "unpitched"));
    let p = kinds.next().ok_or("missing pitch or rest")?;
    if kinds.next().is_some() {
        return Err("multiple pitches in one note".into());
    }
    match tag(p) {
        "rest" => return Ok(Pitch::Rest),
        "unpitched" => return Ok(Pitch::Unpitched),
        _ => (),
    }
    let step = text(one(p, "step")?);
    let [letter @ b'A'..=b'G'] = step.as_bytes() else {
        return Err("invalid pitch step".into());
    };
    let octave = integer(text(one(p, "octave")?))?;
    if !(-1..=9).contains(&octave) {
        return Err("invalid octave".into());
    }
    let alter = field(p, "alter").unwrap_or("0");
    let (whole, decimal) = alter.split_once('.').unwrap_or((alter, ""));
    let scale = 10i64
        .checked_pow(decimal.len() as u32)
        .ok_or("invalid pitch alteration")?;
    let delta = Fraction::new(integer(&format!("{whole}{decimal}"))?, scale)?;
    let midi =
        Fraction::new(12 * (octave + 1) + harmony::natural(*letter), 1)?.add_checked(delta)?;
    if midi < Fraction::default() || midi > Fraction::new(127, 1)? {
        return Err("pitch outside MIDI range".into());
    }
    let suffix = match delta.to_string().as_str() {
        "-2" => "bb".into(),
        "-1" => "b".into(),
        "0" => String::new(),
        "1" => "#".into(),
        "2" => "##".into(),
        _ => format!("({delta})"),
    };
    Ok(Pitch::Pitched {
        midi,
        spelling: format!("{step}{suffix}{octave}"),
    })
}

impl Reader<'_> {
    pub(super) fn note(
        &mut self,
        n: Node<'_>,
        position: Position,
        duration: Fraction,
    ) -> Result<(), String> {
        for field in ["staff", "voice", "chord", "grace"] {
            if children(n, field).nth(1).is_some() {
                return Err(format!("duplicate {field} on note"));
            }
        }
        let mut note = Note {
            position,
            duration,
            pitch: pitch(n)?,
            voice: field(n, "voice").unwrap_or("1").into(),
            staff: staff(n)?,
            hidden: n.attribute("print-object") == Some("no"),
            tie: None,
            lyrics: vec![],
        };
        for c in elements(n) {
            match tag(c) {
                "lyric" => note.lyrics.push(located(self.source, c, lyric(c)?)),
                "notations" => {
                    for m in elements(c) {
                        match tag(m) {
                            "articulations" | "technical" | "dynamics" => {
                                for item in elements(m) {
                                    self.note_mark(item, &note, tag(m) == "dynamics")?;
                                }
                            }
                            "fermata" | "arpeggiate" | "slur" => self.note_mark(m, &note, false)?,
                            "tied" | "tuplet" => (),
                            name => return Err(format!("unsupported notation {name}")),
                        }
                    }
                }
                "pitch" | "rest" | "unpitched" | "chord" | "duration" | "voice" | "staff"
                | "tie" | "type" | "dot" | "accidental" | "stem" | "beam" | "instrument"
                | "notehead" | "time-modification" | "grace" => (),
                name => return Err(format!("unsupported note element {name}")),
            }
        }
        for tie in
            children(n, "tie").chain(children(n, "notations").flat_map(|ns| children(ns, "tied")))
        {
            let value = link(attr(tie, "type")?)?;
            note.tie = Some(if note.tie.is_some_and(|l| l != value) {
                Link::Continue
            } else {
                value
            });
        }
        if note.pitch == Pitch::Rest
            && (note.tie.is_some() || !note.lyrics.is_empty() || child(n, "chord").is_some())
        {
            return Err("rest with a lyric, tie or chord".into());
        }
        self.notes.push(located(self.source, n, note));
        Ok(())
    }
    fn note_mark(&mut self, n: Node<'_>, note: &Note, dynamic: bool) -> Result<(), String> {
        let mut m = if dynamic {
            dynamic_mark(n, note.position, note.staff)
        } else {
            let kind = tag(n);
            if !matches!(
                kind,
                "accent"
                    | "strong-accent"
                    | "staccato"
                    | "staccatissimo"
                    | "tenuto"
                    | "detached-legato"
                    | "breath-mark"
                    | "caesura"
                    | "fermata"
                    | "arpeggiate"
                    | "slur"
                    | "harmonic"
                    | "open-string"
                    | "up-bow"
                    | "down-bow"
            ) {
                return Err(format!("unsupported note mark {kind}"));
            }
            let value = elements(n)
                .next()
                .map(tag)
                .or_else(|| n.attribute("type"))
                .unwrap_or_else(|| text(n));
            mark(note.position, kind, value, note.staff)
        };
        m.voice = Some(note.voice.clone());
        if let Pitch::Pitched { midi, .. } = note.pitch {
            m.pitch = Some(midi)
        }
        self.marks.push(located(self.source, n, m));
        Ok(())
    }
}
