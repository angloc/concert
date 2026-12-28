//! Adapt a resolved cast to the same whole-part request as the offline mixer.
use super::*;
use concert_engine::production::{Session, offset_frames};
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
    let unsupported = "native render requires a lead singer and at least one harp, guitar, bowed string, whistle, reed pipes or bodhrán";
    let read = |source: &Value| -> Result<Value, Box<dyn Error>> {
        Ok(serde_json::from_slice(&fs::read(path(source))?)?)
    };
    let resources = &report["resources"];
    if resources.get("pronunciation_guide").is_some() {
        return Err("native render requires no external guide".into());
    }
    let mut mix = production.get("mix").cloned().unwrap_or_else(|| json!({}));
    for (key, _) in fields(&mix) {
        if !matches!(key.as_str(), "room" | "stage_degrees") {
            return Err(format!("unsupported native mix.{key}").into());
        }
    }
    if mix.get("stage_degrees").is_some_and(|v| !v.is_object()) {
        return Err("mix.stage_degrees must map stem names to angles".into());
    }
    let mut players = Vec::new();
    let mut files = Vec::new();
    let mut stems = json!({(lead):"voice.wav"});
    let mut unused: std::collections::BTreeSet<_> = fields(&mix["stage_degrees"])
        .map(|(key, _)| key.clone())
        .collect();
    let individual = fields(cast)
        .filter(|(_, m)| m.get("instrument").is_some())
        .count()
        > 1;
    let mut backing = Vec::new();
    for (role, selected) in fields(cast) {
        let member = &docs["members"][role];
        let harmony = role != lead && selected.get("voice").is_some();
        if member.get("variation").is_some() {
            return Err(format!("unsupported native cast.{role}.variation").into());
        }
        if selected.get("voice").is_some() {
            let key = if harmony {
                format!("voice_{role}")
            } else {
                "voice".to_owned()
            };
            unused.remove(&key);
            if let Some(angle) = member.get("stage_degrees") {
                mix["stage_degrees"][&key] = angle.clone();
            }
            if harmony {
                let angle = mix["stage_degrees"]
                    .get(&key)
                    .map_or(Ok(0.), |v| v.as_f64().ok_or("invalid backing stage angle"))?;
                let level = member["level_lufs"].as_f64().unwrap_or(-23.);
                backing.push((role, key, angle, level));
            }
            continue;
        }
        let model = read(selected.get("instrument").ok_or(unsupported)?)?;
        let family = match string(&model["family"]) {
            "bowed" => "strings",
            "pipes" => "other",
            name @ ("harp" | "guitar" | "bodhran" | "whistle") => name,
            _ => return Err(unsupported.into()),
        };
        unused.remove(family);
        // A directed pipe track must leave the global footfalls untouched.
        let separate = family == "other"
            && (offset_frames(member["offset_ms"].as_f64()) != 0
                || member.get("level_lufs").is_some());
        let stem = if individual || separate {
            format!("{family}_{role}")
        } else {
            family.to_owned()
        };
        if let Some(angle) = member.get("stage_degrees") {
            mix["stage_degrees"][&stem] = angle.clone();
        }
        let file = format!("stem_{stem}.wav");
        stems[role] = json!(file);
        files.push(file);
        players.push(json!({
            "instrument_part":selected["part"],"instrument":model,"stem":stem,"windows":checked.windows.get(role),
            "offset_ms":member["offset_ms"],"level_lufs":member["level_lufs"]
        }));
    }
    if checked
        .band_performance
        .as_ref()
        .unwrap_or(&checked.performance)["footfalls"]
        .as_array()
        .is_some_and(|steps| !steps.is_empty())
    {
        unused.remove("other");
        let file = "stem_other.wav".to_owned();
        if !files.contains(&file) {
            if stems.get("footfalls").is_some() {
                return Err("cast name footfalls conflicts with the effects stem".into());
            }
            stems["footfalls"] = json!(file);
            files.push(file);
        }
    }
    if let Some(key) = unused.first() {
        return Err(format!("unknown native stage position {key}").into());
    }
    let mut players = players.into_iter();
    let mut request = players.next().ok_or(unsupported)?;
    request["additional_players"] = Value::Array(players.collect());
    let start = checked.start.ok_or("missing first phrase")?;
    let (profile, compiled) = calibration(vocal)?;
    request["phrases"] = json!([{
        "abc":fs::read_to_string(path(&vocal["score"]))?,
        "voice":vocal["part"],"lexicon":checked.lexicon,
        "accent":read(&vocal["accent"])?,"profile":profile,"compiled":compiled,
        "start":[start.bar + 1, start.beat.as_f64()],
        "transpose":checked.shift,"syllable_count":0
    }]);
    request["arrangement"] = json!(fs::read_to_string(path(&resources["instrumental_score"]))?);
    request["performance"] = checked.performance.clone();
    if let Some(performance) = &checked.band_performance {
        request["band_performance"] = performance.clone();
    }
    request["mix"] = mix.clone();
    request["lead_offset_ms"] = docs["members"][lead]["offset_ms"].clone();
    request["lead_level_lufs"] = docs["members"][lead]["level_lufs"].clone();
    let mut plan = Session::default().plan_cast(
        serde_json::from_value(request)?,
        Some(&checked.voices[lead]),
    )?;
    for (role, key, angle, level) in backing {
        let (profile, compiled) = calibration(&cast[role])?;
        plan.add_backing(&checked.voices[role], profile, compiled, angle, level)
            .map_err(|e| format!("cast.{role}: {e}"))?;
        let file = format!("stem_{key}.wav");
        stems[role] = json!(file);
        files.push(file);
    }
    let audio = plan.record()?;
    if audio.stems.len() != files.len() {
        return Err("stem count does not match the manifest".into());
    }
    report["audio"] = json!({
        "frames": audio.frames, "sample_rate": audio.sample_rate, "channels": 2,
        "mix": "mix.wav", "stems": stems,
        "settings": mix
    });
    // Claim a fresh directory only after synthesis. Publish the manifest last.
    fs::create_dir(out)?;
    let write = |name: &str, data: Vec<u8>| fs::File::create_new(out.join(name))?.write_all(&data);
    write("voice.wav", audio.voice)?;
    for (file, data) in files.iter().zip(audio.stems) {
        write(file, data)?;
    }
    write("mix.wav", audio.mix)?;
    write("manifest.json", serde_json::to_vec_pretty(report)?)?;
    Ok(())
}
