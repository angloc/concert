//! Adapt a resolved cast to the same whole-part request as the offline mixer.
use super::*;
use concert_engine::production::Session;
use std::{error::Error, io::Write};

pub(super) fn build(
    report: &mut Value,
    checked: &music::Plan,
    out: &Path,
) -> Result<(), Box<dyn Error>> {
    if out.try_exists()? {
        return Err(format!("build already exists: {}", out.display()).into());
    }
    let docs = &checked.docs;
    let production = &docs["production"];
    let lead = string(&report["lead"]);
    let cast = &report["cast"];
    let vocal = &cast[lead];
    let unsupported = "native render requires one singer and one harp or guitar";
    let (name, band) = fields(cast)
        .find(|(_, m)| m.get("instrument").is_some())
        .ok_or(unsupported)?;
    if fields(cast).count() != 2 {
        return Err(unsupported.into());
    }
    let read = |source: &Value| -> Result<Value, Box<dyn Error>> {
        Ok(serde_json::from_slice(&fs::read(path(source))?)?)
    };
    let model = read(&band["instrument"])?;
    let family = string(&model["family"]);
    if !matches!(family, "harp" | "guitar") {
        return Err(unsupported.into());
    }
    let resources = &report["resources"];
    if vocal["performance"] != resources["band_performance"]
        || resources.get("pronunciation_guide").is_some()
    {
        return Err("native render requires shared performance and no external guide".into());
    }
    let mut mix = production.get("mix").cloned().unwrap_or_else(|| json!({}));
    for (key, _) in fields(&mix) {
        if !matches!(key.as_str(), "room" | "stage_degrees") {
            return Err(format!("unsupported native mix.{key}").into());
        }
    }
    for (key, _) in fields(&mix["stage_degrees"]) {
        if key != "voice" && key != family {
            return Err(format!("unknown native stage position {key}").into());
        }
    }
    for (role, stem) in [(lead, "voice"), (name, family)] {
        let member = &docs["members"][role];
        for key in ["sections", "offset_ms", "level_lufs", "variation"] {
            if member.get(key).is_some() {
                return Err(format!("unsupported native cast.{role}.{key}").into());
            }
        }
        if let Some(angle) = member.get("stage_degrees") {
            mix["stage_degrees"][stem] = angle.clone();
        }
    }
    let start = checked.start.ok_or("missing first phrase")?;
    let (profile, compiled) = calibration(vocal)?;
    let request = json!({
        "phrases":[{
            "abc":fs::read_to_string(path(&vocal["score"]))?,
            "voice":vocal["part"],"lexicon":checked.lexicon,
            "accent":read(&vocal["accent"])?,"profile":profile,"compiled":compiled,
            "start":[start.bar + 1, start.beat.as_f64()],
            "transpose":checked.shift,"syllable_count":0
        }],
        "arrangement":fs::read_to_string(path(&band["score"]))?,
        "instrument_part":band["part"],"instrument":model,
        "performance":checked.performance,"mix":mix
    });
    let plan = Session::default().plan(serde_json::from_value(request)?)?;
    let audio = plan.record()?;
    let stem = format!("stem_{family}.wav");
    report["audio"] = json!({
        "frames": audio.frames, "sample_rate": audio.sample_rate, "channels": 2,
        "mix": "mix.wav", "stems": {(lead): "voice.wav", (name): stem},
        "settings": mix
    });
    // Claim a fresh directory only after synthesis. Publish the manifest last.
    fs::create_dir(out)?;
    for (file, data) in [
        ("voice.wav", audio.voice),
        (stem.as_str(), audio.band),
        ("mix.wav", audio.mix),
        ("manifest.json", serde_json::to_vec_pretty(report)?),
    ] {
        fs::File::create_new(out.join(file))?.write_all(&data)?;
    }
    Ok(())
}
