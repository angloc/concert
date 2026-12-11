//! Acoustic calibration of a singer from its definition and resolved posture priors.
pub mod tract;
use concert_voice::Random;
use serde_json::{Value, json};
pub const ART: [&str; 10] = ["J", "X", "Y", "TR", "TT", "BP", "LA", "LP", "LH", "EP"];
const STEP: [f64; 10] = [0.25, 0.35, 0.35, 0.35, 0.30, 0.8, 0.35, 0.30, 0.3, 0.10];
pub const LIMITS: [(f64, f64); 10] = [
    (0.02, 1.),
    (-1.15, 1.25),
    (-0.7, 1.1),
    (-0.55, 0.8),
    (0., 1.35),
    (11.2, 14.2),
    (0.4, 2.8),
    (-0.45, 1.),
    (-0.4, 0.5),
    (-0.18, 0.25),
];
fn round(v: f64, d: i32) -> f64 {
    let f = 10f64.powi(d);
    (v * f).round_ties_even() / f
}
fn simplex(cost: impl Fn(&[f64]) -> f64, initial: Vec<f64>, steps: &[f64]) -> (Vec<f64>, f64) {
    let n = initial.len();
    let mut points = vec![(cost(&initial), initial.clone())];
    for (i, step) in steps.iter().enumerate() {
        let mut v = initial.clone();
        v[i] += step;
        points.push((cost(&v), v));
    }
    for _ in 0..420 {
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        if points[n].0 - points[0].0 < 1e-6 {
            break;
        }
        let center: Vec<_> = (0..n)
            .map(|i| points[..n].iter().map(|v| v.1[i]).sum::<f64>() / n as f64)
            .collect();
        let worst = &points[n].1;
        let reflect: Vec<_> = center.iter().zip(worst).map(|(a, b)| 2. * a - b).collect();
        let r = cost(&reflect);
        if r < points[0].0 {
            let extend: Vec<_> = center
                .iter()
                .zip(worst)
                .map(|(a, b)| 3. * a - 2. * b)
                .collect();
            let e = cost(&extend);
            points[n] = if e < r { (e, extend) } else { (r, reflect) };
        } else if r < points[n - 1].0 {
            points[n] = (r, reflect);
        } else {
            let contract: Vec<_> = center
                .iter()
                .zip(worst)
                .map(|(a, b)| 0.5 * (a + b))
                .collect();
            let c = cost(&contract);
            if c < points[n].0 {
                points[n] = (c, contract);
            } else {
                let (best, others) = points.split_first_mut().unwrap();
                for (value, vertex) in others {
                    for (x, y) in vertex.iter_mut().zip(&best.1) {
                        *x = 0.5 * (*x + y);
                    }
                    *value = cost(vertex);
                }
            }
        }
    }
    let (e, p) = points
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap();
    (p, e)
}
pub fn fit_sound(profile: &Value, targets: &Value, name: &str) -> Result<Value, String> {
    let scale = round(
        profile["tract_length_cm"]
            .as_f64()
            .ok_or("Missing tract length")?
            / 16.3,
        12,
    );
    let contour = contour(profile)?;
    let geom = tract::Geometry::new(&contour);
    let entry = &targets[name];
    let mut prior = [0.; 10];
    for (i, key) in ART.iter().enumerate() {
        prior[i] = entry["prior"][key]
            .as_f64()
            .filter(|n| (LIMITS[i].0..=LIMITS[i].1).contains(n))
            .ok_or("Invalid posture prior")?;
    }
    let mut targets = [0.; 4];
    for (i, t) in targets.iter_mut().enumerate() {
        *t = round(
            entry["formants"][i]
                .as_f64()
                .filter(|v| *v > 0.)
                .ok_or("Missing formant")?
                * scale,
            6,
        );
    }
    let mut keys = vec![0, 1, 2, 3, 6, 7];
    if matches!(name, "ER" | "R") {
        keys.extend([4, 5]);
    }
    if matches!(name, "IY" | "Y" | "AO" | "OR" | "UW" | "O" | "W") {
        keys.push(8);
    }
    let cost = |v: &[f64]| {
        let mut art = prior;
        let mut penalty = 0.;
        for (&i, &given) in keys.iter().zip(v) {
            let (lo, hi) = LIMITS[i];
            let x = given.clamp(lo, hi);
            penalty += ((given - x) / STEP[i]).powi(2) * 4.;
            penalty += (if i == 0 { 0.05 } else { 0.022 }) * ((x - prior[i]) / STEP[i]).powi(2);
            art[i] = x;
        }
        let f = geom.peaks(&art, 40., 4600.);
        if f.len() < 4 {
            return 60. + penalty;
        }
        let d: f64 = f
            .iter()
            .zip(targets)
            .zip([320., 260., 130., 22.])
            .map(|((p, t), w)| w * (p[0] / t).ln().powi(2))
            .sum();
        d * 10. + penalty
    };
    let steps: Vec<_> = keys.iter().map(|&i| STEP[i] * 0.6).collect();
    let mut rng = Random::seeded(crc32fast::hash(name.as_bytes()) & 0xffff);
    let (best, error) = (0..5)
        .map(|trial| {
            let init = keys
                .iter()
                .map(|&i| {
                    prior[i]
                        + if trial == 0 {
                            0.
                        } else {
                            rng.normal() * 0.5 * STEP[i]
                        }
                })
                .collect();
            simplex(cost, init, &steps)
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap();
    let mut a = prior;
    for (i, x) in keys.into_iter().zip(best) {
        a[i] = x.clamp(LIMITS[i].0, LIMITS[i].1);
    }
    let peaks: Vec<_> = geom
        .peaks(&a, 20., 5200.)
        .into_iter()
        .map(|[f, b, h]| [round(f, 0), round(b, 0), round(h, 1)])
        .collect();
    let art: serde_json::Map<_, _> = ART
        .iter()
        .zip(a)
        .map(|(k, v)| (k.to_string(), json!(round(v, 4))))
        .collect();
    Ok(json!({"art":art,"F":peaks,"target":entry["formants"],"cost":round(error,4)}))
}
pub fn contour(profile: &Value) -> Result<Vec<(f64, f64)>, String> {
    let Some(points) = profile.get("tract_area_cm2") else {
        return Ok(vec![]);
    };
    let points: Vec<_> = serde_json::from_value(points.clone()).map_err(|e| e.to_string())?;
    if points.first().map(|&(x, _)| x) != Some(0.)
        || points.last().map(|&(x, _)| x) != Some(1.)
        || points.windows(2).any(|p| p[0].0 >= p[1].0)
        || points.iter().any(|&(_, a)| a <= 0.)
    {
        return Err("Invalid tract contour".into());
    }
    Ok(points)
}
pub const SOUNDS: [&str; 20] = [
    "IY", "IH", "EY", "EH", "AE", "A", "AA", "AO", "OR", "AH", "AX", "UH", "UW", "O", "ER", "R",
    "L", "LD", "W", "Y",
];
pub fn compile(profile: &Value, targets: &Value) -> Result<Vec<u8>, String> {
    let mut bytes = b"CSV1".to_vec();
    for name in SOUNDS {
        let s = fit_sound(profile, targets, name)?;
        for (key, (lo, _)) in ART.into_iter().zip(LIMITS) {
            let val = (s["art"][key].as_f64().unwrap() * 10000.).round() as i32
                - (lo * 10000.).round() as i32;
            bytes.extend(
                u16::try_from(val)
                    .map_err(|_| "Invalid fitted coordinate")?
                    .to_le_bytes(),
            );
        }
        let hz = s["F"][0][0]
            .as_f64()
            .filter(|v| (1.0..=5200.).contains(v))
            .ok_or("Missing fitted resonance")?;
        bytes.extend((hz as u16).to_le_bytes());
    }
    Ok(bytes)
}
