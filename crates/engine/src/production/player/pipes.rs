//! Resolve a chord into reeds and sample its pressure on the performed clock.
use super::super::{SR, filter, interp, midi_hz};
use super::{Map, Packet, Value, quarters};
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Deserialize)]
struct Model {
    formants: Vec<[f64; 3]>,
    low_pass_hz: f64,
    high_pass: [f64; 2],
    tilt: f64,
    partials: u32,
    limit_hz: f64,
}

static MODEL: LazyLock<Model> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../../src/concert/band/pipes.json"))
        .expect("bundled pipe bore")
});

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Controls {
    peak: Option<f64>,
    seed: Option<u32>,
    shape_quarters: Option<Vec<(Value, f64)>>,
}

pub(super) struct Drones<'a> {
    pub packet: Packet,
    voices: &'a [(usize, f64, f64)],
    shift: f64,
    seed: u32,
    map: &'a Map,
}

impl<'a> Drones<'a> {
    pub fn new(
        voices: &'a [(usize, f64, f64)],
        frames: u32,
        shift: f64,
        seed: u32,
        map: &'a Map,
    ) -> Result<Self, String> {
        if voices.is_empty() {
            return Err("missing pipe voices".into());
        }
        let mut packet = Packet(b"PIP1".to_vec());
        packet.words(&[
            frames,
            voices.len() as u32,
            MODEL.partials,
            MODEL.formants.len() as u32,
        ]);
        for row in &MODEL.formants {
            packet.numbers(row);
        }
        packet.numbers(&[MODEL.low_pass_hz, MODEL.tilt, MODEL.limit_hz]);
        filter(&mut packet, MODEL.high_pass, -1.)?;
        Ok(Self {
            packet,
            voices,
            shift,
            seed,
            map,
        })
    }

    pub fn chord(
        &mut self,
        pitches: &[(i16, f64)],
        beat: f64,
        [start, end]: [f64; 2],
        level: f64,
        data: Option<Value>,
        [displacement, detune_chord]: [f64; 2],
    ) -> Result<(), String> {
        let controls: Controls = data
            .map(serde_json::from_value)
            .transpose()
            .map_err(|e| e.to_string())?
            .unwrap_or_default();
        let duration = end - start;
        if !(1. / SR..=super::MAX_SECONDS).contains(&duration) {
            return Err("invalid drone duration".into());
        }
        let peak = controls.peak.unwrap_or(level);
        if !(0.0..=1.).contains(&peak) {
            return Err("invalid pipe peak".into());
        }
        let mut shape = vec![(0., 0.)];
        if let Some(points) = controls.shape_quarters {
            if points.is_empty() {
                return Err("empty shape_quarters".into());
            }
            for (offset, value) in points {
                let offset = quarters(&offset)?.ok_or("invalid shape_quarters offset")?;
                let seconds = self.map.at(beat + offset) - start;
                let time = crate::timing::rounded(seconds);
                if time <= shape.last().unwrap().0 || !(0.0..=1.).contains(&value) {
                    return Err(
                        "shape_quarters needs increasing times and pressure from 0 to 1".into(),
                    );
                }
                shape.push((time, value));
            }
        } else {
            shape.extend([(duration * 0.25, 1.), (duration, 0.)]);
        }
        let count = (duration * SR) as u32;
        self.packet.words(&[
            ((start + displacement) * SR) as i32 as u32,
            count,
            controls.seed.unwrap_or(self.seed),
        ]);
        self.seed = self.seed.wrapping_add(1);
        let mut notes: Vec<_> = pitches.iter().map(|p| p.0).collect();
        notes.sort_unstable();
        for (i, &(rank, detune, gain)) in self.voices.iter().enumerate() {
            let midi = notes
                .get(rank)
                .ok_or_else(|| format!("voices[{i}] needs chord pitch {rank}"))?;
            let hz = midi_hz(f64::from(*midi) + detune + self.shift + detune_chord);
            if !(0. < hz && hz <= MODEL.limit_hz) || gain < 0. {
                return Err(format!("invalid pipe voices[{i}]"));
            }
            self.packet.numbers(&[hz, gain]);
        }
        for j in 0..count.div_ceil(441) {
            self.packet
                .numbers(&[interp(&shape, f64::from(j) * 0.01) * peak]);
        }
        Ok(())
    }
}
