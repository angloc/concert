//! Build articulator gestures from a fitted voice and timed phoneme segments.

mod consonant;
mod planner;

use std::collections::HashMap;

use crate::Packet;
use crate::curves::{Curve, Performance};

const LP: usize = 0;
const LH: usize = 1;
const J: usize = 2;
const X: usize = 3;
const Y: usize = 4;
const TR: usize = 5;
const TT: usize = 6;
const BP: usize = 7;
const LA: usize = 8;
const EP: usize = 9;
const TIP_CLOSE: usize = 10;
const TIP_SITE: usize = 11;
const TIP_WIDTH: usize = 12;
const DORSAL_CLOSE: usize = 13;
const DORSAL_SITE: usize = 14;
const DORSAL_WIDTH: usize = 15;
const LIP_CLOSE: usize = 16;
const LIP_TEETH: usize = 17;
const VELUM: usize = 18;
const LATERAL: usize = 19;
const VOICED_STOP: usize = 20;
const OPENING: usize = 21;
const VOICING: usize = 22;

const BODY: [usize; 10] = [J, X, Y, TR, TT, BP, LA, LP, LH, EP];
const LEAD: [f64; 10] = [
    0.110, 0.060, 0.050, 0.055, 0.055, 0.050, 0.045, 0.040, 0.060, 0.060,
];
const SETTLE: [f64; 10] = [
    0.090, 0.150, 0.110, 0.130, 0.130, 0.130, 0.090, 0.080, 0.090, 0.140,
];
type Posture = [f64; 10];

#[derive(Clone, Copy)]
struct Rules {
    articulation: bool,
    tail: bool,
    release: bool,
    consonants: bool,
    fit: bool,
    place: bool,
    final_release: bool,
    coda_aspiration: bool,
}

