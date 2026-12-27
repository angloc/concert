//! The default 200 Hz pitch, level, tension and breath model in perform.tracks.
use super::{Note, Random, Segment, Voice};

fn smooth(x: f64) -> f64 {
    let x = x.clamp(0., 1.);
    x * x * x * (x * (6. * x - 15.) + 10.)
}
pub(super) fn dynamic([a, b, c, peak]: [f64; 4], t: f64) -> f64 {
    if t < peak {
        a + (b - a) * smooth(t / peak)
    } else {
        b + (c - b) * smooth((t - peak) / (1. - peak))
    }
}
pub(super) fn rounded(x: f64, places: usize) -> f64 {
    format!("{x:.places$}").parse().expect("formatted float")
}

#[derive(Clone, PartialEq)]
pub(crate) struct Clock {
    random: Random,
    drift: Vec<f64>,
    wobble: Vec<f64>,
}
impl Clock {
    pub(crate) fn new(duration: f64, voice: &Voice) -> Self {
        let n = (duration * 200.) as usize + 1;
        let mut random = Random::seeded(5).independent_blocks(voice.independent_variation());
        let drift = random.walk(n, 0.012, 0.03, 1.6);
        let wobble = random.walk(n, 0.03, 0.06, 2.2);
        Self {
            random,
            drift,
            wobble,
        }
    }
    // Reserve the original draws for the next phrase, even if an edit adds
    // a vibrato onset or changes which notes are long enough for vibrato.
    pub(crate) fn mapped_controls(
        &mut self,
        req: &Voice,
        written: &[Note],
        notes: &[Note],
        segments: &[Segment],
        line: &crate::expression::Line,
    ) -> Result<Vec<[f64; 4]>, String> {
        let before = self.random.clone();
        self.vibrato(req, written, None);
        let after = std::mem::replace(&mut self.random, before);
        let controls = self.controls(req, notes, segments, Some(line));
        self.random = after;
        controls
    }

    #[allow(clippy::approx_constant)]
    fn vibrato(
        &mut self,
        req: &Voice,
        notes: &[Note],
        line: Option<&crate::expression::Line>,
    ) -> Vec<[f64; 5]> {
        let range =
            |key: &str, i: usize, default: f64| req.profile[key][i].as_f64().unwrap_or(default);
        let mut uniform = |a: f64, b: f64| a + (b - a) * self.random.uniform();
        let mut vibrato = Vec::new();
        for (k, nt) in notes.iter().enumerate() {
            let d = notes
                .get(k + 1)
                .map_or(nt.duration, |next| next.time - nt.time);
            uniform(4.9, 5.5);
            let phase = uniform(0., 6.28);
            let low = range("vibrato_extent_cents", 0, 10.);
            let high = range("vibrato_extent_cents", 1, 42.);
            let ext = if d > 0.62 {
                (low / 100. + (high - low) / 100. * req.arc[1]) * uniform(0.75, 1.2)
            } else {
                0.
            };
            let onset = uniform(0.16, 0.46);
            let rate = uniform(
                range("vibrato_rate_hz", 0, 4.7),
                range("vibrato_rate_hz", 1, 5.8),
            );
            let [ext, onset] = line
                .and_then(|l| l.syllables[k].vibrato)
                .unwrap_or([ext, onset]);
            vibrato.push([d, phase, ext, onset, rate]);
        }
        vibrato
    }

