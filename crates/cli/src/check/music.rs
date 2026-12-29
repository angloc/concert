use super::*;
use concert_engine::{
    diction::{Accent, Lexicon},
    performance::{Singer, Timeline},
    score::{self, Fraction, Pitch, Position},
    structure,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
};

fn read(file: &Path) -> Checked<Score> {
    let mut bytes = vec![];
    fs::File::open(file)
        .and_then(|f| {
            f.take(score::MAX_SCORE_BYTES as u64 + 1)
                .read_to_end(&mut bytes)
        })
        .map_err(|e| error(file, "", "invalid-score", e))?;
    score::read_score(&file.to_string_lossy(), &bytes)
        .map_err(|e| error(file, "", "invalid-score", e))
}

fn name(part: &Part) -> &str {
    if part.name.is_empty() {
        &part.id
    } else {
        &part.name
    }
}
struct Range {
    low: u64,
    high: u64,
    shift: f64,
}
fn range(file: &Path, voice: bool, shift: f64) -> Checked<Option<Range>> {
    let data = document(file, if voice { "profile" } else { "instrument" })?;
    let limits = &data["pitch_range_midi"];
    if !voice && limits.is_null() {
        return Ok(None);
    }
    if let (Some(low), Some(high)) = (limits[0].as_u64(), limits[1].as_u64())
        && low <= high
        && high <= 127
        && list(limits).len() == 2
    {
        return Ok(Some(Range {
            low,
            high,
            shift: shift
                + if voice {
                    0.
                } else {
                    data["tuning_cents"].as_f64().unwrap_or_default() / 100.
                },
        }));
    }
    Err(error(
        file,
        "/pitch_range_midi",
        if voice {
            "invalid-profile"
        } else {
            "invalid-instrument"
        },
        "Pitch range must use ascending MIDI bounds from 0 to 127",
    ))
}

