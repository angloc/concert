//! Consonant constrictions, articulator claims and voicing gestures.

use super::*;

struct Consonant<'a> {
    tracks: &'a mut Tracks,
    claim: &'a mut Posture,
    bounds: Option<(f64, f64)>,
    previous: Option<&'a Segment>,
    phone: &'a str,
    rules: Rules,
    t0: f64,
    t1: f64,
    duration: f64,
}

impl Consonant<'_> {
    fn bounded(&self, time: f64) -> f64 {
        self.bounds.map_or(time, |(lo, hi)| time.max(lo).min(hi))
    }

    fn move_to(&mut self, track: usize, from: f64, to: f64, value: f64) {
        self.tracks
            .move_to(track, self.bounded(from), self.bounded(to), value, 4.3);
    }

    fn bump(&mut self, track: usize, times: [f64; 4], value: f64) {
        self.tracks
            .bump(track, times.map(|t| self.bounded(t)), value);
    }

    fn body(&mut self, targets: &[(usize, f64)], lead: f64, at: f64) {
        for &(track, value) in targets {
            self.move_to(track, self.t0 - lead, self.t0 + at * self.duration, value);
            self.claim[track] = self.t0 + (at + 0.22).min(0.8) * self.duration;
        }
    }

    fn tip(&mut self, mut from: f64, mut to: f64, site: f64, width: f64) {
        if self.rules.place
            && let Some(prev) = self.previous.filter(|s| is_tip_fricative(&s.phone))
        {
            if matches!(self.phone, "T" | "D" | "N") && matches!(prev.phone.as_str(), "S" | "Z") {
                return;
            }
            from = from.max(prev.end - 0.03);
            to = to.max(from + 0.03);
        }
        self.move_to(TIP_SITE, from, to, site);
        self.move_to(TIP_WIDTH, from, to, width);
    }

    fn voice(&mut self, value: f64) {
        self.bump(
            VOICING,
            [
                self.t0 - 0.04,
                self.t0 + 0.02,
                self.t1 - 0.02,
                self.t1 + 0.03,
            ],
            value,
        );
    }

    fn postalveolar_body(&mut self) {
        self.body(
            &[(J, 0.12), (LA, 0.95), (LP, 0.40), (X, 0.45), (Y, 0.10)],
            0.07,
            0.35,
        );
    }

    fn voiced_stop(&mut self, closure: f64) {
        let t0 = self.t0;
        self.bump(
            VOICED_STOP,
            [t0 - 0.02, t0 + 0.01, t0 + closure, t0 + closure + 0.02],
            1.0,
        );
    }

    fn stop_voicing(&mut self, closure: f64) {
        let t0 = self.t0;
        self.bump(
            VOICING,
            [
                t0 - 0.01,
                t0 + 0.03,
                t0 + closure - 0.006,
                t0 + closure + 0.016,
            ],
            0.55,
        );
    }
}

fn is_unvoiced(phone: &str) -> bool {
    matches!(
        phone,
        "P" | "T" | "T_DENTAL" | "K" | "X" | "S" | "SH" | "CH" | "F" | "HH" | "TH" | "WH"
    )
}

fn is_tip_fricative(phone: &str) -> bool {
    matches!(phone, "S" | "Z" | "SH" | "ZH" | "TH" | "DH")
}

// The tongue must release the stop before the lower lip closes for the
// fricative. Only coordinate adjacent gestures across a real word boundary.
fn release_before_f(stop: &Segment, fricative: &Segment) -> bool {
    stop.role == Role::Coda
        && stop.phone == "D"
        && fricative.word_onset
        && fricative.phone == "F"
        && (stop.end - fricative.start).abs() < 0.0001
}

