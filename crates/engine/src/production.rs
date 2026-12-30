//! Render a vocal and instrumental production on the shared sample clock.
mod footfalls;
mod player;
mod plucked;
use crate::expression::{self, Line, Map};
use crate::performance::Timeline;
use crate::{
    preview::{
        Note, Preview,
        packet::{self, Packet},
        tracks::Clock,
    },
    resolve_score,
    timing::{line_segments, rounded},
};
use concert_production::{Direction, smooth};
pub use concert_production::{
    Recording, Stage, Track, TrackKind, backing_position, mono_wav, wav_pcm,
};
use concert_voice::{Random, score::read_vocal_part};
use plucked::{Family, Instrument};
use serde::Deserialize;
use serde_json::Value;

const MASTER: &[u8] = include_bytes!("../model/master.bin");
const MASTER_SEED: u32 = 1;
const MAX_SECONDS: f64 = concert_production::MAX_SECONDS as f64;
const SR: f64 = 44100.;
const CONTROL_BLOCK: u32 = 100;
const CONTROL_RATE: f64 = SR / CONTROL_BLOCK as f64;

/// Round cast timing once to the shared PCM clock.
pub fn offset_frames(ms: Option<f64>) -> i32 {
    (ms.unwrap_or_default() * SR / 1000.).round() as i32
}

fn midi_hz(pitch: f64) -> f64 {
    440. * 2f64.powf((pitch - 69.) / 12.)
}

fn interp(table: &[(f64, f64)], at: f64) -> f64 {
    if at <= table[0].0 {
        return table[0].1;
    }
    for pair in table.windows(2) {
        let [(a, x), (b, y)] = [pair[0], pair[1]];
        if at <= b {
            return x + (y - x) * (at - a) / (b - a);
        }
    }
    table.last().unwrap().1
}

fn envelope([a, b, c]: [f64; 3], u: f64) -> f64 {
    if u < 0.5 {
        a + (b - a) * smooth(2. * u)
    } else {
        b + (c - b) * smooth(2. * u - 1.)
    }
}

fn equalise(p: &mut Packet, [hz, q, db]: [f64; 3], shelf: bool) {
    let w = std::f64::consts::TAU * hz / SR;
    let c = w.cos();
    let alpha = w.sin() / (2. * q);
    let a = 10f64.powf(db / 40.);
    let [b0, b1, b2, a0, a1, a2] = if shelf {
        let (m, n, s) = (a - 1., a + 1., 2. * a.sqrt() * alpha);
        [
            a * (n - m * c + s),
            2. * a * (m - n * c),
            a * (n - m * c - s),
            n + m * c + s,
            -2. * (m + n * c),
            n + m * c - s,
        ]
    } else {
        [
            1. + alpha * a,
            -2. * c,
            1. - alpha * a,
            1. + alpha / a,
            -2. * c,
            1. - alpha / a,
        ]
    };
    p.numbers(&[b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0]);
}

/// Sign selects high-pass (-1), band-pass (0) or low-pass (1).
fn filter(p: &mut Packet, [hz, q]: [f64; 2], sign: f64) -> Result<(), String> {
    if hz <= 0. || hz >= SR / 2. || q <= 0. {
        return Err("invalid body filter".into());
    }
    let w = std::f64::consts::TAU * hz / SR;
    let alpha = w.sin() / (2. * q);
    let a = 1. + alpha;
    let [b0, b1, b2] = if sign == 0. {
        [alpha / a, 0., -alpha / a]
    } else {
        let b = (1. - sign * w.cos()) / 2. / a;
        [b, 2. * sign * b, b]
    };
    p.numbers(&[b0, b1, b2, -2. * w.cos() / a, (1. - alpha) / a]);
    Ok(())
}

