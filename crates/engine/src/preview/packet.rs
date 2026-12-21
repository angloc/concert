//! Assemble the maintained voice renderer's phoneme and stem packets in memory.
use super::{Segment, Voice};
use concert_fit::{LIMITS, SOUNDS, contour, tract::Geometry};
use concert_voice::{Random, render_stem};
use serde_json::Value;

#[derive(Default)]
pub(crate) struct Packet(pub(crate) Vec<u8>);
impl Packet {
    pub(crate) fn words(&mut self, values: &[u32]) {
        for v in values {
            self.0.extend(v.to_le_bytes());
        }
    }
    pub(crate) fn numbers(&mut self, values: &[f64]) {
        for v in values {
            self.0.extend(v.to_le_bytes());
        }
    }
    fn name(&mut self, s: &str) {
        self.words(&[s.len() as u32]);
        self.0.extend(s.as_bytes());
    }
}

fn voice(packet: &mut Packet, design: &Value, compiled: &[u8]) -> Result<(), String> {
    if compiled.len() != 444 || &compiled[..4] != b"CSV1" {
        return Err("invalid compiled singer".into());
    }
    packet.words(&[20]);
    for (sound, record) in SOUNDS.iter().zip(compiled[4..].chunks_exact(22)) {
        packet.name(sound);
        let value = |i: usize| u16::from_le_bytes([record[2 * i], record[2 * i + 1]]) as f64;
        for i in [7, 8, 0, 1, 2, 3, 4, 5, 6, 9] {
            packet.numbers(&[(value(i) + (LIMITS[i].0 * 10000.).round()) / 10000.]);
        }
        packet.numbers(&[value(10)]);
    }
    let nasal = [
        (0, 0.9),
        (2, 1.7),
        (4, 2.8),
        (8, 4.0),
        (12, 4.8),
        (16, 5.0),
        (20, 4.2),
        (24, 2.4),
        (26, 1.3),
        (27, 0.95),
        (29, 1.0),
    ];
    for i in 0..30 {
        let pair = nasal.windows(2).find(|p| i <= p[1].0).unwrap();
        let [(a, x), (b, y)] = [pair[0], pair[1]];
        packet.numbers(&[x + (y - x) * f64::from(i - a) / f64::from(b - a)]);
    }
    for table in Geometry::new(&contour(design)?).tables() {
        packet.numbers(&table);
    }
    for row in super::glottis::table() {
        packet.numbers(row);
    }
    Ok(())
}
fn openness(phone: &str) -> f64 {
    match phone {
        "AA" | "AW" | "AY" => 1.2,
        "AE" => 1.,
        "AO" => 0.8,
        "OY" | "EH" | "AH" => 0.6,
        "OW" | "OH" => 0.2,
        "ER" => -0.3,
        "IH" | "UH" => -0.8,
        "IY" | "UW" => -1.6,
        _ => 0.,
    }
}

