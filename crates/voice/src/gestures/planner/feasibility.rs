//! Evaluate the same open-time, target-error and consonant floors as the reference planner.

use super::{
    Planner, Syllable, rounded,
    timing::{OFF_CLUSTER, ON_CLUSTER},
};
use crate::{
    curves::Performance,
    gestures::{
        BODY, DORSAL_CLOSE, LIP_CLOSE, LIP_TEETH, Role, Rules, Score, Segment, TIP_CLOSE, Voice,
    },
};

const CONSTRICTIONS: [usize; 4] = [TIP_CLOSE, DORSAL_CLOSE, LIP_CLOSE, LIP_TEETH];
const SCALE: [f64; 10] = [0.30, 0.30, 0.25, 0.35, 0.35, 0.35, 0.30, 0.80, 0.35, 0.10];

impl Planner {
    pub(super) fn assess(
        &self,
        segments: &[Segment],
        syllables: &[Syllable],
        voice: &Voice,
        rules: Rules,
        pitch: &Performance,
    ) -> Result<Vec<f64>, &'static str> {
        deficits(
            segments,
            syllables.len(),
            |i| syllables[i].carrier,
            |phone, coda| self.nominal(phone, coda),
            voice,
            rules,
            pitch,
        )
    }
}

pub(in crate::gestures) fn deficits(
    segments: &[Segment],
    count: usize,
    carrier: impl Fn(usize) -> bool,
    nominal: impl Fn(&str, bool) -> Result<f64, &'static str>,
    voice: &Voice,
    rules: Rules,
    pitch: &Performance,
) -> Result<Vec<f64>, &'static str> {
    let mut adjusted = segments.to_vec();
    let trajectory = Score::build(&mut adjusted, voice, rules, pitch)?;
    let mut deficits = vec![0.0; count];
    for (index, vowel) in adjusted.iter().enumerate() {
        if !vowel.nucleus() {
            continue;
        }
        let syllable = vowel.syllable as usize;
        let phones: Vec<_> = segments
            .iter()
            .filter(|s| s.syllable == vowel.syllable)
            .collect();
        let (time, error) = if carrier(syllable) {
            let carrier = phones
                .iter()
                .find(|s| s.role == Role::Coda)
                .ok_or("missing syllable carrier")?;
            let open = (1000.0 * (carrier.end - carrier.start)).round_ties_even();
            ((50.0 - open.max(0.0)).max(0.0) / 50.0, 0.0)
        } else {
            let (target, glide) = voice.vowel(vowel, adjusted.get(index + 1))?;
            let count = ((vowel.end - vowel.start) * 1000.0).round_ties_even() as usize;
            let times: Vec<_> = (0..count)
                .map(|j| vowel.start + (j as f64 + 0.5) / 1000.0)
                .collect();
            let middle = (vowel.start + vowel.end) / 2.0;
            let constrictions = CONSTRICTIONS.map(|k| trajectory.curves[k].sample(&times));
            let samples = BODY.map(|k| trajectory.curves[k].sample(&times));
            let mut best = [f64::INFINITY; 2];
            let mut open = 0;
            for (i, &t) in times.iter().enumerate() {
                if constrictions.iter().any(|track| track[i] < 1.0) {
                    continue;
                }
                open += 1;
                let tail = glide.is_some() && t >= middle;
                let goal = if tail { glide.unwrap() } else { target };
                let error = (BODY
                    .iter()
                    .enumerate()
                    .map(|(a, &k)| {
                        let error = (samples[a][i] - goal[k]) / SCALE[k];
                        error * error
                    })
                    .sum::<f64>()
                    / BODY.len() as f64)
                    .sqrt();
                let side = usize::from(tail);
                best[side] = best[side].min(error);
            }
            let error = best
                .into_iter()
                .filter(|x| x.is_finite())
                .map(|x| (rounded(x, 4) - 0.35).max(0.0) / 0.35)
                .sum::<f64>();
            ((50.0 - f64::from(open)).max(0.0) / 50.0, error)
        };
        let mut consonants = 0.0;
        for role in [Role::Onset, Role::Coda] {
            let cluster = phones.iter().filter(|s| s.role == role);
            let count = cluster.clone().count();
            let coda = role == Role::Coda;
            let factor = if coda { OFF_CLUSTER } else { ON_CLUSTER }[count.min(3)];
            for phone in cluster {
                let duration = rounded((phone.end - phone.start) * 1000.0, 1);
                let floor = rounded(nominal(&phone.phone, coda)? * factor * 0.70 * 1000.0, 1);
                consonants += (floor - duration).max(0.0) / floor;
            }
        }
        *deficits.get_mut(syllable).ok_or("missing syllable")? += time + error + consonants;
    }
    Ok(deficits)
}