#[derive(Deserialize)]
pub struct Production {
    phrases: Vec<Preview>,
    arrangement: String,
    lead_offset_ms: Option<f64>,
    lead_level_lufs: Option<f64>,
    #[serde(flatten)]
    first_player: PlayerPart,
    #[serde(default)]
    additional_players: Vec<PlayerPart>,
    #[serde(default)]
    performance: Value,
    band_performance: Option<Value>,
    #[serde(default)]
    mix: Value,
}
#[derive(Deserialize)]
struct PlayerPart {
    #[serde(alias = "harp_part")]
    instrument_part: String,
    variation: Option<crate::variation::Variation>,
    instrument: Instrument,
    stem: Option<String>,
    offset_ms: Option<f64>,
    level_lufs: Option<f64>,
    windows: Option<Vec<[f64; 2]>>,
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
pub fn render(request: Production) -> Result<[Vec<f64>; 2], String> {
    Session::default().plan(request)?.render()
}

pub fn frame_count(duration: f64) -> usize {
    (duration * SR).round() as usize
}

pub fn seat(mix: &Value, key: &str, group: &str) -> Result<f64, String> {
    let angles = &mix["stage_degrees"];
    match angles.get(key).or_else(|| angles.get(group)) {
        Some(value) => value
            .as_f64()
            .filter(|a| (-90.0..=90.).contains(a))
            .ok_or_else(|| "invalid stage angle".into()),
        None => Ok(0.),
    }
}

fn configure(
    mixer: &mut concert_production::Request,
    mix: &Value,
    cues: &Value,
) -> Result<bool, String> {
    let number = |settings: &Value, key: &str| match settings.get(key) {
        None => Ok(0.),
        Some(v) => v
            .as_f64()
            .ok_or_else(|| format!("mix.{key} must be a number")),
    };
    mixer.set_trims(number(mix, "band_db")?, number(mix, "wet_db")?)?;
    // The lead's performed clock already resolves words, sections and score positions.
    let seconds = |name: &Value| {
        name.as_str()
            .and_then(|key| cues.get(key))
            .and_then(Value::as_f64)
            .map(rounded)
            .ok_or_else(|| format!("missing performed mix cue {name}"))
    };
    if let Some(change) = mix.get("room_change") {
        mixer.room_change = Some(seconds(&change["cue"])? + number(change, "offset_seconds")?);
    }
    if let Some(fade) = mix.get("fade") {
        let Some([a, b]) = fade.as_array().map(Vec::as_slice) else {
            return Err("mix.fade requires two cues".into());
        };
        let start = seconds(a)?;
        let end = seconds(b)?;
        let frames = [start, end].map(|s| (s * SR) as usize);
        if start < 0. || frames[0] >= frames[1] || frames[0] >= mixer.frames() {
            return Err("mix.fade must start in the take and end later".into());
        }
        mixer.fade = Some(frames);
    }
    match mix.get("room") {
        None => Ok(true),
        Some(v) => v
            .as_bool()
            .ok_or_else(|| "mix.room must be true or false".into()),
    }
}

pub fn remix(
    frames: usize,
    voice: Vec<u8>,
    tracks: Vec<Track>,
    mix: &Value,
    cues: &Value,
    level: Option<f64>,
) -> Result<Recording, String> {
    let mut mixer = concert_production::Request::for_remix(MASTER, MASTER_SEED, frames, level)?;
    let room = configure(&mut mixer, mix, cues)?;
    Ok(mixer.remix(voice, tracks, seat(mix, "voice", "voice")?, room)?)
}

#[derive(Default)]
pub struct RenderOptions {
    pub strict: bool,
    pub film: Option<Vec<[f64; 2]>>,
}

pub struct Plan {
    strict: bool,
    mix: concert_production::Request,
    voice_angle: f64,
    room: bool,
    pub events: Vec<Vec<crate::timing::Segment>>,
    pub reused: usize,
}

impl Plan {
    /// Backing parts already have pitches, diction and timing on the checked lead clock.
    pub fn add_backing(
        &mut self,
        singer: &crate::audition::VocalPlan,
        profile: Value,
        compiled: Vec<u8>,
        angle: f64,
        level: f64,
    ) -> Result<(), String> {
        let frames = self.mix.frames();
        let mut clock = Clock::new(frames as f64 / SR);
        let mut stem = Packet::stem(frames as u32, singer.phrases.len(), 0);
        let mut voice = crate::preview::Voice {
            profile,
            compiled,
            transpose: 0.,
            arc: [0.; 4],
        };
        for (&index, phrase) in &singer.phrases {
            let line = &phrase.expression;
            voice.arc.copy_from_slice(&line.arc[..4]);
            let controls = clock.controls(&voice, &phrase.notes, &phrase.segments, Some(line))?;
            let packet = packet::phrase(
                &voice,
                &phrase.segments,
                &phrase.notes,
                &controls,
                index,
                &line.persona,
                self.strict,
            )?;
            stem.push_phrase(&packet, &voice);
        }
        Ok(self
            .mix
            .add_backing(stem.0, angle, level, singer.windows.clone())?)
    }

    pub fn record(&self) -> Result<Recording, String> {
        Ok(self.mix.record(self.voice_angle, self.room)?)
    }

