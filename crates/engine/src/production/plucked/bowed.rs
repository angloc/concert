//! Resolve a solo bow at 441 control points per second. Pizzicato uses
//! the ordinary pluck packet and contributes no bow pressure.
use super::super::player::Playing;
use super::{Event, Instrument, Packet, Pluck, SR, filter, modes, smooth};
use concert_voice::Random;
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    f64::consts::{FRAC_PI_4, TAU},
    sync::LazyLock,
};

#[derive(Deserialize)]
pub(in crate::production) struct Profile {
    body: String,
    body_scale: Option<f64>,
    #[serde(default)]
    bow: Bow,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Bow {
    friction_noise: Option<f64>,
    player: Player,
    filter: Filter,
    register_voicing: Option<Register>,
}
#[derive(Default, Deserialize)]
struct Player {
    finger_transition: Option<f64>,
    force_scale: Option<f64>,
}
#[derive(Default, Deserialize)]
struct Filter {
    brightness: Option<f64>,
    hiss: Option<f64>,
}
#[derive(Deserialize)]
struct Register {
    start_hz: f64,
    width_hz: f64,
    distance_reduction: f64,
    brightness_boost: f64,
}
#[derive(Deserialize)]
struct Body {
    filters: [f64; 3],
    modes: Vec<[f64; 3]>,
}
static BODIES: LazyLock<BTreeMap<String, Body>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../model/bowed.json")).expect("bundled string bodies")
});

