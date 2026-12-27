//! Apply player directions to written attacks before synthesis.
use super::{
    Family, Map, PlayerPart,
    plucked::{Event, Stroke},
};
use crate::{
    expression::quarters,
    score::{Link, Pitch},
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

impl Edge {
    fn at(&self, map: &Map, beat: f64) -> Result<f64, String> {
        let offset = if self.offset_quarters.is_null() {
            0.
        } else {
            quarters(&self.offset_quarters)?.ok_or("invalid offset_quarters")?
        };
        let seconds = map.at(beat + offset);
        Ok((seconds * 1e12).round() / 1e12 + self.offset_seconds)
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
}

pub(super) fn events(
    request: &PlayerPart,
    score: &crate::score::Score,
    performance: &Value,
    map: &Map,
) -> Result<Playing, String> {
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
    let automatic = !bowed && !guitar && !crate::interpretation::complete_phrases(performance);
    let timing = player
        .timing_spread_seconds
        .unwrap_or(if automatic { 0.006 } else { 0. });
    let velocity_spread = player
        .velocity_spread
        .unwrap_or(if automatic { 0.012 } else { 0. });
    let mut pending = Vec::new();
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
        for mark in part
            .marks
            .iter()
            .map(|m| &m.value)
            .filter(|m| m.position == pos)
        {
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
                _ => return Err("strings need semitone pitches".into()),
            }
        }
        stroke.short = damped;
        if bowed && !pizz && pitches.len() > 1 {
            return Err(format!("{anchor}: use one arco line per player"));
        }
        if guitar {
            pitches.sort_by_key(|&(pitch, _)| if up { -pitch } else { pitch });
        }
        let centre = if guitar {
            0.
        } else {
            pitches.len().saturating_sub(1) as f64 * player.roll_centre
        };
        for (rank, (midi, beats)) in pitches.into_iter().enumerate() {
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
            let end = match spec.end.as_ref() {
                Some(edge) => edge
                    .at(map, beat + beats)
                    .map_err(|e| format!("{key}.end: {e}"))?,
                None => map.at(beat + beats),
            };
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
                    || (start < 0. || spec.end.is_some() || delay < 0.) && length > 16.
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
            let event = Event {
                stroke: (bowed && !pizz && spec.kind.is_none()).then_some(stroke),
                time: start + player.lay_back_seconds + delay,
                midi,
                velocity: spec.velocity.unwrap_or(level),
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
    pending.sort_by_key(|p| p.0);
    let mut random = Random::seeded(player.seed.unwrap_or_default());
    let mut events = Vec::with_capacity(pending.len());
    for (_, mut event, final_velocity) in pending {
        event.time += random.normal() * timing;
        let velocity = if guitar && velocity_spread == 0. {
            event.velocity
        } else {
            event.velocity + random.normal() * velocity_spread
        };
        event.velocity = final_velocity
            .unwrap_or(velocity)
            .clamp(0.08, if guitar { 1. } else { 0.95 });
        events.push(event);
    }
    let mut pan = 0.;
    let mut gain = 1.;
    if bowed {
        if player.players.is_some_and(|n| n != 1) {
            return Err("use a separate cast member for each bowed player".into());
        }
        pan = match player.seat.as_deref() {
            None => 0.,
            Some("B") => 0.42,
            Some("T") => 0.16,
            Some("A") => -0.20,
            Some("S") => -0.46,
            _ => return Err("invalid bowed player seat".into()),
        };
        gain = player.gain.unwrap_or(1.);
        if gain < 0. {
            return Err("invalid bowed player gain".into());
        }
        events.sort_by(|a, b| a.time.total_cmp(&b.time));
    }
    if !guitar && !bowed {
        damp_harp(&mut events, request, &player);
    }
    Ok(Playing {
        notes: events,
        seed: player.seed.unwrap_or(1000),
        pan,
        gain,
    })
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