    #[allow(clippy::approx_constant)] // The performance model specifies its phase coefficients to these precisions.
    pub(crate) fn controls(
        &mut self,
        req: &Voice,
        notes: &[Note],
        segments: &[Segment],
        line: Option<&crate::expression::Line>,
    ) -> Result<Vec<[f64; 4]>, String> {
        const EDGE: f64 = 0.15;
        const SPAN: f64 = 1. - 2. * EDGE;
        if let Some(line) = line {
            for (note, setting) in notes.iter().zip(&line.syllables) {
                if setting.slide != 0.
                    && setting.slide.abs() * 1.5
                        > SPAN
                            * note.duration
                            * req.profile["agility_semitones_per_second"]
                                .as_f64()
                                .ok_or("missing singer agility")?
                {
                    return Err(format!(
                        "{}: pitch slide exceeds singer agility",
                        setting.anchor
                    ));
                }
            }
        }
        let colour = line.map_or([0.5, 0.5], |l| l.colour);
        let scoop = line.map_or(0.70, |l| l.arc[4]);
        let fall = line.map_or(0.45, |l| l.arc[5]);
        let high_loud = line.map_or(0.18, |l| l.high_loud);
        let vibrato = self.vibrato(req, notes, line);
        let Self { drift, wobble, .. } = self;
        let n = drift.len();
        let start = segments[0].t0 - 0.02;
        let end = segments.last().unwrap().t1;
        let high = notes
            .iter()
            .map(|n| n.midi)
            .fold(f64::NEG_INFINITY, f64::max);
        // Keep the written fraction of the arch before the final syllable.
        // An ending edit may change its slope after that attack only.
        let first = notes[0].time;
        let last = notes.last().unwrap();
        let anchor = line
            .filter(|_| req.independent_variation() && last.time > first)
            .map(|l| {
                let final_syllable = l.syllables.last().unwrap();
                let body = final_syllable.quarter - l.syllables[0].quarter;
                body / (body + final_syllable.duration)
            });
        let progress = |t: f64| match anchor {
            Some(at) if t < last.time => at * (t - first) / (last.time - first),
            Some(at) => at + (1. - at) * (t - last.time) / last.duration,
            None => (t - first) / (last.time + last.duration - first),
        };
        let mut rows = vec![[0., -60., 0.4, 0.4]; n];
        let mut k = 0;
        for i in (start * 200.) as usize..=(((end + 0.03) * 200.) as usize).min(n - 1) {
            let t = i as f64 / 200.;
            while k + 1 < notes.len() && t >= notes[k + 1].time - 0.10 {
                k += 1;
            }
            let nt = &notes[k];
            let x = t - nt.time;
            let [d, phase, ext, onset, rate] = vibrato[k];
            let before = &notes[k.saturating_sub(1)];
            let previous = if k == 0 {
                nt.midi
            } else {
                before.continuations.last().map_or(before.midi, |n| n.1)
            };
            let interval = nt.midi - previous;
            let mut m = if k == 0 {
                nt.midi - scoop * (1. - smooth((x + 0.10) / 0.22))
            } else {
                let w = (0.080 + 0.011 * interval.abs()).min(0.16);
                previous + interval * smooth((t - (nt.time - 0.62 * w)) / w)
            };
            if interval >= 3. {
                m += 0.26 * (-((x - 0.085) / 0.045).powi(2)).exp();
            }
            if interval <= -3. {
                m -= 0.16 * (-((x - 0.085) / 0.05).powi(2)).exp();
            }
            let mut pitch = nt.midi;
            for &(onset, next) in &nt.continuations {
                m += (next - pitch) * smooth((t - onset + 0.035) / 0.070);
                pitch = next;
            }
            let e = ext * smooth((x - onset) / 0.5) * (1. - 0.75 * smooth((x - d + 0.30) / 0.28));
            let r = rate * (1. - 0.06 * smooth((x - d * 0.6) / (d * 0.4 + 0.01)));
            m += e * (phase + 6.2832 * r * x).sin() - fall * smooth((t - (end - 0.16)) / 0.18)
                + drift[i];
            if let Some(setting) = line.map(|l| &l.syllables[k])
                && setting.slide != 0.
            {
                m += setting.slide * smooth((x / nt.duration - EDGE) / SPAN);
            }
            let dy = nt.level.unwrap_or_else(|| dynamic(req.arc, progress(t)));
            let mut level = -13.5 * (1. - dy) + high_loud * (nt.midi - 57.) + nt.level_db;
            if d > 0.8 {
                let v = (x / d).clamp(0., 1.);
                let sw = if v < 0.45 {
                    (std::f64::consts::FRAC_PI_2 * v / 0.45).sin()
                } else {
                    (std::f64::consts::FRAC_PI_2 * (v - 0.45) / 0.55).cos()
                };
                level += 3. * sw - 1.5;
            }
            if nt.weak {
                level += if nt.midi == high { 1.5 } else { -2. };
            }
            level += wobble[i]
                - 10. * smooth((t - (end - 0.22)) / 0.22)
                - 14. * (1. - smooth((t - start) / 0.10));
            // Stress firms the attack without changing the written dynamic.
            // Emphasis shapes the sung level and colour once per syllable.
            let (mut firmness, mut air) = (0., 0.);
            if let Some(a) = nt.articulation {
                let envelope = smooth((x + 0.045) / 0.065) * (1. - smooth((x - d + 0.1) / 0.1));
                let attack = a.weight() * (1. - smooth(x / 0.16));
                level += 3. * envelope * a.focus();
                firmness = envelope * (0.10 * attack + 0.045 * a.focus());
                air = envelope * (0.055 * attack + 0.035 * a.focus());
            }
            let q = (dy - 0.45) * 0.55;
            rows[i] = [
                440. * 2f64.powf((m - 69.) / 12.),
                level,
                (colour[0] + q * 0.6 + firmness + wobble[i] * 0.02).clamp(0.05, 0.95),
                (colour[1] - q * 0.5 - air + 0.25 * smooth((t - (end - 0.35)) / 0.35))
                    .clamp(0.03, 0.95),
            ];
        }
        for g in segments.iter().filter(|g| {
            matches!(
                g.ph.as_str(),
                "B" | "D" | "D_DENTAL" | "G" | "V" | "Z" | "DH" | "ZH" | "JH"
            )
        }) {
            let c = (g.t0 + g.t1) / 2.;
            let w = (g.t1 - g.t0) * 0.6 + 0.02;
            for (i, row) in rows
                .iter_mut()
                .enumerate()
                .take(((c + 3. * w) * 200.) as usize)
                .skip(((c - 3. * w) * 200.) as usize)
            {
                row[0] *= 2f64.powf(-0.30 * (-((i as f64 / 200. - c) / w).powi(2)).exp() / 12.);
            }
        }
        // Keep the coda and the next onset. The gap between them has no
        // phonemes, but the continuous voice source still needs a release.
        for pair in segments.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            if a.syl == b.syl || !notes[a.syl].articulation.is_some_and(|s| s.release) {
                continue;
            }
            let gap = b.t0 - a.t1;
            if gap <= 0. {
                continue;
            }
            let fade = (gap / 3.).min(0.012);
            for (j, row) in rows
                .iter_mut()
                .enumerate()
                .take((b.t0 * 200.).ceil() as usize)
                .skip((a.t1 * 200.) as usize)
            {
                let time = j as f64 / 200.;
                let depth = smooth((time - a.t1).min(b.t0 - time) / fade);
                row[1] += (-100. - row[1]) * depth;
            }
        }
        for row in &mut rows {
            for (v, d) in row.iter_mut().zip([3, 2, 3, 3]) {
                *v = rounded(*v, d);
            }
        }
        Ok(rows)
    }
}
