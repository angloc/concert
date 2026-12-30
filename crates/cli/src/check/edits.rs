//! Read the portable editor document and reuse the worker's performed preview.
use super::*;
use concert_engine::preview;
use std::error::Error;

// JavaScript serialises integral quarter positions without a decimal point.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(l, r)| same(l, r))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

// Bind all roles, including unedited singers, without embedding their scores.
pub(super) fn revision(report: &Value) -> Result<String, Box<dyn Error>> {
    let mut scores = std::collections::BTreeMap::new();
    for (role, voice) in fields(&report["structure"]["voices"]) {
        let digest = manifest::digest(&fs::read(path(&report["cast"][role]["score"]))?);
        scores.insert(role, (digest, &voice["catalogue"]));
    }
    Ok(manifest::digest(&serde_json::to_vec(&(
        &report["lead"],
        scores,
    ))?))
}

pub(super) fn audition(
    report: &Value,
    plan: &music::Plan,
    name: &str,
    index: usize,
    file: &Path,
) -> Result<(f64, Vec<f64>), Box<dyn Error>> {
    let doc: Value = serde_json::from_slice(&fs::read(file)?)?;
    let version = doc["version"].as_u64().ok_or("missing edit version")?;
    let root = doc["production"].as_str().ok_or("missing production")?;
    let lead = string(&report["lead"]);
    let structure = &report["structure"];
    let voices = &structure["voices"];
    let member = &report["cast"][name];
    let voice = &voices[name];
    let reference = |role: &str| {
        if role == lead {
            root.to_string()
        } else {
            format!("{root}#{role}")
        }
    };
    let source = |role: &str| {
        if role == lead {
            &doc
        } else {
            &doc["cast"][reference(role)]
        }
    };
    if version != 5 {
        return Err("unsupported edit version".into());
    }
    let bundled = doc.get("revision").is_some();
    if bundled {
        if doc["revision"] != revision(report)? || doc.get("score").is_some() {
            return Err("score revision changed".into());
        }
        if let Some(cast) = doc.get("cast") {
            for key in cast.as_object().ok_or("invalid cast")?.keys() {
                if !fields(voices).any(|(role, _)| role != lead && reference(role) == *key) {
                    return Err("unknown edited role".into());
                }
            }
        }
    } else {
        let mut expected = voices[lead]["catalogue"].clone();
        expected["production"] = json!(root);
        if name != lead || doc.get("cast").is_some() || !same(&expected, &doc["score"]) {
            return Err("saved score has changed".into());
        }
    }
    for (role, v) in fields(voices) {
        let data = source(role);
        if role != lead && doc["cast"].get(reference(role)).is_none() {
            continue;
        }
        if bundled && role == lead && data.get("lines").is_none() {
            continue;
        }
        for anchor in data["lines"]
            .as_object()
            .ok_or("missing edited lines")?
            .keys()
        {
            if !list(&v["catalogue"]["lines"])
                .iter()
                .any(|l| l["anchor"] == *anchor)
            {
                return Err(format!("unknown edited line {anchor}").into());
            }
        }
    }
    let line = list(&voice["catalogue"]["lines"])
        .get(index)
        .ok_or("unknown editor line")?;
    let anchor = string(&line["anchor"]);
    let (bar, beat) = anchor.rsplit_once(':').ok_or("invalid line anchor")?;
    let start = (
        bar.parse::<usize>()?,
        beat.parse::<concert_engine::score::Fraction>()?.as_f64(),
    );
    let edit = &source(name)["lines"][anchor];
    let starts = list(&line["notation"]["starts"]);
    let mut timing = Value::Null;
    if let Some(items) = edit.get("syllables") {
        let mut items = items.as_array().ok_or("invalid syllables")?.clone();
        if items.len() != starts.len() {
            return Err("wrong syllable count".into());
        }
        let mut last = -1.;
        let end = line["notation"]["beats"].as_f64().unwrap();
        for (i, item) in items.iter_mut().enumerate() {
            let fields = item.as_object_mut().ok_or("invalid syllable edit")?;
            let shift = fields
                .remove("shift")
                .unwrap_or(json!(0))
                .as_i64()
                .ok_or("invalid onset")?;
            if fields.keys().any(|key| key != "level") {
                return Err("unknown syllable edit".into());
            }
            let start = starts[i].as_f64().unwrap();
            let next = starts.get(i + 1).and_then(Value::as_f64).unwrap_or(end);
            let beat = start + (next - start) * shift as f64 / 12000.;
            item["beat"] = json!(beat);
            if beat < 0. || beat <= last || beat >= end {
                return Err("invalid syllable timing".into());
            }
            last = beat;
        }
        timing = json!({"syllables":items});
    }
    let (profile, compiled) = calibration(member)?;
    let performance = if name == lead {
        plan.performance.clone()
    } else if let Some(p) = member.get("performance") {
        serde_json::from_slice(&fs::read(path(p))?)?
    } else {
        json!({"format_version":1})
    };
    let mut request: preview::Preview = serde_json::from_value(json!({
        "abc":fs::read_to_string(path(&member["score"]))?,"voice":member["part"],
        "lexicon":plan.lexicon,"accent":serde_json::from_slice::<Value>(&fs::read(path(&member["accent"]))?)?,
        "compiled":[],"profile":profile,"transpose":plan.shift,"variation":voice["variation"],
        "guide":list(&voice["guide"]),"edit":timing,"articulation":edit["articulation"],
        "start":start,"syllable_count":starts.len(),
        "production":{"anchor":anchor,"performance":performance,"lead":report["cast"][lead]["part"],
            "sections":member["sections"],"selectors":structure["selectors"],"cues":structure["cues"],
            "offset_ms":voice["offset_ms"].as_f64().unwrap_or_default()}
    }))?;
    request.voice.compiled = compiled;
    Ok(preview::performed_audio(request)?)
}
