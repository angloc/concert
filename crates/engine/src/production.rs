//! Render a short vocal and lever-harp production on the shared sample clock.
mod harp;
use crate::expression::{self, Line, Map};
use crate::{
    preview::{
        Note, Preview,
        packet::{self, Packet},
        tracks::Clock,
    },
    resolve_score,
    timing::{line_segments, rounded},
};
use concert_voice::{Random, score::read_vocal_part};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
pub struct Production {
    phrases: Vec<Preview>,
    arrangement: String,
    harp_part: String,
    instrument: Instrument,
    #[serde(default)]
    performance: Value,
    #[serde(default)]
    mix: Value,
}
#[derive(Deserialize)]
struct Instrument {
    sympathetic_strings: Vec<i16>,
    tuning_cents: f64,
}

fn voice_id<'a>(abc: &'a str, name: &str) -> Result<&'a str, String> {
    abc.lines()
        .filter_map(|line| line.strip_prefix("V:"))
        .find_map(|line| {
            let (id, attrs) = line.split_once(char::is_whitespace)?;
            (attrs.split_once("name=\"")?.1.split('"').next()? == name).then_some(id)
        })
        .ok_or_else(|| format!("unknown part: {name}"))
}
fn dynamic(mark: &str) -> Option<f64> {
    Some(match mark {
        "ppp" => 0.18,
        "pp" => 0.24,
        "p" => 0.30,
        "mp" => 0.42,
        "mf" => 0.55,
        "f" => 0.72,
        "ff" => 0.88,
        "fff" => 1.,
        _ => return None,
    })
}
fn harp_events(request: &Production, map: &Map) -> Result<Vec<harp::Event>, String> {
    let score = read_vocal_part(
        &request.arrangement,
        voice_id(&request.arrangement, &request.harp_part)?,
    )?;
    let player = &request.performance["players"][&request.harp_part];
    let automatic = !crate::interpretation::complete_phrases(&request.performance);
    let spread = |field: &str, default: f64| {
        player[field]
            .as_f64()
            .unwrap_or(if automatic { default } else { 0. })
    };
    let timing = spread("timing_spread_seconds", 0.006);
    let velocity_spread = spread("velocity_spread", 0.012);
    let mut random = Random::seeded(player["seed"].as_u64().unwrap_or(0) as u32);
    let mut events = Vec::new();
    let mut level = 0.42;
    let mut previous = None;
    let mut rank = 0;
    for note in &score.notes {
        let Some(midi) = note.midi else { continue };
        if previous == Some(note.start) {
            rank += 1;
        } else {
            rank = 0;
            previous = Some(note.start);
        }
        for mark in &note.decorations {
            if let Some(value) = dynamic(mark) {
                level = value;
            }
        }
        let roll = if note.decorations.contains(&"arpeggio") {
            player["roll_spread_seconds"].as_f64().unwrap_or(0.055)
        } else {
            0.
        };
        let time = (map.at(note.start) * 1e12).round() / 1e12
            + player["lay_back_seconds"].as_f64().unwrap_or(0.)
            + f64::from(rank) * roll
            + random.normal() * timing;
        let velocity = (level + random.normal() * velocity_spread).clamp(0.08, 0.95);
        events.push(harp::Event {
            time,
            midi,
            velocity,
            harmonic: note.decorations.contains(&"harmonic"),
            duration: 0.,
        });
    }
    events.sort_by(|a, b| a.time.total_cmp(&b.time));
    for i in 0..events.len() {
        let note = &events[i];
        let m = note.midi;
        let mut d = if note.harmonic {
            6.
        } else if m < 63 {
            5.5
        } else {
            5.
        };
        for other in &events[i + 1..] {
            let x = other.time - note.time;
            if x > d {
                break;
            }
            if x < 0.10 {
                continue;
            }
            if m == other.midi {
                d = x - 0.012;
                break;
            }
            if m <= 50 && other.midi <= 50 {
                d = x + 0.05;
                break;
            }
            if x > 0.28 && (m - other.midi).abs() == 1 {
                d = x + 0.03;
                break;
            }
            if x > 2.2 && (m - other.midi).abs() <= 2 && m < 72 {
                d = x + 0.10;
                break;
            }
        }
        if m >= 51 && !note.harmonic {
            for bass in events.iter().filter(|n| n.midi <= 50) {
                if bass.time > note.time + 0.12
                    && bass.time < note.time + d
                    && matches!((m - bass.midi).rem_euclid(12), 1 | 11)
                {
                    d = bass.time - note.time + 0.06;
                    break;
                }
            }
        }
        events[i].duration = d.max(0.10);
    }
    Ok(events)
}