struct Findings<'a> {
    part: &'a Part,
    file: &'a Path,
    items: Vec<(Position, Value)>,
}
impl Findings<'_> {
    fn add(&mut self, pos: Position, code: &str, msg: String) {
        let severity = if code.starts_with("out-of-") {
            "advisory"
        } else {
            "error"
        };
        self.items.push((pos,json!({"file":self.file,"part":name(self.part),"position":self.part.clock.anchor(pos).unwrap_or_default(),"severity":severity,"code":code,"message":msg})))
    }
    fn finish(mut self, output: &mut Vec<Value>) {
        self.items.sort_by_key(|(p, _)| (p.bar, p.beat));
        output.extend(self.items.into_iter().map(|(_, d)| d))
    }
    fn bars(&mut self) -> Result<(), String> {
        let bars = self.part.clock.bars();
        let zero = Fraction::default();
        let mut expected = None;
        let mut pickup = None;
        for (bar, b) in bars.iter().enumerate() {
            let pos = Position { bar, beat: zero };
            for m in self
                .part
                .marks
                .iter()
                .map(|m| &m.value)
                .filter(|m| m.kind == "metre" && m.position == pos && m.staff <= 1)
            {
                expected = if m.value == "senza misura" {
                    None
                } else {
                    let mut length = zero;
                    for term in m.value.split('+') {
                        let (n, d) = term.split_once('/').ok_or("invalid metre")?;
                        let number = |s: &str| s.parse().map_err(|_| "invalid metre".to_string());
                        length = length.add_checked(Fraction::new(number(n)?, number(d)?)?)?;
                    }
                    Some(length.mul_checked(Fraction::new(4, 1)?)?)
                }
            }
            let Some(total) = expected else { continue };
            let duration = b.value.duration;
            if bar == 0 && bars.len() > 1 && duration < total {
                pickup = Some(duration);
                continue;
            }
            if b.value.implicit
                || duration == total
                || bar + 1 == bars.len()
                    && pickup.is_some_and(|p| duration.add_checked(p) == Ok(total))
            {
                continue;
            }
            self.add(
                pos,
                "bar-length",
                format!("{duration} quarter notes, expected {total}"),
            )
        }
        Ok(())
    }
    fn pitches(&mut self, score: &Score, ranges: &[Range]) {
        let mut chords: Vec<_> = score
            .parts
            .iter()
            .filter(|p| !p.chords.is_empty())
            .min_by_key(|p| {
                p.notes
                    .iter()
                    .any(|n| !matches!(n.value.pitch, Pitch::Rest))
            })
            .into_iter()
            .flat_map(|p| p.chords.iter().map(|c| &c.value))
            .collect();
        let order = |p: Position| (p.bar, p.beat);
        chords.sort_by_key(|c| order(c.position));
        let keys: Vec<_> = self
            .part
            .marks
            .iter()
            .map(|m| &m.value)
            .filter(|m| m.kind == "key")
            .collect();
        for note in self.part.notes.iter().map(|n| &n.value) {
            let Pitch::Pitched { midi, spelling } = &note.pitch else {
                continue;
            };
            let pos = note.position;
            let spelling = spelling.replace('b', "-");
            let pitch = midi.as_f64();
            let pc = pitch.rem_euclid(12.);
            if let Some(fifths) = keys
                .iter()
                .filter(|m| {
                    (m.staff == 0 || m.staff == note.staff) && order(m.position) <= order(pos)
                })
                .max_by_key(|m| order(m.position))
                .and_then(|m| m.value.split_whitespace().next()?.parse::<i32>().ok())
                && ![0., 2., 4., 5., 7., 9., 11.]
                    .contains(&(pc - 7. * f64::from(fifths)).rem_euclid(12.))
            {
                self.add(
                    pos,
                    "out-of-key",
                    format!("{spelling} is outside the key signature"),
                )
            }
            let end = chords.partition_point(|c| order(c.position) <= order(pos));
            if let Some(chord) = chords[..end].last()
                && !chord.pitch_classes.iter().any(|c| f64::from(*c) == pc)
            {
                self.add(
                    pos,
                    "out-of-chord",
                    format!("{spelling} is outside {}", chord.symbol),
                )
            }
            for Range { low, high, shift } in ranges {
                let sounding = pitch + shift;
                if sounding < *low as f64 || sounding > *high as f64 {
                    self.add(
                        pos,
                        "out-of-range",
                        format!("{spelling} sounds at MIDI {sounding}, outside {low}–{high}"),
                    )
                }
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Plan {
    pub docs: Value,
    pub structure: Value,
    pub voices: BTreeMap<String, concert_engine::audition::VocalPlan>,
    pub windows: BTreeMap<String, Vec<[f64; 2]>>,
    pub start: Option<Position>,
    pub performance: Value,
    pub band_performance: Option<Value>,
    pub lexicon: String,
    pub shift: f64,
}

pub(super) fn check(
    report: &Value,
    docs: Value,
    output: &mut Vec<Value>,
    structure: bool,
    describe: bool,
) -> Checked<Plan> {
    let mut windows = BTreeMap::new();
    let mut cast_plans = BTreeMap::new();
    let resources = &report["resources"];
    let production = &docs["production"];
    let cast = &report["cast"];
    let lead = string(&report["lead"]);
    let shift = production["transpose_semitones"]
        .as_f64()
        .or_else(|| production["transpose"].as_f64())
        .unwrap_or_default();
    let cues = if let Some(v) = resources.get("cues") {
        document(path(v), "cues")?
    } else {
        json!({})
    };
    let mut performances = BTreeMap::new();
    for p in fields(cast)
        .map(|(_, m)| &m["performance"])
        .chain([&resources["band_performance"]])
        .filter_map(Value::as_str)
        .collect::<BTreeSet<_>>()
    {
        performances.insert(p, document(Path::new(p), "performance")?);
    }
    let lex_file = path(&resources["lexicon"]);
    let invalid = |msg: String| error(lex_file, "", "invalid-lexicon", msg);
    let text = fs::read_to_string(lex_file).map_err(|e| invalid(e.to_string()))?;
    let lex = Lexicon::parse(&text).map_err(invalid)?;
    let mut guide = guide::Guide::load(&resources["pronunciation_guide"])?;
    let mut readings = BTreeMap::new();
    let mut scores = BTreeMap::new();
    let mut findings = vec![];
    let mut voices: Vec<_> = fields(cast)
        .filter(|(_, m)| m.get("voice").is_some())
        .collect();
    voices.sort_by_key(|(k, _)| k.as_str() != lead);
    let part_error = |k: &str, m: &Value, kind: &str| {
        let file = if production["cast"][k].get("part").is_some() {
            &resources["production"]
        } else {
            &resources["arrangement"]
        };
        error(
            path(file),
            &format!("/cast/{}/part", escape(k)),
            "invalid-part",
            format!("Unknown {kind} part '{}'", string(&m["part"])),
        )
    };
    for &(k, m) in &voices {
        let file = path(&m["score"]);
        if let std::collections::btree_map::Entry::Vacant(e) = scores.entry(file) {
            e.insert(read(file)?);
        }
        let score = &scores[file];
        let part = score
            .parts
            .iter()
            .find(|p| name(p) == m["part"])
            .ok_or_else(|| part_error(k, m, "vocal"))?;
        let limits = range(path(&m["voice"]), true, shift)?;
        let accent_file = path(&m["accent"]);
        let accent: Accent = serde_json::from_value(document(accent_file, "accent")?)
            .map_err(|e| error(accent_file, "", "invalid-accent", e))?;
        let mut f = Findings {
            file,
            part,
            items: vec![],
        };
        let bad_score = |msg: String| error(file, "", "invalid-score", msg);
        f.bars().map_err(bad_score)?;
        f.pitches(score, limits.as_slice());
        let words = part.words().map_err(bad_score)?;
        let choices = guide.validate(
            &words,
            accent_file
                .file_stem()
                .unwrap_or_default()
                .to_str()
                .unwrap_or_default(),
            &lex,
            &accent,
        )?;
        let mut assigned = vec![false; part.notes.len()];
        for (word, choice) in words.iter().zip(&choices) {
            for i in word.syllables.iter().flat_map(|s| &s.notes) {
                assigned[*i] = true
            }
            let pos = part.notes[word.syllables[0].notes[0]].value.position;
            let text = guide::normal(&word.text);
            let key = choice.key.as_ref().unwrap_or(&text);
            let prefix = format!("verse {}: '{text}'", word.verse);
            let written = word.syllables.len();
            match lex.pronounce(key, &accent).or_else(|e| {
                if e.starts_with("word not in lexicon") {
                    lex.pronounce(key.trim_matches('\''), &accent)
                } else {
                    Err(e)
                }
            }) {
                Ok((phones, _)) => {
                    if written != phones.len() {
                        f.add(
                            pos,
                            "lyric-syllables",
                            format!(
                                "{prefix} has {written} written syllables, expected {}",
                                phones.len()
                            ),
                        )
                    }
                }
                Err(e) if e.starts_with("word not in lexicon") => f.add(
                    pos,
                    "unknown-word",
                    format!("{prefix} is missing from the lexicon"),
                ),
                Err(e) => return Err(invalid(e)),
            }
        }
        for (n, used) in part.notes.iter().zip(assigned) {
            if !used && !matches!(n.value.pitch, Pitch::Rest) {
                f.add(
                    n.value.position,
                    "unassigned-syllable",
                    "Vocal note has no lyric".into(),
                )
            }
        }
        readings.insert(k, (accent, choices, words));
        f.finish(&mut findings)
    }
    let band = resources.get("instrumental_score").map(path);
    let mut ranges = BTreeMap::<&str, Vec<Range>>::new();
    for (_, m) in fields(cast).filter(|(_, v)| v.get("instrument").is_some()) {
        if band.is_none() {
            return Err(error(
                path(&resources["production"]),
                "/arrangement",
                "invalid-arrangement",
                "Instrumental performers need an arrangement score",
            ));
        }
        if let Some(limits) = range(path(&m["instrument"]), false, shift)? {
            ranges.entry(string(&m["part"])).or_default().push(limits)
        }
    }
    if let Some(file) = band {
        let score = read(file)?;
        for (k, m) in fields(cast).filter(|(_, v)| v.get("instrument").is_some()) {
            if !score.parts.iter().any(|p| name(p) == m["part"]) {
                return Err(part_error(k, m, "instrumental"));
            }
        }
        for part in &score.parts {
            let mut f = Findings {
                file,
                part,
                items: vec![],
            };
            f.bars()
                .map_err(|msg| error(file, "", "invalid-score", msg))?;
            f.pitches(&score, ranges.get(name(part)).map_or(&[], Vec::as_slice));
            f.finish(&mut findings)
        }
    }
    let mut seen = std::collections::HashSet::new();
    output.extend(findings.into_iter().filter(|d| seen.insert(d.to_string())));
    let mut plan = Value::Null;
    let mut clock = None;
    let mut start = None;
    let mut timeline = None;
    if !output.iter().any(|d| d["severity"] == "error") {
        guide.finish()?;
        for (k, m) in voices {
            let score = &scores[path(&m["score"])];
            let part = score.parts.iter().find(|p| name(p) == m["part"]).unwrap();
            let perf = performances
                .get(string(&m["performance"]))
                .unwrap_or(&Value::Null);
            references::phrases(score, part, m, perf)?;
            if k == lead {
                clock = Some(&part.clock);
            }
            let fail = |msg: String| error(path(&m["score"]), "", "invalid-structure", msg);
            let mut vocal = structure::voice(clock.unwrap(), part, perf).map_err(fail)?;
            let phrases = list(&vocal["phrases"]);
            references::sections(m, perf, phrases)?;
            if k == lead {
                references::lead(part, resources, &docs, perf, &cues, phrases)?;
            }
            if structure {
                if k == lead {
                    plan = structure::lead(score, part, perf).map_err(fail)?;
                    plan["cues"] = cues.get("cues").unwrap_or(&cues).clone();
                    plan["selectors"] = docs["song"]["sections"].clone();
                }
                let lines =
                    concert_engine::expression::resolve(part, perf, phrases).map_err(fail)?;
                if k == lead {
                    start = lines
                        .first()
                        .map(|line| part.clock.position(&line.start))
                        .transpose()
                        .map_err(fail)?;
                    timeline = Some(Timeline::new(&plan, &lines, perf).map_err(fail)?);
                }
                let time = timeline.as_ref().unwrap();
                if k == lead {
                    for (role, member) in fields(cast) {
                        if member.get("instrument").is_some()
                            && let Some(names) = member.get("sections")
                        {
                            windows.insert(
                                role.clone(),
                                time.windows(phrases, &lines, names).map_err(fail)?,
                            );
                        }
                    }
                }
                let (accent, choices, words) = &readings[k];
                let offset = docs["members"][k]["offset_ms"].as_f64().unwrap_or_default() / 1000.;
                let singer = Singer {
                    editor: None,
                    variation: serde_json::from_value(docs["members"][k]["variation"].clone())
                        .map_err(|e| fail(format!("cast.{k}.variation: {e}")))?,
                    part,
                    accent,
                    choices,
                    shift,
                    offset,
                };
                let mut performance = singer
                    .plan(time, &lex, &lines, phrases, &m["sections"])
                    .map_err(fail)?;
                let events = std::mem::take(&mut performance.events);
                cast_plans.insert(k.to_string(), performance);
                if k == lead {
                    plan["performed"] = time.report(part, &plan, &events).map_err(fail)?;
                }
                if describe {
                    let entries = catalogue(part, words, phrases, &lines, &events).map_err(fail)?;
                    vocal["catalogue"] =
                        json!({"title":score.title,"bpm":plan["tempo"][0]["bpm"],"lines":entries});
                    for field in ["variation", "offset_ms"] {
                        vocal[field] = docs["members"][k][field].clone();
                    }
                    plan["transpose"] = json!(shift);
                }
                if resources.get("pronunciation_guide").is_some() {
                    vocal["guide"] = json!(choices);
                }
                vocal["events"] = Value::Array(events);
                vocal["expression"] = json!(lines);
                plan["voices"][k] = vocal;
            }
        }
    }
    let mut take_performance = |source: &Value| {
        performances
            .remove(string(source))
            .unwrap_or_else(|| json!({"format_version": 1}))
    };
    Ok(Plan {
        docs,
        structure: plan,
        voices: cast_plans,
        windows,
        start,
        band_performance: (resources["band_performance"] != cast[lead]["performance"])
            .then(|| take_performance(&resources["band_performance"])),
        performance: take_performance(&cast[lead]["performance"]),
        lexicon: text,
        shift,
    })
}

// Keep the ruler on written quarters even when a performance stretches a rest.
fn catalogue(
    part: &Part,
    words: &[score::Word],
    phrases: &[Value],
    lines: &[concert_engine::expression::Line],
    events: &[Value],
) -> Result<Vec<Value>, String> {
    let mut lyrics = BTreeMap::new();
    for word in words {
        for (i, syl) in word.syllables.iter().enumerate() {
            let note = &part.notes[syl.notes[0]].value;
            let mut label = syl
                .text
                .trim_matches([',', '.', ';', ':', '!', '?'])
                .to_string();
            if i + 1 < word.syllables.len() {
                label.push('-');
            }
            lyrics.insert(
                (part.clock.anchor(note.position)?, word.verse.as_str()),
                (label, (i == 0).then_some(word.text.as_str()), note.staff),
            );
        }
    }
    let mut entries = Vec::new();
    let mut previous = None;
    for event in events {
        let i = event["line"].as_u64().unwrap() as usize;
        if previous == Some(i) {
            continue;
        }
        previous = Some(i);
        let line = &lines[i];
        let phrase = &phrases[i];
        let verse = string(&event["verse"]);
        let pos = part.clock.position(&line.start)?;
        let origin = part
            .clock
            .time(Position {
                bar: pos.bar,
                beat: Fraction::default(),
            })?
            .as_f64();
        let mut syllables = vec![];
        let mut text = vec![];
        let mut starts = vec![];
        let mut end = origin;
        let mut staff = 0;
        for s in &line.syllables {
            let (label, word, voice_staff) = lyrics
                .get(&(s.anchor.clone(), verse))
                .ok_or_else(|| format!("missing lyric at {}", s.anchor))?;
            if starts.is_empty() {
                staff = *voice_staff;
            }
            syllables.push(label);
            if let Some(w) = word {
                text.push(phrase["display_spellings"][*w].as_str().unwrap_or(w));
            }
            starts.push(s.quarter - origin);
            end = s.quarter + s.duration;
        }
        let mut bars = vec![];
        for (bar, b) in part.clock.bars().iter().enumerate().skip(pos.bar) {
            let at = Position {
                bar,
                beat: Fraction::default(),
            };
            let q = part.clock.time(at)?.as_f64();
            if q >= end {
                break;
            }
            let metre = part
                .marks
                .iter()
                .map(|m| &m.value)
                .filter(|m| {
                    m.kind == "metre"
                        && (m.staff == 0 || m.staff == staff)
                        && (m.position.bar, m.position.beat) <= (bar, at.beat)
                })
                .max_by_key(|m| (m.position.bar, m.position.beat))
                .map_or("", |m| m.value.as_str());
            bars.push(json!([b.value.label, q - origin, metre]));
        }
        entries.push(json!({"anchor":line.start,"verse":phrase["verse"],"section":if line.mood=="chorus" {"Chorus"}else{"Verse"},
            "text":text.join(" "),"syllables":syllables,"arc":&line.arc[..4],
            "notation":{"beats":end-origin,"bars":bars,"starts":starts}}));
    }
    Ok(entries)
}
