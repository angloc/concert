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
    match version {
        2 | 3 if name == lead => {}
        4 if fields(&doc["cast"]).count() == fields(voices).count() => {}
        _ => return Err("unsupported edit version or cast".into()),
    }
    for (role, v) in fields(voices).filter(|(k, _)| version == 4 || *k == lead) {
        let key = reference(role);
        if version == 4
            && doc["cast"][&key]["revision"]
                != manifest::digest(&fs::read(path(&report["cast"][role]["score"]))?)
        {
            return Err("score revision changed".into());
        }
        let mut expected = v["catalogue"].clone();
        expected["production"] = json!(key);
        let data = source(role);
        if !same(&expected, &data["score"]) {
            return Err("saved score has changed".into());
        }
        for anchor in data["lines"]
            .as_object()
            .ok_or("missing edited lines")?
            .keys()
        {
            if !list(&expected["lines"])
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
        for (item, start) in items.iter_mut().zip(starts) {
            if !item.is_object()
                || version == 2 && (item.get("level").is_none() || item.get("beat").is_none())
            {
                return Err("invalid syllable edit".into());
            }
            if item.get("beat").is_none() {
                item["beat"] = start.clone();
            }
            let beat = item["beat"].as_f64().ok_or("invalid onset")?;
            if beat < 0. || beat <= last || beat >= line["notation"]["beats"].as_f64().unwrap() {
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