pub(crate) fn phrase(
    req: &Voice,
    segments: &[Segment],
    notes: &[super::Note],
    controls: &[[f64; 4]],
    line_index: usize,
) -> Result<Packet, String> {
    let mut p = Packet::default();
    let source = &req.profile;
    let cfg = |key: &str, d: f64| source["model_defaults"][key].as_f64().unwrap_or(d);
    let onset = segments[0].t0;
    let end = segments.last().unwrap().t1;
    let stop = end + 0.42;
    let nuclei = segments.iter().filter(|s| s.role == "nuc").count();
    p.words(&[4, 0, nuclei as u32, 624, 0, 0, 0]);
    p.words(&Random::seed_state(7000 + 13 * line_index as u32));
    p.numbers(&[
        cfg("jit", 1.1),
        cfg("jhi", 1.3),
        cfg("shim", 1.5),
        cfg("rd", 0.),
        cfg("Ks", 1.),
        cfg("Ka", 1.),
        cfg("nv", 0.75),
        cfg("nu", 0.55),
        cfg("nm", 0.35),
        cfg("gload", 0.45),
        cfg("lev", 0.75),
        260.,
        106.,
        0.12,
        onset,
        end,
        stop,
        0.,
        0.,
        0.,
        0.,
    ]);
    p.numbers(&[
        ((source["tract_length_cm"]
            .as_f64()
            .ok_or("missing tract length")?
            / 16.3)
            * 1e12)
            .round()
            / 1e12,
        cfg("ep", 0.),
        cfg("Kf", 1.),
        cfg("wr", 0.022),
        cfg("hf", 0.19),
        1.,
        1.,
        1.,
        f64::from(segments[0].ph == "F"),
    ]);
    let breath_end = super::super::timing::rounded(onset - 0.045);
    let breath_start = super::super::timing::rounded(onset - 0.045 - 0.36);
    let start = breath_start - 0.10;
    p.numbers(&[
        start,
        200.,
        req.transpose,
        0.,
        cfg("flut", 11.),
        0.,
        0.,
        0.,
        0.,
        0.,
        0.,
        0.,
        0.,
        8.,
        0.28,
    ]);
    let first = (start * 200.) as usize;
    let last = (((stop + 0.035) * 200.) as usize + 2).min(controls.len());
    let points = controls.get(first..last).ok_or("invalid phrase clock")?;
    p.words(&[first as u32, points.len() as u32, 1]);
    for point in points {
        p.numbers(point);
    }
    p.numbers(&[
        breath_start,
        breath_end,
        super::tracks::rounded(0.42 + 0.45 * req.arc[1], 3),
    ]);
    p.words(&[160, segments.len() as u32]);
    for (index, g) in segments.iter().enumerate() {
        // An explicit vowel interval belongs to the second target only.
        let width = if g.role == "nuc"
            && index > 0
            && segments[index - 1].role == "nuc"
            && segments[index - 1].syl == g.syl
        {
            notes[g.syl].articulation.and_then(|a| a.width)
        } else {
            None
        };
        let movement = notes[g.syl].articulation.and_then(|a| a.movement);
        p.name(&g.ph);
        p.words(&[
            match g.role {
                "nuc" => 0,
                "on" => 1,
                _ => 2,
            },
            g.syl as u32,
            if g.role == "nuc" {
                use crate::articulation::Transition;
                let turn = match notes[g.syl].articulation.and_then(|a| a.transition) {
                    Some(Transition::Earlier) => concert_voice::EARLY_TURN,
                    Some(Transition::Later) => concert_voice::LATE_TURN,
                    None => 0,
                };
                u32::from(notes[g.syl].weak)
                    | turn
                    | if movement.is_some() {
                        concert_voice::GLIDE_WINDOW
                    } else if width.is_some() {
                        concert_voice::VOWEL_WINDOW
                    } else {
                        0
                    }
            } else if g.role == "on" && notes[g.syl].word_start {
                concert_voice::WORD_ONSET
            } else {
                0
            },
        ]);
        p.numbers(&[
            g.t0,
            g.t1,
            movement.map_or(0., |m| m[0]),
            movement.map_or(width.unwrap_or(0.), |m| m[1]),
            openness(&g.ph),
            0.,
            0.,
            0.,
        ]);
    }
    voice(&mut p, source, &req.compiled)?;
    Ok(p)
}

pub(crate) fn synthesise(
    req: &Voice,
    segments: &[Segment],
    notes: &[super::Note],
    controls: &[[f64; 4]],
    duration: f64,
) -> Result<Vec<f64>, String> {
    let p = phrase(req, segments, notes, controls, 0)?;
    let source = &req.profile;
    let mut stem = Packet(b"STEM".to_vec());
    stem.words(&[
        0,
        (duration * 44100.) as u32,
        1,
        0,
        p.0.len() as u32,
        source["mic"].as_u64().unwrap_or(0) as u32,
    ]);
    stem.0.extend(p.0);
    let mut samples = render_stem(&stem.0)?.samples;
    for sample in &mut samples {
        *sample = (*sample * 0.0000005).clamp(-1., 1.);
    }
    Ok(samples)
}