pub fn render(request: Production) -> Result<[Vec<f64>; 2], String> {
    Session::default().plan(request)?.render()
}

pub struct Plan {
    mix: Packet,
    seats: [f64; 2],
    room: bool,
    pub events: Vec<Vec<crate::timing::Segment>>,
    pub reused: usize,
}

impl Plan {
    pub fn record(&self) -> Result<concert_production::Recording, String> {
        Ok(concert_production::Request::decode(&self.mix.0)?.record(self.seats, self.room)?)
    }

    pub fn render(&self) -> Result<[Vec<f64>; 2], String> {
        Ok(concert_production::Request::decode(&self.mix.0)?
            .render_seated(self.seats, self.room)?)
    }
}

// A phrase consumes random draws from three continuous streams. Reuse is
// safe only at the same position with the same incoming state.
#[derive(Clone, PartialEq)]
struct State {
    timings: Random,
    delays: Random,
    clock: Clock,
}

struct Cached {
    input: Preview,
    expression: Line,
    before: State,
    after: State,
    events: Vec<crate::timing::Segment>,
    packet: Packet,
}

#[derive(Default)]
pub struct Session {
    map: Map,
    phrases: Vec<Cached>,
}

impl Production {
    // A single unedited vocal can cover the entire written part. An editor
    // request with individual lines already carries its own boundaries.
    fn divide_vocal(
        &mut self,
        part: &crate::score::Part,
        expression: &[Line],
    ) -> Result<(), String> {
        let [whole] = self.phrases.as_slice() else {
            return Ok(());
        };
        if whole.sources.end.is_some() || whole.sources.edit.is_some() {
            return Ok(());
        }

        let mut lines: Vec<Preview> = Vec::new();
        for phrase in expression {
            let pos = part.clock.position(&phrase.start)?;
            let at = (pos.bar + 1, pos.beat.as_f64());
            if at < whole.sources.start {
                continue;
            }
            if let Some(previous) = lines.last_mut() {
                previous.sources.end = Some(at);
            } else if at != whole.sources.start {
                return Ok(());
            }
            let mut line = whole.clone();
            line.sources.start = at;
            line.syllable_count = phrase.syllables.len();
            lines.push(line);
        }
        if lines.len() > 1 {
            let total = lines.iter().map(|line| line.syllable_count).sum();
            let mut first = 0;
            for line in &mut lines {
                if let Some(settings) = &mut line.sources.articulation {
                    settings.retain_phrase(first, line.syllable_count, total)?;
                }
                first += line.syllable_count;
            }
            self.phrases = lines;
        }
        Ok(())
    }
}