impl Rules {
    fn decode(bits: u32) -> Self {
        let enabled = |index: u32| bits & (1 << index) != 0;
        Self {
            articulation: enabled(0),
            tail: enabled(1),
            release: enabled(2),
            consonants: enabled(3),
            fit: enabled(4),
            place: enabled(5),
            final_release: enabled(6),
            coda_aspiration: enabled(7),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Nucleus,
    Onset,
    Coda,
}

#[derive(Clone)]
struct Segment {
    phone: String,
    role: Role,
    syllable: u32,
    start: f64,
    end: f64,
    weak: bool,
    undershoot: bool,
    final_release: bool,
    fit: Option<f64>,
    advance_ms: f64,
    word_onset: bool,
    turn: u32,
    window: Option<f64>,
    movement: Option<[f64; 2]>,
    pitch: f64,
    acoustic: [f64; 4],
}

impl Segment {
    fn decode(packet: &mut Packet<'_>) -> Result<Self, &'static str> {
        let phone = string(packet)?;
        let [role, syllable, flags] = packet.u32s()?;
        let [
            start,
            end,
            advance_ms,
            overlap,
            level,
            formant,
            sensitivity,
            room,
        ] = packet.f64s()?;
        let role = match role {
            0 => Role::Nucleus,
            1 => Role::Onset,
            2 => Role::Coda,
            _ => return Err("invalid phoneme role"),
        };
        Ok(Self {
            phone,
            role,
            syllable,
            start,
            end,
            advance_ms,
            pitch: 0.0,
            weak: flags & 1 != 0,
            word_onset: flags & WORD_ONSET != 0,
            movement: (flags & GLIDE_WINDOW != 0).then_some([advance_ms, overlap]),
            window: (flags & VOWEL_WINDOW != 0).then_some(overlap),
            turn: flags & (EARLY_TURN | LATE_TURN),
            undershoot: flags & 2 != 0,
            final_release: flags & 4 != 0,
            fit: (flags & 8 != 0).then_some(overlap),
            acoustic: [level, formant, sensitivity, room],
        })
    }

    fn nucleus(&self) -> bool {
        self.role == Role::Nucleus
    }
}

#[derive(Clone, Copy)]
struct Shape {
    posture: Posture,
    formant: f64,
}

struct Voice(HashMap<String, Shape>);

pub const GLIDE_WINDOW: u32 = 256;
pub const VOWEL_WINDOW: u32 = 128;
pub const WORD_ONSET: u32 = 64;
pub const EARLY_TURN: u32 = 16;
pub const LATE_TURN: u32 = 32;

pub fn is_diphthong(phone: &str) -> bool {
    diphthong(phone).is_some()
}

pub fn diphthong(phone: &str) -> Option<(&'static str, &'static str, f64)> {
    match phone {
        "AY" => Some(("A", "IH", 1.0)),
        "OY" => Some(("AO", "IH", 1.0)),
        "AW" => Some(("A", "UH", 1.1)),
        "EY" => Some(("EY", "IY", 0.75)),
        "OW" => Some(("O", "UW", 0.62)),
        "GOAT_CENTRAL" => Some(("AX", "UH", 0.90)),
        "NEAR_GLIDE" => Some(("IH", "AX", 0.85)),
        "SQUARE_GLIDE" => Some(("EH", "AX", 0.85)),
        "CURE_GLIDE" => Some(("UH", "AX", 0.85)),
        _ => None,
    }
}

impl Voice {
    fn decode(packet: &mut Packet<'_>, count: u32) -> Result<Self, &'static str> {
        let mut shapes = HashMap::new();
        for _ in 0..count {
            let name = string(packet)?;
            let posture = packet.f64s()?;
            let [formant] = packet.f64s()?;
            shapes.insert(name, Shape { posture, formant });
        }
        Ok(Self(shapes))
    }

    fn shape(&self, name: &str) -> Result<Shape, &'static str> {
        self.0
            .get(name)
            .copied()
            .ok_or("missing fitted vowel or consonant posture")
    }

    fn opened(&self, name: &str, pitch: f64) -> Result<Posture, &'static str> {
        let original = self.shape(name)?;
        let toward = match name {
            "IY" | "Y" => "IH",
            "IH" | "EY" => "EH",
            "UW" => "UH",
            "UH" | "O" | "OR" | "ER" | "AX" => "AH",
            _ => return Ok(original.posture),
        };
        let need = 1.20 * pitch - original.formant;
        if pitch == 0.0 || need <= 0.0 {
            return Ok(original.posture);
        }
        let target = self.shape(toward)?;
        let part = (need / (target.formant - original.formant).max(60.0)).min(0.75);
        Ok(mix(original.posture, target.posture, part))
    }

    fn vowel(
        &self,
        segment: &Segment,
        next: Option<&Segment>,
    ) -> Result<(Posture, Option<Posture>), &'static str> {
        let phone = segment.phone.as_str();
        let pitch = segment.pitch;
        if let Some((from, to, part)) = diphthong(phone) {
            let start = self.opened(from, pitch)?;
            return Ok((start, Some(mix(start, self.opened(to, pitch)?, part))));
        }
        let mut posture = match phone {
            "AH" if segment.weak => self.opened("AX", pitch)?,
            "OH" => self.opened("O", pitch)?,
            "E_MONO" => self.opened("EY", pitch)?,
            "LOT_ROUNDED" => mix(self.opened("AA", pitch)?, self.opened("AO", pitch)?, 0.5),
            "GOOSE_CENTRAL" => {
                let rounded = self.opened("UW", pitch)?;
                let mut blended = mix(rounded, self.opened("IY", pitch)?, 0.4);
                blended[LA] = rounded[LA];
                blended[LP] = rounded[LP];
                blended
            }
            "AO" if next.is_some_and(|n| n.phone == "R") => self.opened("OR", pitch)?,
            _ if self.0.contains_key(phone) => self.opened(phone, pitch)?,
            _ => self.opened("AX", pitch)?,
        };
        if segment.weak && phone != "AH" {
            posture = mix(posture, self.shape("AX")?.posture, 0.18);
        }
        Ok((posture, None))
    }
}

fn string(packet: &mut Packet<'_>) -> Result<String, &'static str> {
    let [size] = packet.u32s()?;
    let (prefix, remainder) = packet
        .0
        .split_at_checked(size as usize)
        .ok_or("truncated phoneme name")?;
    packet.0 = remainder;
    String::from_utf8(prefix.to_vec()).map_err(|_| "invalid phoneme name")
}

fn mix(start: Posture, end: Posture, part: f64) -> Posture {
    std::array::from_fn(|k| start[k] + (end[k] - start[k]) * part)
}

struct Tracks(Vec<Curve>);

impl Tracks {
    fn new(posture: Posture) -> Self {
        let tracks = posture
            .into_iter()
            .map(|v| Curve::Moves(v, Vec::new()))
            .chain([
                Curve::Bumps(1, 2.6, Vec::new()),
                Curve::Moves(14.6, Vec::new()),
                Curve::Moves(0.25, Vec::new()),
                Curve::Bumps(1, 2.6, Vec::new()),
                Curve::Moves(9.4, Vec::new()),
                Curve::Moves(0.45, Vec::new()),
                Curve::Bumps(1, 2.6, Vec::new()),
                Curve::Bumps(1, 2.6, Vec::new()),
                Curve::Bumps(2, 0.0, Vec::new()),
                Curve::Bumps(2, 0.0, Vec::new()),
                Curve::Bumps(2, 0.0, Vec::new()),
                Curve::Bumps(2, 0.0, Vec::new()),
                Curve::Bumps(3, 1.0, Vec::new()),
            ])
            .collect();
        Self(tracks)
    }

    fn move_to(&mut self, track: usize, start: f64, end: f64, value: f64, divisor: f64) {
        let end = end.max(start + 0.004);
        let Curve::Moves(_, moves) = &mut self.0[track] else {
            unreachable!()
        };
        moves.push([start, end, value, (end - start) / divisor]);
    }

    fn bump(&mut self, track: usize, [r0, r1, f0, f1]: [f64; 4], value: f64) {
        let r1 = r1.max(r0 + 0.004);
        let f0 = f0.max(r1);
        let f1 = f1.max(f0 + 0.004);
        let Curve::Bumps(_, _, bumps) = &mut self.0[track] else {
            unreachable!()
        };
        bumps.push([r0, r1, f0, f1, value, 2.2]);
    }

    fn finish(mut self) -> Vec<Curve> {
        fn sort<const N: usize>(rows: &mut [[f64; N]]) {
            rows.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        }
        for curve in &mut self.0 {
            match curve {
                Curve::Moves(_, rows) => sort(rows),
                Curve::Bumps(_, _, rows) => sort(rows),
            }
        }
        self.0
    }
}

pub(super) struct Bounds {
    pub onset: f64,
    pub end: f64,
    pub initial_f: bool,
}

pub(super) struct Score {
    pub curves: Vec<Curve>,
    pub nuclei: Vec<[f64; 7]>,
}

fn read_gestures(packet: &mut Packet<'_>) -> Result<(Vec<Segment>, Voice, Rules), &'static str> {
    let [flags, segment_count] = packet.u32s()?;
    let segments = (0..segment_count)
        .map(|_| Segment::decode(packet))
        .collect::<Result<Vec<_>, _>>()?;
    let [shape_count] = packet.u32s()?;
    let voice = Voice::decode(packet, shape_count)?;
    let rules = Rules::decode(flags);
    Ok((segments, voice, rules))
}

/// Measure the supplied performance before audio synthesis. The saved-plan
/// optimiser and the authored renderer use the same thresholds and trajectory.
pub fn shortfalls(
    bytes: &[u8],
    rate: f64,
    nominal: fn(&str, bool) -> Result<f64, &'static str>,
) -> Result<Vec<f64>, &'static str> {
    let mut packet = Packet(bytes);
    let (performance, _) = Performance::decode(&mut packet, rate)?;
    let (segments, voice, rules) = read_gestures(&mut packet)?;
    let count = segments.len();
    planner::feasibility::deficits(
        &segments,
        count,
        |_| false,
        nominal,
        &voice,
        rules,
        &performance,
    )
}

impl Score {
    pub(super) fn decode(
        packet: &mut Packet<'_>,
        performance: &Performance,
        replan: Option<(&[u8], &crate::edit::EditClock)>,
    ) -> Result<(Self, Option<Bounds>), &'static str> {
        let (mut segments, voice, rules) = read_gestures(packet)?;
        let mut bounds = None;
        if let Some((bytes, clock)) = replan {
            let mut plan = Packet(bytes);
            let planner = planner::Planner::decode(&mut plan, performance.rate)?;
            if !plan.0.is_empty() {
                return Err("invalid phrase planning packet");
            }
            segments = planner.choose(&voice, rules, clock)?;
            let first = segments.first().ok_or("missing replanned phonemes")?;
            bounds = Some(Bounds {
                onset: first.start,
                end: segments.last().unwrap().end,
                initial_f: first.phone == "F",
            });
        }
        Ok((
            Self::build(&mut segments, &voice, rules, performance)?,
            bounds,
        ))
    }

    fn build(
        segments: &mut [Segment],
        voice: &Voice,
        rules: Rules,
        perf: &Performance,
    ) -> Result<Self, &'static str> {
        if let [.., a, b] = segments
            && a.phone == "IH"
            && b.phone == "NG"
        {
            let midpoint = a.start + (0.46 * (b.end - a.start)).max(0.24);
            a.end = midpoint;
            b.start = midpoint;
        }
        let nuclei: Vec<_> = segments
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.nucleus().then_some(i))
            .collect();
        let first = *nuclei
            .first()
            .ok_or("gesture score requires a vowel nucleus")?;
        for &i in &nuclei {
            let segment = &mut segments[i];
            segment.pitch = perf.vowel_pitch(segment.start + 0.05, segment.end);
        }
        let mut tracks = Tracks::new(voice.vowel(&segments[first], None)?.0);
        let mut claims = vec![[-1.0_f64; 10]; segments.len()];
        for (i, segment) in segments.iter().enumerate() {
            if !segment.nucleus() {
                consonant::build(segments, i, voice, rules, &mut tracks, &mut claims[i])?;
            }
        }
        for (a, &i) in nuclei.iter().enumerate() {
            let g = &segments[i];
            let (vowel, glide) = voice.vowel(g, segments.get(i + 1))?;
            let mut first_onset = i;
            while first_onset > 0
                && segments[first_onset - 1].role == Role::Onset
                && segments[first_onset - 1].syllable == g.syllable
            {
                first_onset -= 1;
            }
            let begins_with_vowel = first_onset == i;
            let articulation = rules.articulation || g.undershoot;
            let duration = g.end - g.start;
            for k in BODY {
                let lead = LEAD[k]
                    + if a == 0 && begins_with_vowel {
                        0.25
                    } else {
                        0.0
                    };
                let mut start = segments[first_onset].start
                    - lead
                    - if begins_with_vowel { 0.045 } else { 0.0 };
                for claim in &claims[first_onset.saturating_sub(2)..i] {
                    start = start.max(claim[k]);
                }
                if a > 0 {
                    let previous = &segments[nuclei[a - 1]];
                    let part = if articulation { 0.15 } else { 0.45 };
                    start = start.max(previous.start + part * (previous.end - previous.start));
                }
                let divisor = if articulation {
                    2.5 + if rules.tail {
                        1.8 * ((duration - 0.15) / 0.25).clamp(0.0, 1.0)
                    } else {
                        0.0
                    }
                } else {
                    4.3
                };
                if let Some(width) = g.window {
                    let previous = segments
                        .get(i.wrapping_sub(1))
                        .filter(|s| s.nucleus() && s.syllable == g.syllable)
                        .ok_or("missing first vowel")?;
                    let half = (g.end - previous.start) * width * 0.5;
                    if !half.is_finite()
                        || half < 0.002
                        || g.start - half < previous.start - 1e-7
                        || g.start + half > g.end + 1e-7
                    {
                        return Err("invalid vowel movement");
                    }
                    tracks.move_to(k, g.start - half, g.start + half, vowel[k], divisor);
                } else {
                    tracks.move_to(k, start, g.start + SETTLE[k], vowel[k], divisor);
                }
            }
            if let Some(glide) = glide {
                let width = (duration * 0.52).clamp(0.12, 0.30);
                let end = g.end + if i + 1 < segments.len() { 0.02 } else { -0.05 };
                let advance = (g.advance_ms / 1000.0).min(0.25 * duration);
                for k in BODY {
                    let span = width * if k == LP { 1.15 } else { 1.0 };
                    if let Some([l, r]) = g.movement {
                        if !(0.0..r).contains(&l) || r > 1. || (r - l) * duration < 0.003999 {
                            return Err("invalid glide interval");
                        }
                        tracks.move_to(
                            k,
                            g.start + duration * l,
                            g.start + duration * r,
                            glide[k],
                            4.3,
                        );
                        continue;
                    }
                    let (from, to) = match g.turn {
                        EARLY_TURN | LATE_TURN => {
                            // Preserve both targets inside the existing nucleus.
                            let fraction = if g.turn == EARLY_TURN { 0.38 } else { 0.78 };
                            let centre = g.start + fraction * duration;
                            let half = (span * 0.5).min(0.19 * duration);
                            (centre - half, centre + half)
                        }
                        _ => (end - span, end - advance),
                    };
                    tracks.move_to(k, from, to, glide[k], 4.3);
                }
            } else if duration > 0.16 {
                let next = nuclei
                    .get(a + 1)
                    .map(|&j| voice.vowel(&segments[j], None).map(|s| s.0))
                    .transpose()?;
                let (name, amount) = match g.phone.as_str() {
                    "AE" | "EH" => ("AX", 0.22),
                    "IH" => ("AX", 0.18),
                    "AH" => ("AX", 0.12),
                    "AO" | "AA" => ("AH", 0.16),
                    "IY" => ("Y", 0.30),
                    "UW" => ("W", 0.16),
                    "ER" => ("R", 0.18),
                    "UH" => ("AX", 0.20),
                    _ => ("", 0.0),
                };
                let off = if name.is_empty() {
                    vowel
                } else {
                    voice.shape(name)?.posture
                };
                for k in [X, Y, J, TR, LA] {
                    let mut target = vowel[k] + amount * (off[k] - vowel[k]);
                    if let Some(next) = next {
                        target += 0.14 * (next[k] - vowel[k]);
                    }
                    tracks.move_to(k, g.start + 0.28 * duration, g.end + 0.05, target, 4.3);
                }
            }
        }
        if rules.release {
            let end = segments.last().unwrap().end;
            tracks.bump(
                OPENING,
                [end - 0.12, end + 0.10, end + 0.30, end + 0.40],
                0.16,
            );
        }
        if !rules.consonants {
            for &i in nuclei.iter().skip(1) {
                if segments[i - 1].nucleus() && segments[i - 1].syllable != segments[i].syllable {
                    let t = segments[i].start;
                    tracks.bump(VOICING, [t - 0.075, t - 0.015, t - 0.012, t + 0.06], 0.62);
                }
            }
        }
        let nuclei = nuclei
            .into_iter()
            .map(|i| {
                let s = &segments[i];
                let [level, formant, sensitivity, room] = s.acoustic;
                [
                    s.start,
                    s.end,
                    level,
                    f64::from(s.weak),
                    formant,
                    sensitivity,
                    room,
                ]
            })
            .collect();
        Ok(Self {
            curves: tracks.finish(),
            nuclei,
        })
    }
}