    pub fn render(&self) -> Result<[Vec<f64>; 2], String> {
        Ok(self.mix.render_seated(self.voice_angle, self.room)?)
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
    timeline: Timeline,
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
    pub fn plan(&mut self, request: Production) -> Result<Plan, String> {
        self.plan_cast(request, None, &Value::Null, &mut RenderOptions::default())
    }
    pub fn plan_cast(
        &mut self,
        mut request: Production,
        lead: Option<&crate::audition::VocalPlan>,
        cues: &Value,
        options: &mut RenderOptions,
    ) -> Result<Plan, String> {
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
            return Err("production mixer needs a constant tempo".into());
        }
        let structure = crate::structure::voice(&part.clock, part, &request.performance)?;
        let lines = expression::resolve(
            part,
            &request.performance,
            structure["phrases"].as_array().unwrap(),
        )?;
        let timeline = Timeline::new(&clock, &lines, &request.performance)?;
        let duration = timeline.at(part.clock.duration().as_f64(), true);
        if !(0.1..=MAX_SECONDS).contains(&duration) {
            return Err(format!(
                "production duration must be 0.1 to {MAX_SECONDS} seconds"
            ));
        }
        request.divide_vocal(part, &lines)?;
        if !crate::interpretation::complete_phrases(&request.performance) {
            for phrase in &mut request.phrases {
                phrase.sources.articulation.get_or_insert_default();
            }
        }
        let first = &request.phrases[0];
        let frames = frame_count(duration) as u32;
        let voice_angle = seat(&request.mix, "voice", "voice")?;
        let mut arrangement = crate::score::read_abc("arrangement.abc", &request.arrangement)?;
        for part in &mut arrangement.parts {
            player::fold_ties(part)?;
        }
        let band_performance = request
            .band_performance
            .as_ref()
            .unwrap_or(&request.performance);
        let prepare = |player: &PlayerPart| -> Result<_, String> {
            let family = match player.instrument.family {
                Family::Bodhran { .. } => "bodhran",
                Family::Whistle => "whistle",
                Family::Pipes { .. } => "other",
                Family::Guitar { .. } => "guitar",
                Family::Bowed(_) => "strings",
                Family::Harp { .. } => "harp",
            };
            let angle = seat(
                &request.mix,
                player.stem.as_deref().unwrap_or(family),
                family,
            )?;
            let packet = player::packet(
                player,
                &arrangement,
                band_performance,
                &timeline.map,
                frames,
                first.voice.transpose,
            )?;
            Ok((packet, angle))
        };
        let (band, angle) = prepare(&request.first_player)?;
        let others = request
            .additional_players
            .iter()
            .map(prepare)
            .collect::<Result<Vec<_>, _>>()?;
        let selection = lead.filter(|p| p.windows.is_some());
        let count = selection.map_or(request.phrases.len(), |p| p.phrases.len());
        let offset = offset_frames(request.lead_offset_ms);
        let mut stem = Packet::stem(frames, count, offset);
        let mut state = State {
            timings: Random::seeded(11),
            delays: Random::seeded(23),
            clock: Clock::new(duration),
        };
        let mut previous = std::mem::take(&mut self.phrases).into_iter();
        let same = !options.strict && options.film.is_none() && self.timeline == timeline;
        let mut next = Vec::new();
        let mut events = Vec::new();
        let mut reused = 0;
        for (i, phrase) in request.phrases.iter_mut().enumerate() {
            if selection.is_some_and(|p| !p.phrases.contains_key(&i)) {
                continue;
            }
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
                state.prepare(phrase, i, &timeline, line, &request.performance, options)?
            };
            events.push(cached.events.clone());
            stem.push_phrase(&cached.packet, &phrase.voice);
            next.push(cached);
        }
        let mut mix = Packet(b"CP01".to_vec());
        mix.words(&[frames, stem.0.len() as u32, band.0.len() as u32]);
        mix.words(&Random::seed_state(MASTER_SEED));
        mix.0.extend(MASTER);
        mix.0.extend(stem.0);
        mix.0.extend(band.0);
        let mut mix = concert_production::Request::decode_seated(&mix.0, angle)?;
        let room = configure(&mut mix, &request.mix, cues)?;
        for (packet, angle) in others {
            mix.add_player(&packet.0, angle)?;
        }
        mix.lead = Direction::new(
            offset,
            request.lead_level_lufs,
            selection.and_then(|p| p.windows.as_deref()),
        );
        for (i, player) in std::iter::once(&request.first_player)
            .chain(&request.additional_players)
            .enumerate()
        {
            mix.direct_player(
                i,
                Direction::new(
                    offset_frames(player.offset_ms),
                    player.level_lufs,
                    player.windows.as_deref(),
                ),
            )?;
        }
        if let Some(steps) = band_performance.get("footfalls")
            && let Some(packet) = footfalls::packet(steps, &timeline.map, frames)?
        {
            mix.add_player(&packet.0, seat(&request.mix, "other", "other")?)?;
        }
        self.phrases = next;
        self.timeline = timeline;
        Ok(Plan {
            strict: options.strict,
            voice_angle,
            room,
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
        timeline: &Timeline,
        line: &Line,
        performance: &Value,
        options: &mut RenderOptions,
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
                let at = timeline.at(n.start, true);
                n.duration = rounded(timeline.at(n.start + n.duration, false) - at);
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
                    rounded(timeline.at(origin + onset.beat, true))
                });
            }
            let last = syllables.last().unwrap().notes.last().unwrap();
            let end = last.start + last.duration;
            performed.push(end);
            target.push(end);
            crate::timing::warp_spans(&mut syllables, &performed, &target, 0.)?;
        }
        if let Some(variation) = phrase.variation {
            variation.sing(i, &mut syllables, None);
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
        // Retain just the lead pitch and level for film synchronisation.
        if let Some(rows) = &mut options.film {
            rows.resize(tracks.len(), [0., -60.]);
            for (row, [pitch, db, _, _]) in rows.iter_mut().zip(&tracks) {
                if *pitch > 0. {
                    *row = [*pitch, *db];
                }
            }
        }
        let packet = packet::phrase(
            &phrase.voice,
            &segments,
            &notes,
            &tracks,
            i,
            &expression.persona,
            options.strict,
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