impl Session {
    pub fn plan(&mut self, mut request: Production) -> Result<Plan, String> {
        let mut seats = [0.; 2];
        for (angle, key) in seats.iter_mut().zip(["voice", "harp"]) {
            if let Some(value) = request.mix["stage_degrees"].get(key) {
                *angle = value
                    .as_f64()
                    .filter(|a| (-90.0..=90.).contains(a))
                    .ok_or("invalid stage angle")?;
            }
        }
        let first = request.phrases.first().ok_or("no vocal phrases")?;
        let score = crate::score::read_abc("vocal.abc", &first.sources.abc)?;
        let part = score
            .parts
            .iter()
            .find(|p| p.name == first.sources.voice)
            .ok_or("unknown vocal part")?;
        for preview in &request.phrases {
            if let Some(shape) = preview
                .sources
                .articulation
                .as_ref()
                .and_then(|a| a.phrase.as_ref())
            {
                let pos = preview.sources.start;
                let start = part
                    .notes
                    .iter()
                    .map(|n| n.value.position)
                    .find(|p| (p.bar + 1, p.beat.as_f64()) == pos)
                    .ok_or("unknown phrase start")?;
                request.performance["_editor_lines"][part.clock.anchor(start)?] =
                    serde_json::json!(shape);
            }
        }
        let clock = crate::structure::lead(&score, part, &request.performance)?;
        if clock["tempo"].as_array().unwrap().len() != 1 {
            return Err("short mixer needs a constant tempo".into());
        }
        let quarter = 60. / clock["tempo"][0]["bpm"].as_f64().unwrap();
        let structure = crate::structure::voice(&part.clock, part, &request.performance)?;
        let lines = expression::resolve(
            part,
            &request.performance,
            structure["phrases"].as_array().unwrap(),
        )?;
        let map = Map::new(quarter, &lines, &clock["sections"], &request.performance)?;
        let duration = map.at(part.clock.duration().as_f64());
        if !(0.1..=16.).contains(&duration) {
            return Err("production exceeds the single-segment mixer".into());
        }
        request.divide_vocal(part, &lines)?;
        if !crate::interpretation::complete_phrases(&request.performance) {
            for phrase in &mut request.phrases {
                phrase.sources.articulation.get_or_insert_default();
            }
        }
        let first = &request.phrases[0];
        let frames = (duration * 44100.).round() as u32;
        let harp = harp::packet(
            &harp_events(&request, &map)?,
            &request.instrument.sympathetic_strings,
            frames,
            first.voice.transpose,
            request.instrument.tuning_cents,
        );
        let mut stem = Packet(b"STEM".to_vec());
        stem.words(&[0, frames, request.phrases.len() as u32, 0]);
        let mut state = State {
            timings: Random::seeded(11),
            delays: Random::seeded(23),
            clock: Clock::new(duration),
        };
        let mut previous = std::mem::take(&mut self.phrases).into_iter();
        let same = self.map == map;
        let mut next = Vec::new();
        let mut events = Vec::new();
        let mut reused = 0;
        for (i, phrase) in request.phrases.iter_mut().enumerate() {
            let line = lines
                .iter()
                .find(|line| {
                    part.clock
                        .position(&line.start)
                        .is_ok_and(|pos| (pos.bar + 1, pos.beat.as_f64()) == phrase.sources.start)
                })
                .ok_or("missing phrase on performance clock")?;
            let cached = if let Some(old) = previous.next().filter(|old| {
                same && old.expression == *line && old.input == *phrase && old.before == state
            }) {
                reused += 1;
                state = old.after.clone();
                old
            } else {
                state.prepare(phrase, i, &map, line, &request.performance)?
            };
            events.push(cached.events.clone());
            stem.words(&[
                cached.packet.0.len() as u32,
                phrase.voice.profile["mic"].as_u64().unwrap_or(0) as u32,
            ]);
            stem.0.extend_from_slice(&cached.packet.0);
            next.push(cached);
        }
        let mut mix = Packet(b"CP01".to_vec());
        mix.words(&[frames, stem.0.len() as u32, harp.0.len() as u32]);
        mix.words(&Random::seed_state(1));
        mix.0.extend(include_bytes!("../model/master.bin"));
        mix.0.extend(stem.0);
        mix.0.extend(harp.0);
        self.phrases = next;
        self.map = map;
        Ok(Plan {
            seats,
            room: request.mix["room"].as_bool().unwrap_or(true),
            mix,
            events,
            reused,
        })
    }
}