pub(super) fn build(
    segments: &[Segment],
    i: usize,
    voice: &Voice,
    rules: Rules,
    tracks: &mut Tracks,
    claim: &mut Posture,
) -> Result<(), &'static str> {
    let g = &segments[i];
    let p = g.phone.as_str();
    let (t0, t1) = (g.start, g.end);
    let d = t1 - t0;
    let previous = i.checked_sub(1).map(|j| &segments[j]);
    let next = segments.get(i + 1);
    let prev_vowel = segments[..i].iter().rev().find(|s| s.nucleus());
    let next_vowel = segments[i + 1..].iter().find(|s| s.nucleus());
    let bounds = g.fit.or(rules.fit.then_some(0.30)).map(|overlap| {
        let lo = prev_vowel.map_or(-1e9, |s| {
            (t0 - 0.015).min(s.end - overlap * (s.end - s.start))
        });
        let hi = next_vowel.map_or(1e9, |s| {
            (t1 + 0.015).max(s.start + overlap * (s.end - s.start))
        });
        (lo, hi)
    });
    let onset = g.role == Role::Onset;
    let vowel = if let Some(segment) = if onset { next_vowel } else { prev_vowel } {
        let (vowel, glide) = voice.vowel(segment, None)?;
        if onset { vowel } else { glide.unwrap_or(vowel) }
    } else {
        voice.shape("AX")?.posture
    };
    let next_voiced = next.is_some_and(Segment::nucleus);
    let next_unvoiced = next.is_some_and(|s| is_unvoiced(&s.phone));
    let prev_unvoiced = previous.is_some_and(|s| is_unvoiced(&s.phone));
    let release = (rules.final_release || g.final_release)
        && next.is_none()
        && !onset
        && matches!(p, "B" | "D" | "D_DENTAL" | "G");
    let mut c = Consonant {
        tracks,
        claim,
        bounds,
        previous,
        phone: p,
        rules,
        t0,
        t1,
        duration: d,
    };
    let before_f = next.is_some_and(|n| release_before_f(g, n));
    let after_d = previous.is_some_and(|n| release_before_f(n, g));
    let mut closure = d;

    match p {
        "P" | "B" | "M" => {
            closure = match p {
                "P" if onset && prev_unvoiced => d * 0.85,
                "P" if onset => d * 0.50,
                "P" if next_voiced => d * 0.80,
                "P" => d * 0.92,
                "B" => d * if release { 0.55 } else { 0.88 },
                _ => d * 0.96,
            };
            let mut start = t0 - 0.080;
            if p == "M"
                && let Some(prev) = previous.filter(|s| matches!(s.phone.as_str(), "F" | "V"))
            {
                start = start.max(prev.end - 0.020);
            }
            c.bump(
                LIP_CLOSE,
                [
                    start,
                    t0 + 0.012,
                    t0 + closure - 0.003,
                    t0 + closure + 0.080,
                ],
                -0.20,
            );
            c.body(&[(J, vowel[J] * 0.55)], 0.05, 0.2);
        }
        "T" | "D" | "N" | "T_DENTAL" | "D_DENTAL" => {
            closure = match p {
                "T" | "T_DENTAL" if next_unvoiced => d * 0.8,
                "T" | "T_DENTAL" if onset => d * 0.50,
                "T" | "T_DENTAL" if next_voiced => d * 0.75,
                "T" | "T_DENTAL" => d * 0.9,
                "D" | "D_DENTAL" => d * if release || before_f { 0.55 } else { 0.86 },
                _ => d * 0.95,
            };
            let place = if matches!(p, "T_DENTAL" | "D_DENTAL") {
                15.25
            } else {
                14.75
            };
            c.tip(t0 - 0.11, t0 - 0.05, place, 0.28);
            c.bump(
                TIP_CLOSE,
                [
                    t0 - 0.080,
                    t0 + 0.012,
                    t0 + closure - 0.003,
                    t0 + closure + if before_f { 0.024 } else { 0.070 },
                ],
                -0.18,
            );
            c.body(&[(J, vowel[J].min(0.22) * 0.8 + 0.02)], 0.05, 0.25);
            let targets = [(X, 0.74), (Y, 0.02), (TR, 0.05)]
                .map(|(k, v)| (k, vowel[k] + (v - vowel[k]) * 0.68));
            c.body(&targets, 0.08, 0.45);
        }
        "K" | "G" | "NG" => {
            let place = 9.5 + vowel[X].clamp(-0.3, 1.0) * 1.3;
            closure = match p {
                "K" => d * if onset { 0.46 } else { 0.8 },
                "G" => d * if release { 0.55 } else { 0.84 },
                _ => d,
            };
            c.move_to(DORSAL_SITE, t0 - 0.12, t0 - 0.04, place);
            c.move_to(DORSAL_WIDTH, t0 - 0.12, t0 - 0.04, 0.55);
            let times = if p == "NG" && next.is_none() {
                [t0 - 0.09, t0 + 0.014, t1 + 0.20, t1 + 0.30]
            } else {
                [
                    t0 - 0.095,
                    t0 + 0.014,
                    t0 + closure - 0.003,
                    t0 + closure + 0.150,
                ]
            };
            c.bump(DORSAL_CLOSE, times, -0.14);
            c.body(
                &[(J, vowel[J] * 0.7), (Y, vowel[Y] * 0.6 + 0.22)],
                0.07,
                0.3,
            );
        }
        _ => {}
    }

    if matches!(p, "M" | "N" | "NG") {
        let tail = if p == "NG" && next.is_none() {
            0.4
        } else {
            0.0
        };
        let mut start = t0 - if onset { 0.075 } else { 0.11 };
        if let Some(prev) =
            previous.filter(|s| is_tip_fricative(&s.phone) || matches!(s.phone.as_str(), "F" | "V"))
        {
            start = start.max(prev.end - 0.015);
        }
        c.bump(
            VELUM,
            [
                start,
                t0 + if onset { 0.0 } else { 0.008 },
                t1 - 0.012 + tail,
                t1 + 0.065 + tail,
            ],
            if p == "NG" { 0.95 } else { 0.75 },
        );
        c.voice(0.92);
    }

    if matches!(p, "P" | "T" | "T_DENTAL" | "K") {
        let peak = if onset {
            if previous.is_some_and(|s| s.phone == "S" && s.role == Role::Onset) {
                0.10
            } else {
                0.20
            }
        } else {
            0.12
        };
        let (hold, fall) = if next_unvoiced {
            (t1, t1 + 0.06)
        } else if rules.coda_aspiration && !onset {
            (t0 + closure - 0.01, t0 + closure + 0.012)
        } else {
            (
                (t0 + closure).max(t1 - if onset { 0.024 } else { 0.045 }),
                t1 + if onset { 0.036 } else { 0.022 },
            )
        };
        c.bump(
            OPENING,
            [t0 - 0.012, t0 + (closure * 0.9).max(0.03), hold, fall],
            peak,
        );
    }
    if matches!(p, "B" | "D" | "D_DENTAL" | "G") {
        c.voiced_stop(closure);
        if release {
            let neutral = voice.shape("AX")?.posture;
            for k in [J, X, Y, TR] {
                c.move_to(k, t0 + closure, t0 + closure + 0.05, neutral[k]);
            }
        }
        c.stop_voicing(closure);
    }

    match p {
        "X" => {
            let place = 10.0 + vowel[X].clamp(-0.85, 0.85) * 1.5;
            c.move_to(DORSAL_SITE, t0 - 0.08, t0 - 0.025, place);
            c.move_to(DORSAL_WIDTH, t0 - 0.08, t0 - 0.025, 0.6);
            c.bump(
                DORSAL_CLOSE,
                [t0 - 0.06, t0 + 0.012, t1 - 0.01, t1 + 0.09],
                0.42,
            );
            c.bump(
                OPENING,
                [t0 - 0.035, t0 + 0.32 * d, t1 - 0.04, t1 + 0.02],
                0.23,
            );
        }
        "S" | "Z" => {
            c.tip(t0 - 0.12, t0 - 0.03, 14.92, 0.42);
            c.bump(
                TIP_CLOSE,
                [t0 - 0.080, t0 + 0.020, t1 - 0.012, t1 + 0.100],
                if p == "S" { 0.30 } else { 0.33 },
            );
            let x = if vowel[X] > 0.0 {
                vowel[X].max(0.35)
            } else {
                vowel[X] * 0.5 + 0.15
            };
            c.body(
                &[(J, 0.10), (LA, vowel[LA].clamp(0.95, 1.35)), (X, x)],
                0.06,
                0.3,
            );
            if p == "S" {
                c.bump(
                    OPENING,
                    [
                        t0 - 0.035,
                        t0 + 0.35 * d,
                        t1 - if next_unvoiced { 0.0 } else { 0.055 },
                        t1 + if next_unvoiced { 0.05 } else { 0.018 },
                    ],
                    0.24,
                );
            } else {
                c.bump(
                    OPENING,
                    [t0 - 0.03, t0 + 0.4 * d, t1 - 0.04, t1 + 0.02],
                    0.055,
                );
            }
        }
        "CH" | "JH" => {
            let closure = d * if p == "CH" { 0.55 } else { 0.60 };
            c.tip(t0 - 0.12, t0 - 0.04, 13.6, 0.48);
            c.bump(
                TIP_CLOSE,
                [
                    t0 - 0.080,
                    t0 + 0.012,
                    t0 + closure - 0.003,
                    t0 + closure + 0.012,
                ],
                -0.18,
            );
            c.bump(
                TIP_CLOSE,
                [t0 + closure - 0.010, t0 + closure, t1 - 0.012, t1 + 0.110],
                if p == "CH" { 0.40 } else { 0.43 },
            );
            c.postalveolar_body();
            if p == "CH" {
                c.bump(
                    OPENING,
                    [
                        t0 - 0.012,
                        t0 + (closure * 0.9).max(0.03),
                        t1 - 0.055,
                        t1 + 0.018,
                    ],
                    0.24,
                );
            } else {
                c.voiced_stop(closure);
                c.stop_voicing(closure);
                c.bump(
                    OPENING,
                    [
                        t0 + closure - 0.01,
                        t0 + closure + 0.02,
                        t1 - 0.04,
                        t1 + 0.02,
                    ],
                    0.055,
                );
            }
        }
        "ZH" | "SH" => {
            c.tip(t0 - 0.12, t0 - 0.03, 13.5, 0.5);
            c.bump(
                TIP_CLOSE,
                [t0 - 0.085, t0 + 0.022, t1 - 0.012, t1 + 0.120],
                if p == "ZH" { 0.43 } else { 0.40 },
            );
            c.postalveolar_body();
            if p == "ZH" {
                c.bump(
                    OPENING,
                    [t0 - 0.03, t0 + 0.4 * d, t1 - 0.04, t1 + 0.02],
                    0.055,
                );
                c.voice(0.85);
            } else {
                c.bump(
                    OPENING,
                    [t0 - 0.035, t0 + 0.35 * d, t1 - 0.055, t1 + 0.018],
                    0.24,
                );
            }
        }
        "F" | "V" => {
            c.bump(
                LIP_TEETH,
                [
                    t0 - if after_d { 0.006 } else { 0.075 },
                    t0 + 0.016,
                    t1 - 0.012,
                    t1 + 0.10,
                ],
                if p == "F" { 0.27 } else { 0.40 },
            );
            c.body(&[(J, 0.12)], 0.05, 0.3);
            if p == "F" {
                c.bump(
                    OPENING,
                    [
                        t0 - if after_d { 0.0 } else { 0.035 },
                        t0 + 0.35 * d,
                        t1 - 0.05,
                        t1 + 0.018,
                    ],
                    0.22,
                );
            } else {
                c.bump(
                    OPENING,
                    [t0 - 0.03, t0 + 0.4 * d, t1 - 0.04, t1 + 0.02],
                    0.035,
                );
                c.voice(0.85);
            }
        }
        "DH" | "TH" => {
            c.tip(t0 - 0.10, t0 - 0.03, 15.25, 0.2);
            c.bump(
                TIP_CLOSE,
                [t0 - 0.075, t0 + 0.012, t1 - 0.010, t1 + 0.10],
                0.38,
            );
            c.body(&[(J, 0.14), (X, vowel[X].max(0.2))], 0.05, 0.3);
            c.bump(
                OPENING,
                [t0 - 0.03, t0 + 0.4 * d, t1 - 0.035, t1 + 0.02],
                0.03,
            );
            c.voice(0.60);
        }
        _ => {}
    }
    if matches!(p, "HH" | "WH") {
        c.bump(
            OPENING,
            [t0 - 0.05, t0 + 0.45 * d, t1 - 0.03, t1 + 0.035],
            0.13,
        );
    }
    if p == "L" {
        if onset {
            c.body(
                &[
                    (X, vowel[X] * 0.35 - 0.05),
                    (Y, vowel[Y] * 0.4 + 0.12),
                    (J, vowel[J].min(0.30)),
                ],
                0.05,
                0.4,
            );
        } else {
            let target = voice.shape("LD")?.posture;
            c.body(&[X, Y, TR, J].map(|k| (k, target[k])), 0.09, 0.45);
        }
        c.tip(t0 - 0.12, t0 - 0.03, 14.5, 0.35);
        c.bump(
            TIP_CLOSE,
            [
                t0 - 0.085,
                t0 + if onset { 0.015 } else { 0.045 },
                t1 - 0.008,
                t1 + 0.11,
            ],
            if onset { 0.45 } else { 0.55 },
        );
        c.bump(LATERAL, [t0 - 0.05, t0 + 0.02, t1 - 0.02, t1 + 0.04], 0.6);
    }
    if p == "R" {
        let shape = voice.shape(if onset { "R" } else { "ER" })?.posture;
        let targets: Vec<_> = BODY
            .into_iter()
            .filter(|&k| onset || k != LA)
            .map(|k| (k, shape[k]))
            .collect();
        c.body(
            &targets,
            if onset { 0.07 } else { 0.12 },
            if onset { 0.4 } else { 0.6 },
        );
    }
    if matches!(p, "W" | "WH" | "Y") {
        let shape = voice.shape(if p == "Y" { "Y" } else { "W" })?.posture;
        c.body(
            &BODY.map(|k| (k, shape[k])),
            if p == "Y" { 0.06 } else { 0.07 },
            0.4,
        );
    }
    Ok(())
}
