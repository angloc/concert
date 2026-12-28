//! Resolve percussion attacks on the same map as the other players.
use super::super::{SR, filter};
use super::{Link, Map, Packet, Part, Pitch, Player, dynamic, marks};
use serde::Deserialize;
#[derive(Deserialize)]
struct Skin {
    modes: Vec<[f64; 3]>,
    band_pass: [f64; 2],
    low_pass: [f64; 2],
}

pub(super) fn packet(
    part: &Part,
    map: &Map,
    player: &Player,
    frames: u32,
    resonance: f64,
    windows: Option<&[[f64; 2]]>,
) -> Result<Packet, String> {
    static SKIN: std::sync::LazyLock<Skin> = std::sync::LazyLock::new(|| {
        serde_json::from_str(include_str!("../../../../../src/concert/band/bodhran.json"))
            .expect("bundled drumhead")
    });
    let mut packet = Packet(b"DRM1".to_vec());
    packet.words(&[frames]);
    packet.numbers(&[resonance]);
    packet.words(&[SKIN.modes.len() as u32]);
    for mode in &SKIN.modes {
        packet.numbers(mode);
    }
    filter(&mut packet, SKIN.band_pass, 0.)?;
    filter(&mut packet, SKIN.low_pass, 1.)?;
    let mut level = 0.42;
    for note in part.notes.iter().map(|n| &n.value) {
        match note.pitch {
            Pitch::Rest => continue,
            Pitch::Unpitched => (),
            _ => {
                return Err(format!(
                    "{}: expected an unpitched hit",
                    part.clock.anchor(note.position)?
                ));
            }
        }
        let mut accent = false;
        let mut damped = false;
        for mark in marks(part, note.position) {
            match mark.kind.as_str() {
                "dynamic" => level = dynamic(&mark.value).unwrap_or(level),
                "accent" => accent = true,
                "staccato" => damped = true,
                _ => (),
            }
        }
        if matches!(note.tie, Some(Link::Continue | Link::Stop)) {
            continue;
        }
        let attack = map.at(part.clock.time(note.position)?.as_f64());
        if !super::active(windows, attack) {
            continue;
        }
        let time = attack + player.lay_back_seconds;
        let velocity = if accent {
            (level * 1.32).min(1.)
        } else {
            level
        };
        packet.words(&[(time * SR) as i32 as u32, u32::from(damped)]);
        packet.numbers(&[velocity]);
    }
    Ok(packet)
}
