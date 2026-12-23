//! Resolve the profile and anchored persona before assembling the voice request.
//! The reference is concert.diction.singer.load and concert.voice.persona.
use super::tracks::rounded;
use serde_json::Value;

pub(super) struct Singer {
    pub settings: Value,
    pub register: [f64; 3],
    pub seed: u32,
    offsets: [f64; 3],
}

impl Singer {
    pub fn resolve(profile: &Value, persona: &Value, index: usize) -> Result<Self, String> {
        let mut settings = profile["model_defaults"].clone();
        if settings.is_null() {
            settings = serde_json::json!({});
        }
        if !settings.is_object() {
            return Err("invalid singer defaults".into());
        }
        let control = |key: &str| persona["controls"][key].as_f64().unwrap_or_default();
        let [age, air, tension, light, steady] =
            ["age", "breathiness", "tension", "lightness", "steadiness"].map(control);
        let base = |key: &str, default| profile["model_defaults"][key].as_f64().unwrap_or(default);
        let scale = rounded(
            profile["tract_length_cm"]
                .as_f64()
                .ok_or("missing tract length")?
                / 16.3,
            12,
        );
        let breath = profile["breath_noise_ratio"].as_f64().unwrap_or(0.75);
        for (key, value) in [
            ("nv", breath + 0.25 * age + 0.55 * air),
            ("nu", base("nu", 0.55) + 0.15 * air),
            ("K", scale + 0.02 * age - 0.07 * light),
            ("rd", base("rd", 0.) + 0.35 * age - 0.7 * tension),
            ("flut", base("flut", 11.) + 26. * age - 4. * steady),
            ("jit", base("jit", 1.1) + 1.5 * age - 0.4 * steady),
            ("shim", base("shim", 1.5) + 1.6 * age - 0.5 * steady),
            ("aflut", 1.3 * age + 0.4 * steady),
            ("xam", 0.6 * age),
            ("xvib", 0.11 * age),
        ] {
            settings[key] = rounded(value, 12).into();
        }
        if let Some(overrides) = persona["voice"].as_object() {
            settings.as_object_mut().unwrap().extend(overrides.clone());
        }
        let offsets = if let Some(tracks) = persona.get("tracks") {
            serde_json::from_value(tracks.clone()).map_err(|_| "invalid persona tracks")?
        } else {
            [
                -0.4 * age - 2. * light,
                0.1 * age + 0.3 * air,
                -0.05 * age + 0.18 * tension,
            ]
        };
        let delta = profile["register_rd_delta"].as_f64().unwrap_or_default();
        let register = if delta == 0. {
            [0.; 3]
        } else {
            let zone = &profile["register_transitions_midi"][0];
            let [Some(low), Some(high)] = [zone[0].as_f64(), zone[1].as_f64()] else {
                return Err("missing register transition".into());
            };
            [low, high, delta]
        };
        let seed = profile["variation_seed"]
            .as_u64()
            .unwrap_or_default()
            .checked_add(7000 + 13 * index as u64)
            .and_then(|n| u32::try_from(n).ok())
            .ok_or("invalid variation seed")?;
        Ok(Self {
            settings,
            register,
            seed,
            offsets,
        })
    }
    pub fn shape(&self, [pitch, mut level, tension, mut breath]: [f64; 4]) -> [f64; 4] {
        let [db, br, tn] = self.offsets;
        if level > -50. {
            level += db
        }
        if pitch > 60. {
            breath = (breath + br).min(0.95)
        }
        [pitch, level, (tension + tn).max(0.05), breath]
    }
}