impl Profile {
    pub(super) fn packet(
        &self,
        playing: &Playing,
        frames: u32,
        shift: f64,
        instrument: &Instrument,
        pick: &Pluck,
    ) -> Result<Packet, String> {
        let events = &playing.notes;
        let body = BODIES.get(&self.body).ok_or("invalid bowed body")?;
        let scale = self.body_scale.unwrap_or(1.);
        if !(0.5..=1.5).contains(&scale) {
            return Err("invalid body_scale".into());
        }
        let mut p = Packet(b"BOW1".to_vec());
        let count = events.iter().filter(|e| e.stroke.is_none()).count();
        let angle = (1. + playing.pan) * FRAC_PI_4;
        p.numbers(&[0.16, playing.gain * angle.cos(), playing.gain * angle.sin()]);
        p.words(&[frames, count as u32, body.modes.len() as u32, 0]);
        let [hp, lo, hi] = body.filters.map(|f| f * scale);
        filter(&mut p, [hp, 0.7], -1.)?;
        filter(&mut p, [lo, 0.6], -1.)?;
        filter(&mut p, [hi, 0.6], 1.)?;
        let bank: Vec<_> = body
            .modes
            .iter()
            .map(|&[f, q, g]| [f * scale, q, g, 0.])
            .collect();
        modes(&mut p, &bank)?;
        let transpose = shift + instrument.tuning_cents / 100.;
        for (i, e) in events.iter().enumerate() {
            let f = frequency(e, transpose);
            if !(24.0..=3000.).contains(&f) {
                return Err("pitch outside bowed waveguide range".into());
            }
            if e.stroke.is_none() {
                e.write(
                    &mut p,
                    playing.seed.wrapping_add(i as u32),
                    shift,
                    instrument,
                    pick,
                );
            }
        }
        let bow = &self.bow;
        let noise = bow
            .friction_noise
            .unwrap_or(if playing.section { 0.052 } else { 0.03 });
        let hiss = bow.filter.hiss.unwrap_or(0.15);
        if noise < 0. || hiss < 0. {
            return Err("invalid bow noise".into());
        }
        p.words(&[playing.seed, (playing.pan * 13.) as i32 as u32]);
        p.numbers(&[noise, hiss]);
        // Low shelf followed by two presence peaks, as in bowed.radiate.
        for (hz, q, db, shelf) in [
            (250., 0.6, 3., true),
            (350., 0.8, 1.2, false),
            (1000., 0.7, -2.8, false),
        ] {
            let w = TAU * hz * scale / SR;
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
        bow.controls(&mut p, playing, frames, transpose)?;
        Ok(p)
    }
}

fn frequency(e: &Event, shift: f64) -> f64 {
    440. * 2f64.powf((f64::from(e.midi) + shift - 69.) / 12.)
}

impl Bow {
    fn controls(
        &self,
        p: &mut Packet,
        playing: &Playing,
        frames: u32,
        shift: f64,
    ) -> Result<(), String> {
        let events = &playing.notes;
        let transition = self.player.finger_transition.unwrap_or(0.035);
        let pressure = self.player.force_scale.unwrap_or(1.);
        let brightness = self.filter.brightness.unwrap_or(1.);
        if transition <= 0. {
            return Err("invalid bow.player.finger_transition".into());
        }
        if pressure <= 0. {
            return Err("invalid bow.player.force_scale".into());
        }
        if brightness <= 0. {
            return Err("invalid bow.filter.brightness".into());
        }
        if let Some(r) = &self.register_voicing
            && (r.start_hz <= 0.
                || r.width_hz <= 0.
                || !(0.0..1.).contains(&r.distance_reduction)
                || r.brightness_boost < 0.)
        {
            return Err("invalid bow.register_voicing".into());
        }
        let mut random = Random::seeded(playing.seed);
        let rate = TAU * (4.7 + 0.8 * random.uniform()) / 441.;
        let mut phase = TAU * random.uniform();
        let (detune, arm) = if playing.section {
            (
                2f64.powf((random.normal() * 4.).clamp(-12., 12.) / 1200.),
                1. + 0.12 * random.normal().clamp(-2., 2.),
            )
        } else {
            (1., 1.)
        };
        let mut current = 0;
        let mut sign = 1.;
        let mut last = 0.;
        let mut wobble = 0.;
        let mut motion = 0.;
        let mut joined = false;
        let mut join_next = false;
        let mut from = 0.;
        for block in 0..frames.div_ceil(100) {
            let t = f64::from(block) / 441.;
            while current < events.len() && t >= events[current].time {
                let note = &events[current];
                joined = join_next;
                join_next = false;
                if let Some(bow) = note.stroke {
                    if !joined {
                        last = 0.;
                        sign = if bow.direction == 0. {
                            -sign
                        } else {
                            bow.direction
                        };
                    } else {
                        from = frequency(&events[current - 1], shift);
                    }
                    join_next = events.get(current + 1).is_some_and(|n| note.joins(n));
                }
                current += 1;
            }
            phase += rate;
            let (mut f, mut speed, mut env, mut level) = (220., 0., 0., 0.);
            if current > 0 {
                let note = &events[current - 1];
                let x = t - note.time;
                let d = note.duration;
                if let Some(bow) = note.stroke
                    && (x < d || join_next)
                {
                    let (attack, release): (f64, f64) = if bow.short {
                        (0.05, 0.08)
                    } else {
                        (0.17, 0.22)
                    };
                    let attack = bow.controls.att.unwrap_or(attack * arm);
                    let release = bow.controls.rel.unwrap_or(release * arm);
                    env = if joined {
                        1.
                    } else {
                        smooth(x / attack.min(d * 0.45))
                    };
                    if !join_next {
                        env *= smooth((d - x) / release.min(d * 0.6));
                    }
                    f = frequency(note, shift);
                    if joined {
                        f = from
                            + (f - from)
                                * smooth(x / transition.max(bow.controls.port.unwrap_or_default()));
                    }
                    if !bow.open {
                        f *= detune
                            * 2f64.powf(
                                bow.controls.vib.unwrap_or(32.)
                                    * phase.sin()
                                    * smooth((x - 0.28) / 0.6)
                                    / 1200.,
                            );
                    }
                    wobble += 0.03 * (random.normal() - wobble);
                    let u = x / d;
                    let dynamic = if let Some([a, b, c]) = bow.controls.dynamics {
                        if u < 0.5 {
                            a + (b - a) * smooth(2. * u)
                        } else {
                            b + (c - b) * smooth(2. * u - 1.)
                        }
                    } else {
                        note.velocity * (0.8 + 0.2 * smooth(1. - (2. * u - 1.).abs()))
                    };
                    level = dynamic * (1. + 0.16 * wobble);
                    if env > 0. {
                        speed = sign * (0.016 + 0.125 * level.powf(1.25)) * (0.25 + 0.75 * env);
                    }
                }
            }
            motion += 0.04 * (random.normal() - motion);
            let force =
                (0.52 + 0.07 * level + 0.02 * motion) * (0.0025 + speed.abs()) / 0.046 * pressure;
            let mut beta = 0.092 * (1. + 0.10 * (1. - level) + 0.05 * motion);
            let mut light = brightness;
            if let Some(r) = &self.register_voicing {
                let amount = smooth((f - r.start_hz) / r.width_hz);
                beta *= 1. - r.distance_reduction * amount;
                light *= 1. + r.brightness_boost * amount;
            }
            let effort = level * env;
            let cutoff = (1200.
                * (2800_f64 / 1200.).powf(effort.clamp(0., 1.))
                * (f / 190.).max(1.).powf(0.6)
                * light)
                .min(6500.);
            let w = TAU * f / SR;
            let period = SR / f - (0.55 * w.sin()).atan2(1. - 0.55 * w.cos()) / w - 1.75;
            let bridge = (beta * SR / f).max(1.);
            let stroke = if last * speed <= 0. { speed } else { 0. };
            p.numbers(&[
                period - bridge,
                bridge,
                speed,
                force,
                1. - (-TAU * cutoff / SR).exp(),
                env.powf(0.85),
                stroke,
                effort,
            ]);
            last = speed;
        }
        Ok(())
    }
}
