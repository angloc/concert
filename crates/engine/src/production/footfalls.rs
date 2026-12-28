//! Place performance-wide effects once, independently of cast and transposition.
use super::{Map, Packet, SR, filter};
use crate::expression::quarters;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    at_quarters: Value,
    #[serde(default)]
    offset_seconds: f64,
    weight: f64,
}

#[derive(Deserialize)]
struct Model {
    modes: [[f64; 5]; 4],
    grass: [(String, f64, f64); 2],
    soil: [(String, f64, f64); 2],
}

pub(super) fn packet(value: &Value, map: &Map, frames: u32) -> Result<Option<Packet>, String> {
    let steps: Vec<Step> =
        serde_json::from_value(value.clone()).map_err(|e| format!("footfalls: {e}"))?;
    if steps.is_empty() {
        return Ok(None);
    }
    let model: Model =
        serde_json::from_str(include_str!("../../../../src/concert/band/footfalls.json"))
            .expect("bundled footfall model");
    let mut packet = Packet(b"FT01".to_vec());
    packet.words(&[frames]);
    for mode in model.modes {
        packet.numbers(&mode);
    }
    for (kind, hz, q) in model.grass.into_iter().chain(model.soil) {
        let sign = match kind.as_str() {
            "bp" => 0.,
            "lp" => 1.,
            "hp" => -1.,
            _ => return Err("unknown footfall filter".into()),
        };
        filter(&mut packet, [hz, q], sign)?;
    }
    for (i, step) in steps.into_iter().enumerate() {
        let beat = quarters(&step.at_quarters)
            .ok()
            .flatten()
            .ok_or_else(|| format!("footfalls[{i}].at_quarters needs a number or fraction"))?;
        // The effects clock retains twelve places before adding the offset.
        let seconds: f64 = format!("{:.12}", map.at(beat))
            .parse()
            .expect("formatted seconds");
        let start = (seconds + step.offset_seconds - 0.012) * SR;
        packet.words(&[start as i32 as u32]);
        packet.numbers(&[step.weight]);
    }
    Ok(Some(packet))
}
