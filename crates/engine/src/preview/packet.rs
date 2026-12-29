//! Assemble the maintained voice renderer's phoneme and stem packets in memory.
use super::{Segment, Voice};
use concert_fit::{LIMITS, SOUNDS, contour, tract::Geometry};
use concert_voice::{Random, render_stem};
use serde_json::Value;

#[derive(Default)]
pub(crate) struct Packet(pub(crate) Vec<u8>);
impl Packet {
    pub(crate) fn stem(frames: u32, count: usize, offset: i32) -> Self {
        let mut stem = Self(b"STEM".to_vec());
        stem.words(&[0, frames, count as u32, offset as u32]);
        stem
    }

    pub(crate) fn push_phrase(&mut self, phrase: &Self, voice: &Voice) {
        self.words(&[
            phrase.0.len() as u32,
            voice.profile["mic"].as_u64().unwrap_or(0) as u32,
        ]);
        self.0.extend_from_slice(&phrase.0);
    }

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

struct Calibration {
    geometry: Geometry,
    postures: Vec<([f64; 10], f64)>,
}
impl Calibration {
    fn new(design: &Value, compiled: &[u8]) -> Result<Self, String> {
        if compiled.len() != 4 + SOUNDS.len() * 22 || &compiled[..4] != b"CSV1" {
            return Err("invalid compiled singer".into());
        }
        let geometry = Geometry::new(&contour(design)?);
        let postures = compiled[4..]
            .chunks_exact(22)
            .map(|record| {
                let value =
                    |i: usize| u16::from_le_bytes([record[2 * i], record[2 * i + 1]]) as f64;
                (
                    std::array::from_fn(|i| (value(i) + (LIMITS[i].0 * 10000.).round()) / 10000.),
                    value(10),
                )
            })
            .collect();
        Ok(Self { geometry, postures })
    }
    // Match concert.voice.tuning.table on the actual fitted posture.
    fn tuning(&self, phone: &str) -> [f64; 3] {
        let shape = |name: &str| self.postures[SOUNDS.iter().position(|s| *s == name).unwrap()].0;
        let blend = |a: &str, b: &str, t: f64| {
            let (x, y) = (shape(a), shape(b));
            std::array::from_fn(|i| x[i] + t * (y[i] - x[i]))
        };
        let mut art = match phone {
            "LOT_ROUNDED" => blend("AA", "AO", 0.5),
            "GOOSE_CENTRAL" => {
                let mut a = blend("UW", "IY", 0.4);
                a[6..8].copy_from_slice(&shape("UW")[6..8]);
                a
            }
            "GOAT_CENTRAL" => shape("AX"),
            "NEAR_GLIDE" => shape("IH"),
            "SQUARE_GLIDE" => shape("EH"),
            "CURE_GLIDE" => shape("UH"),
            "E_MONO" => shape("EY"),
            "AY" => shape("A"),
            "OW" | "OH" => shape("O"),
            "OY" => shape("AO"),
            "AW" => shape("A"),
            _ => match SOUNDS.iter().position(|&s| s == phone) {
                Some(i) => self.postures[i].0,
                None => return [0.; 3],
            },
        };
        let first = |a: &[f64; 10]| self.geometry.peaks(a, 25., 5200.).first().map(|p| p[0]);
        let Some(f1) = first(&art) else {
            return [0.; 3];
        };
        let jaw = art[0];
        let step = if jaw + 0.12 <= 1. { 0.12 } else { -0.12 };
        art[0] += step;
        let slope = (first(&art).unwrap_or(f1) - f1) / step;
        if slope < 80. {
            [0.; 3]
        } else {
            [f1, slope, (1. - jaw).clamp(0., 0.5)]
        }
    }
    fn write(&self, packet: &mut Packet) {
        packet.words(&[SOUNDS.len() as u32]);
        for (sound, (posture, level)) in SOUNDS.iter().zip(&self.postures) {
            packet.name(sound);
            for i in [7, 8, 0, 1, 2, 3, 4, 5, 6, 9] {
                packet.numbers(&[posture[i]])
            }
            packet.numbers(&[*level]);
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
        for table in self.geometry.tables() {
            packet.numbers(&table);
        }
        for row in super::glottis::table() {
            packet.numbers(row);
        }
    }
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
    persona: &Value,
    strict: bool,
) -> Result<Packet, String> {
    let mut p = Packet::default();
    let source = &req.profile;
    let singer = super::singer::Singer::resolve(source, persona, line_index)?;
    let calibration = Calibration::new(source, &req.compiled)?;
    let mut tuning = std::collections::BTreeMap::new();
    let cfg = |key: &str, d: f64| singer.settings[key].as_f64().unwrap_or(d);
    let onset = segments[0].t0;
    let end = segments.last().unwrap().t1;
    let stop = end + 0.42;
    let nuclei = segments.iter().filter(|s| s.role == "nuc").count();
    p.words(&[
        5,
        0,
        nuclei as u32,
        624,
        0,
        u32::from(singer.register[2] != 0.),
        0,
    ]);
    p.words(&Random::seed_state(singer.seed));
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
        singer.register[0],
        singer.register[1],
        singer.register[2],
        0.,
    ]);
    p.numbers(&[
        cfg("K", 1.),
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
        cfg("xvib", 0.),
        cfg("flut", 11.),
        cfg("aflut", 0.),
        cfg("xam", 0.),
        cfg("ftune", 0.),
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
    let performance = p.0.len();
    p.words(&[first as u32, points.len() as u32, 1]);
    for point in points {
        p.numbers(&singer.shape(*point));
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
        ]);
        let acoustic = if g.role == "nuc" && cfg("ftune", 0.) != 0. {
            *tuning
                .entry(&g.ph)
                .or_insert_with(|| calibration.tuning(&g.ph))
        } else {
            [0.; 3]
        };
        p.numbers(&acoustic);
    }
    calibration.write(&mut p);
    if strict {
        let deficits = concert_voice::shortfalls(&p.0[performance..], 200., |phone, coda| {
            let (on, off) = crate::timing::lengths(phone)?;
            Ok(if coda { off } else { on })
        })?;
        if let Some(i) = deficits.iter().position(|d| *d > 0.) {
            return Err(format!(
                "vocal shortfall at line {}, syllable {}",
                line_index + 1,
                i + 1
            ));
        }
    }
    Ok(p)
}

pub(crate) fn synthesise(
    req: &Voice,
    segments: &[Segment],
    notes: &[super::Note],
    controls: &[[f64; 4]],
    duration: f64,
    index: usize,
    persona: &Value,
) -> Result<Vec<f64>, String> {
    let p = phrase(req, segments, notes, controls, index, persona, false)?;
    let mut stem = Packet::stem((duration * 44100.) as u32, 1, 0);
    stem.push_phrase(&p, req);
    let mut samples = render_stem(&stem.0)?.samples;
    for sample in &mut samples {
        *sample = (*sample * 0.0000005).clamp(-1., 1.);
    }
    Ok(samples)
}
