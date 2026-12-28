//! Apply player directions to written attacks before synthesis.
mod bodhran;
mod pipes;
mod whistle;
use super::{
    Family, MAX_SECONDS, Map, Packet, PlayerPart,
    plucked::{self, Event, Stroke},
};
use crate::{
    expression::quarters,
    score::{Link, Mark, Part, Pitch, Position},
};
use concert_voice::Random;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Default, Deserialize)]
#[serde(default)]
struct Player {
    seed: Option<u32>,
    seat: Option<String>,
    gain: Option<f64>,
    players: Option<usize>,
    phrases: BTreeMap<String, Phrase>,
    lay_back_seconds: f64,
    timing_spread_seconds: Option<f64>,
    velocity_spread: Option<f64>,
    roll_spread_seconds: Option<f64>,
    strum_spread_seconds: Option<f64>,
    roll_centre: f64,
    damp_pitch_classes: Vec<i16>,
    ring_seconds: Option<f64>,
    overrides: BTreeMap<String, Value>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Edge {
    offset_quarters: Value,
    offset_seconds: f64,
}

// Compare both edges at the same precision as authored attack offsets.
fn seconds(t: f64) -> f64 {
    (t * 1e12).round() / 1e12
}
fn active(windows: Option<&[[f64; 2]]>, time: f64) -> bool {
    windows.is_none_or(|spans| {
        let t = seconds(time);
        spans
            .iter()
            .any(|&[start, end]| seconds(start) <= t && t < seconds(end))
    })
}
#[test]
fn attacks_at_fractional_section_boundaries() {
    let spans = [[4. / 3., 8. / 3.]];
    assert!(active(Some(&spans), seconds(4. / 3.)));
    assert!(!active(Some(&spans), seconds(8. / 3.)));
    assert!(!active(Some(&spans), 4. / 3. - 1e-6));
}
impl Edge {
    fn at(&self, map: &Map, beat: f64) -> Result<f64, String> {
        let offset = if self.offset_quarters.is_null() {
            0.
        } else {
            quarters(&self.offset_quarters)?.ok_or("invalid offset_quarters")?
        };
        Ok(seconds(map.at(beat + offset)) + self.offset_seconds)
    }
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Direction {
    start: Edge,
    end: Option<Edge>,
    ring_seconds: Option<f64>,
    velocity: Option<f64>,
    final_velocity: Option<f64>,
    kind: Option<String>,
    order: Option<usize>,
    controls: Option<Value>,
    duration_precision: Option<u8>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Phrase {
    players: Option<usize>,
    gain: Option<f64>,
    order: Option<u32>,
}

#[derive(Default, Deserialize, Clone, Copy)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Controls {
    #[serde(rename = "dyn")]
    pub dynamics: Option<[f64; 3]>,
    pub att: Option<f64>,
    pub rel: Option<f64>,
    pub port: Option<f64>,
    pub vib: Option<f64>,
    slur: Option<bool>,
    open_string: Option<bool>,
    pizzicato: Option<bool>,
    bow: Option<i8>,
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
pub(super) fn fold_ties(part: &mut crate::score::Part) -> Result<(), String> {
    // Fold ABC ties before applying strum delays and damping. Only the
    // attack consumes a pick and advances the player's random stream.
    let mut ties = BTreeMap::new();
    for located in part.notes.iter_mut().rev() {
        let note = &mut located.value;
        if let (Pitch::Pitched { midi, .. }, Some(link)) = (&note.pitch, note.tie) {
            if link != Link::Stop {
                note.duration = note
                    .duration
                    .add_checked(ties.remove(midi).ok_or("missing tie end")?)?;
            }
            if link != Link::Start {
                ties.insert(*midi, note.duration);
            }
        }
    }
    Ok(())
}

pub(super) struct Playing {
    pub notes: Vec<Event>,
    pub seed: u32,
    pub pan: f64,
    pub gain: f64,
    pub section: bool,
}

fn marks(part: &Part, pos: Position) -> impl Iterator<Item = &Mark> {
    part.marks
        .iter()
        .map(|m| &m.value)
        .filter(move |m| m.position == pos)
}

#[derive(Default)]
struct Passage {
    settings: Phrase,
    strings: Vec<Attack>,
    wind: Vec<whistle::Note>,
}

pub(super) fn packet(
    request: &PlayerPart,
    score: &crate::score::Score,
    performance: &Value,
    map: &Map,
    frames: u32,
    shift: f64,
) -> Result<Packet, String> {
    let part = score
        .parts
        .iter()
        .find(|p| {
            p.name == request.instrument_part
                || (p.name.is_empty() && p.id == request.instrument_part)
        })
        .ok_or("unknown instrumental part")?;
    let guitar = matches!(request.instrument.family, Family::Guitar { .. });
    let bowed = matches!(request.instrument.family, Family::Bowed(_));
    let mut player: Player = match performance["players"].get(&request.instrument_part) {
        Some(data) => serde_json::from_value(data.clone())
            .map_err(|e| format!("players.{}: {e}", request.instrument_part))?,
        None => Player::default(),
    };
    if let Family::Bodhran { resonance_hz } = request.instrument.family {
        return bodhran::packet(part, map, &player, frames, resonance_hz, request);
    }
    let mut drones = match &request.instrument.family {
        Family::Pipes { voices } => Some(pipes::Drones::new(
            voices,
            frames,
            shift,
            player.seed.unwrap_or_default(),
            map,
        )?),
        _ => None,
    };
    let whistle = matches!(request.instrument.family, Family::Whistle);
    let sustained = bowed || whistle;
    let automatic = !sustained && !guitar && !crate::interpretation::complete_phrases(performance);
    let mut phrases = vec![Passage::default()];
    let variation = request.variation.unwrap_or_default();
    let mut previous = f64::NEG_INFINITY;
    let mut level = 0.42;
    let mut pizz = false;
    let mut slur_end = None;
    for chord in part
        .notes
        .chunk_by(|a, b| a.value.position == b.value.position)
    {
        let pos = chord[0].value.position;
        let mut pitches = Vec::new();
        let mut roll = 0.;
        let mut up = false;
        let mut stroke = Stroke {
            slur: slur_end.is_some_and(|end| (pos.bar, pos.beat) <= end),
            ..Stroke::default()
        };
        let mut damped = false;
        let mut harmonic = false;
        for mark in marks(part, pos) {
            match mark.kind.as_str() {
                "dynamic" => level = dynamic(&mark.value).unwrap_or(level),
                "arpeggio" => {
                    roll = if guitar {
                        player.strum_spread_seconds.unwrap_or(0.018)
                    } else {
                        player.roll_spread_seconds.unwrap_or(0.055)
                    }
                }
                "text" if bowed => match mark
                    .value
                    .trim()
                    .trim_end_matches('.')
                    .to_ascii_lowercase()
                    .as_str()
                {
                    "pizz" => pizz = true,
                    "arco" => pizz = false,
                    _ => {}
                },
                "open" => stroke.open = true,
                "slur" => slur_end = mark.end.map(|p| (p.bar, p.beat)),
                "downbow" => stroke.direction = -1.,
                "upbow" => {
                    up = true;
                    stroke.direction = 1.;
                }
                "staccato" => damped = true,
                "harmonic" => harmonic = true,
                _ => {}
            }
        }
        let beat = part.clock.time(pos)?.as_f64();
        let anchor = part.clock.anchor(pos)?;
        for note in chord {
            if matches!(note.value.tie, Some(Link::Continue | Link::Stop)) {
                continue;
            }
            match &note.value.pitch {
                Pitch::Rest => continue,
                Pitch::Pitched { midi, .. } if midi.as_f64().fract() == 0. => {
                    pitches.push((midi.as_f64() as i16, note.value.duration.as_f64()))
                }
                _ => return Err("pitched players need semitone pitches".into()),
            }
        }
        stroke.short = damped;
        if bowed && !pizz && pitches.len() > 1 {
            return Err(format!("{anchor}: use one arco line per player"));
        }
        if whistle && pitches.len() > 1 {
            return Err(format!("{anchor}: use one whistle line per player"));
        }
        if pitches.is_empty() {
            continue;
        }
        if sustained && let Some(settings) = player.phrases.remove(&anchor) {
            let previous = phrases.last().unwrap();
            if !previous.strings.is_empty() || !previous.wind.is_empty() {
                phrases.push(Passage::default());
            }
            phrases.last_mut().unwrap().settings = settings;
        }
        // All strings of a chord share one displacement before the roll.
        // Resolve it on written anchors so section filters cannot reseed it.
        let displacement = if variation.has_timing() {
            let at = map.at(beat);
            let shortest = pitches
                .iter()
                .map(|(_, d)| map.at(beat + d) - at)
                .fold(at - previous, f64::min);
            previous = at;
            variation.timing(&anchor, shortest)
        } else {
            0.
        };
        let passage = phrases.last_mut().unwrap();
        if guitar {
            pitches.sort_by_key(|&(pitch, _)| if up { -pitch } else { pitch });
        }
        let centre = if guitar {
            0.
        } else {
            pitches.len().saturating_sub(1) as f64 * player.roll_centre
        };
        for (rank, (midi, beats)) in pitches.iter().copied().enumerate() {
            let key = format!("{anchor}:{midi}");
            let spec: Direction = match player.overrides.remove(&key) {
                Some(data) => serde_json::from_value(data).map_err(|e| format!("{key}: {e}"))?,
                None => Direction::default(),
            };
            let delay = (rank as f64 - centre) * roll;
            let start = spec
                .start
                .at(map, beat)
                .map_err(|e| format!("{key}.start: {e}"))?;
            if !active(request.windows.as_deref(), start) {
                if drones.is_some() {
                    break;
                }
                continue;
            }
            let end = match spec.end.as_ref() {
                Some(edge) => edge
                    .at(map, beat + beats)
                    .map_err(|e| format!("{key}.end: {e}"))?,
                None if drones.is_some() => Edge::default().at(map, beat + beats)?,
                None => map.at(beat + beats),
            };
            let detune = variation.pitch(&key) / 100.;
            if let Some(drone) = &mut drones {
                // The first written note controls the entire chord, even
                // when the profile assigns reeds in a different order.
                drone
                    .chord(
                        &pitches,
                        beat,
                        [start, end],
                        level,
                        spec.controls,
                        [displacement, detune],
                    )
                    .map_err(|e| format!("{key}: {e}"))?;
                break;
            }
            if whistle {
                let note = whistle::Note::new(
                    start + displacement,
                    end + displacement,
                    f64::from(midi) + detune,
                    level,
                    stroke.slur,
                    spec,
                )
                .map_err(|e| format!("{key}: {e}"))?;
                passage.wind.push(note);
                continue;
            }
            let pending = &mut passage.strings;
            let duration = if let Some(ring) = spec.ring_seconds.or(player.ring_seconds) {
                if !(0.0..=16.).contains(&ring) || ring == 0. {
                    return Err(format!("{key}: invalid ring_seconds"));
                }
                ring
            } else if bowed || guitar || spec.end.is_some() {
                if end <= start {
                    return Err(format!("{key}: end must follow start"));
                }
                let factor = match (damped, bowed) {
                    (false, _) => 1.,
                    (true, true) => 0.5,
                    (true, false) => 0.4,
                };
                let length = (end - start) * factor - delay;
                if !length.is_finite()
                    || (start < 0. || spec.end.is_some() || delay < 0.) && length > MAX_SECONDS
                {
                    return Err(format!("{key}: invalid playing duration"));
                }
                length.max(0.02)
            } else {
                0.
            };
            let harmonic = match spec.kind.as_deref() {
                None => harmonic,
                Some("harm") => true,
                Some("pluck") => false,
                _ => return Err(format!("{key}: invalid kind")),
            };
            let mut stroke = stroke;
            if let Some(data) = spec.controls {
                let c: Controls =
                    serde_json::from_value(data).map_err(|e| format!("{key}: {e}"))?;
                if !bowed
                    || c.att.is_some_and(|v| v <= 0.)
                    || c.rel.is_some_and(|v| v <= 0.)
                    || c.port.is_some_and(|v| v < 0.)
                    || c.vib.is_some_and(|v| v < 0.)
                    || c.dynamics.is_some_and(|d| d.iter().any(|v| *v < 0.))
                    || c.bow.is_some_and(|v| !matches!(v, -1 | 1))
                {
                    return Err(format!("{key}: invalid bow controls"));
                }
                stroke.slur = c.slur.unwrap_or(stroke.slur);
                stroke.open = c.open_string.unwrap_or(stroke.open);
                if let Some(sign) = c.bow {
                    stroke.direction = f64::from(sign);
                }
                stroke.controls = c;
            }
            let pluck = stroke.controls.pizzicato.unwrap_or(pizz) || spec.kind.is_some();
            let event = Event {
                stroke: (bowed && !pluck).then_some(stroke),
                time: start + player.lay_back_seconds + delay,
                displacement,
                detune,
                midi,
                velocity: spec
                    .velocity
                    .or_else(|| stroke.controls.dynamics.map(|d| d[1]))
                    .unwrap_or(level),
                harmonic,
                duration,
            };
            pending.push((
                spec.order.unwrap_or(pending.len()),
                event,
                spec.final_velocity,
            ));
        }
    }
    if let Some(key) = player.overrides.keys().next() {
        return Err(format!(
            "{}: override without written attack {key}",
            request.instrument_part
        ));
    }
    if sustained && let Some(anchor) = player.phrases.keys().next() {
        return Err(format!("phrase without written attack {anchor}"));
    }
    if let Some(drone) = drones {
        return Ok(drone.packet);
    }
    if whistle {
        return whistle::packet(
            phrases,
            frames,
            shift + request.instrument.tuning_cents / 100.,
        );
    }
    let playing = perform(phrases, player, request, automatic)?;
    plucked::packet(playing, &request.instrument, frames, shift)
}

type Attack = (usize, Event, Option<f64>);

fn perform(
    phrases: Vec<Passage>,
    player: Player,
    request: &PlayerPart,
    automatic: bool,
) -> Result<Vec<Playing>, String> {
    let guitar = matches!(request.instrument.family, Family::Guitar { .. });
    let bowed = matches!(request.instrument.family, Family::Bowed(_));
    let pan = match player.seat.as_deref().filter(|_| bowed) {
        None => 0.,
        Some("B") => 0.42,
        Some("T") => 0.16,
        Some("A") => -0.20,
        Some("S") => -0.46,
        _ => return Err("invalid bowed player seat".into()),
    };
    let mut parts = Vec::new();
    for (index, passage) in phrases.into_iter().enumerate() {
        let Passage {
            settings: phrase,
            strings: mut pending,
            ..
        } = passage;
        pending.sort_by_key(|p| p.0);
        let count = if bowed {
            phrase.players.or(player.players).unwrap_or(1)
        } else {
            1
        };
        if !(1..=16).contains(&count) {
            return Err("bowed players must be between 1 and 16".into());
        }
        let gain = phrase.gain.or(player.gain).unwrap_or(1.);
        if bowed && gain < 0. {
            return Err("invalid bowed player gain".into());
        }
        let order = phrase.order.unwrap_or(index as u32);
        let section = count > 1;
        let spread = player.timing_spread_seconds.unwrap_or(if section {
            0.012
        } else if automatic {
            0.006
        } else {
            0.
        });
        let velocity_spread = player
            .velocity_spread
            .unwrap_or(if automatic { 0.012 } else { 0. });
        for desk in 0..count {
            // Keep each stream local to one musician and one phrase. A change
            // in section size must never consume the next phrase's draws.
            let offset = order.wrapping_mul(37).wrapping_add(7 * desk as u32);
            let seed = player.seed.unwrap_or(1000).wrapping_add(offset);
            let mut random = Random::seeded(if section {
                seed
            } else {
                player.seed.unwrap_or_default().wrapping_add(offset)
            });
            let mut notes = Vec::with_capacity(pending.len());
            let mut timing = Vec::new();
            for &(_, mut event, final_velocity) in &pending {
                let shift = random.normal() * spread + event.displacement;
                let velocity = if guitar && velocity_spread == 0. {
                    event.velocity
                } else {
                    event.velocity + random.normal() * velocity_spread
                };
                event.velocity = final_velocity
                    .unwrap_or(velocity)
                    .clamp(0.08, if guitar { 1. } else { 0.95 });
                if section || (bowed && request.variation.is_some_and(|v| v.has_timing())) {
                    let release = if section {
                        random.normal() * spread * 1.5
                    } else {
                        0.
                    };
                    timing.push((event, shift, release));
                    continue;
                }
                event.time += shift;
                notes.push(event);
            }
            if !timing.is_empty() {
                section_timing(&mut timing, &mut notes);
            } else if bowed {
                notes.sort_by(|a, b| a.time.total_cmp(&b.time));
            } else if !guitar {
                damp_harp(&mut notes, request, &player);
            }
            let seat = pan + (desk as f64 - (count - 1) as f64 * 0.5) * 0.13;
            parts.push(Playing {
                notes,
                seed,
                section,
                pan: seat.clamp(-1., 1.),
                gain: gain
                    * match count {
                        1 => 1.,
                        2 => 0.8,
                        _ => 0.66,
                    },
            });
        }
    }
    Ok(parts)
}

// Keep attacks in order even in fast passages. A shared bow changes pitch
// at the next performed onset, regardless of the two independent offsets.
fn section_timing(timing: &mut [(Event, f64, f64)], notes: &mut Vec<Event>) {
    timing.sort_by(|a, b| a.0.time.total_cmp(&b.0.time));
    for (i, &(mut event, shift, release)) in timing.iter().enumerate() {
        let before = if i == 0 {
            f64::INFINITY
        } else {
            event.time - timing[i - 1].0.time
        };
        let after = timing
            .get(i + 1)
            .map_or(f64::INFINITY, |n| n.0.time - event.time);
        let limit = 0.45 * before.min(after);
        event.time += shift.clamp(-limit, limit);
        event.duration = (event.duration + release).max(0.02);
        if let Some(prev) = notes.last_mut()
            && prev.stroke.is_some()
        {
            let gap = event.time - prev.time;
            prev.duration = if timing[i - 1].0.joins(&timing[i].0) {
                gap
            } else {
                prev.duration.min(gap)
            };
        }
        notes.push(event);
    }
}

fn damp_harp(events: &mut [Event], request: &PlayerPart, player: &Player) {
    let register = request.instrument.register();
    let bass_limit = register.bass_limit;
    events.sort_by(|a, b| a.time.total_cmp(&b.time).then(a.midi.cmp(&b.midi)));
    for i in 0..events.len() {
        let note = &events[i];
        let m = note.midi;
        let mut d = if note.duration > 0. {
            note.duration
        } else if note.harmonic {
            register.ring_seconds[2]
        } else if m < register.split {
            register.ring_seconds[0]
        } else {
            register.ring_seconds[1]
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
            if m <= bass_limit && other.midi <= bass_limit {
                d = x + 0.05;
                break;
            }
            let chromatic = |pitch: i16| player.damp_pitch_classes.contains(&pitch.rem_euclid(12));
            if x > 0.28
                && ((m - other.midi).abs() == 1
                    || (matches!((m - other.midi).rem_euclid(12), 1 | 11)
                        && (chromatic(m) || chromatic(other.midi))))
            {
                d = x + 0.03;
                break;
            }
            if x > 2.2 && (m - other.midi).abs() <= 2 && m < register.damping_limit {
                d = x + 0.10;
                break;
            }
        }
        if m > bass_limit && !note.harmonic {
            for bass in events.iter().filter(|n| n.midi <= bass_limit) {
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
}

#[test]
fn section_keeps_fast_slurs_connected() {
    let attack = |time, slur| Event {
        time,
        duration: 0.04,
        stroke: Some(Stroke {
            slur,
            ..Default::default()
        }),
        midi: 60,
        displacement: 0.,
        detune: 0.,
        velocity: 0.5,
        harmonic: false,
    };
    let mut notes = Vec::new();
    section_timing(
        &mut [
            (attack(0., false), 0.03, -0.03),
            (attack(0.04, true), -0.03, -0.01),
            (attack(0.16, true), 0.01, 0.),
        ],
        &mut notes,
    );
    assert!(notes[0].time > 0. && notes[0].time < notes[1].time);
    assert!(notes[1].time < 0.04 && notes[0].joins(&notes[1]));
    assert!(!notes[1].joins(&notes[2]));
}