impl State {
    fn prepare(
        &mut self,
        phrase: &mut Preview,
        i: usize,
        map: &Map,
        line: &Line,
        performance: &Value,
    ) -> Result<Cached, String> {
        let input = phrase.clone();
        let before = self.clone();
        let State {
            timings,
            delays,
            clock,
        } = self;
        let score = read_vocal_part(
            &phrase.sources.abc,
            voice_id(&phrase.sources.abc, &phrase.sources.voice)?,
        )?;
        phrase.voice.arc.copy_from_slice(&line.arc[..4]);
        let mut syllables = resolve_score(&phrase.sources, &score)?;
        if syllables.len() != line.syllables.len() {
            return Err("phrase differs from written assignments".into());
        }
        let start = syllables[0].notes[0].start;
        let origin = start - phrase.sources.start.1;
        let written_beats: Vec<_> = syllables
            .iter()
            .map(|s| s.notes[0].start - origin)
            .collect();
        for s in &mut syllables {
            for n in &mut s.notes {
                let at = map.at(n.start);
                n.duration = rounded(map.at(n.start + n.duration) - at);
                n.start = rounded(at);
            }
        }
        for j in 1..syllables.len() {
            let draw = (0.004 + delays.normal() * 0.016).clamp(-0.03, 0.035);
            let d = line.syllables[j]
                .late_seconds
                .unwrap_or(draw)
                .min(syllables[j].notes[0].duration * 0.45);
            if syllables[j - 1].notes.last().unwrap().duration + d <= 0. {
                return Err("delay reverses note order".into());
            }
            syllables[j].notes[0].start += d;
            syllables[j].notes[0].duration -= d;
            syllables[j - 1].notes.last_mut().unwrap().duration += d;
        }
        if let Some(edit) = &phrase.sources.edit {
            if edit.syllables.len() != syllables.len() {
                return Err("wrong syllable count in production edit".into());
            }
            let mut performed: Vec<_> = syllables.iter().map(|s| s.notes[0].start).collect();
            let mut target = Vec::with_capacity(performed.len() + 1);
            for (index, onset) in edit.syllables.iter().enumerate() {
                if !onset.beat.is_finite() || onset.beat < 0. {
                    return Err("invalid production onset".into());
                }
                target.push(if onset.beat == written_beats[index] {
                    performed[index]
                } else {
                    rounded(map.at(origin + onset.beat))
                });
            }
            let last = syllables.last().unwrap().notes.last().unwrap();
            let end = last.start + last.duration;
            performed.push(end);
            target.push(end);
            crate::timing::warp_spans(&mut syllables, &performed, &target, 0.)?;
        }
        let mut notes = Vec::new();
        for (index, s) in syllables.iter().enumerate() {
            let setting = &line.syllables[index];
            let level = phrase
                .sources
                .edit
                .as_ref()
                .and_then(|e| e.syllables[index].level.as_deref())
                .and_then(expression::level)
                .or(setting.level);
            notes.push(Note::sung(s, setting.charge, level));
        }
        let segments = line_segments(&syllables, 1., timings, true)?;
        // Advance the mix's random streams with the written assignments above.
        // A local contraction must not move the next phrase.
        let performed;
        let mut written = None;
        let (segments, expression) = if !phrase.guide.is_empty()
            || phrase
                .sources
                .articulation
                .as_ref()
                .is_some_and(|a| a.has_delivery())
        {
            phrase.syllable_count = line.syllables.len();
            performed = crate::preview::performed::mix_phrase(phrase, performance, line)?;
            phrase.voice.transpose = 0.;
            if phrase
                .sources
                .articulation
                .as_ref()
                .is_some_and(|a| !a.mappings.is_empty())
            {
                written = Some(notes);
            }
            notes = performed.notes;
            (performed.segments, &performed.expression)
        } else {
            (segments, line)
        };
        let tracks = if let Some(source) = written {
            clock.mapped_controls(&phrase.voice, &source, &notes, &segments, expression)
        } else {
            clock.controls(&phrase.voice, &notes, &segments, Some(expression))
        }?;
        let packet = packet::phrase(
            &phrase.voice,
            &segments,
            &notes,
            &tracks,
            i,
            &expression.persona,
        )?;
        Ok(Cached {
            expression: line.clone(),
            input,
            before,
            after: self.clone(),
            events: segments,
            packet,
        })
    }
}
