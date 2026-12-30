//! Adapt a resolved cast to the same whole-part request as the offline mixer.
use super::*;
use concert_engine::production::{Session, offset_frames, seat};
use std::error::Error;

pub(super) fn build(
    report: &mut Value,
    checked: &music::Plan,
    roots: &[PathBuf],
    out: &Path,
    previous: Option<&Value>,
    mut options: concert_engine::production::RenderOptions,
) -> Result<String, Box<dyn Error>> {
    if previous.is_none() && out.try_exists()? {
        return Err(format!("build already exists: {}", out.display()).into());
    }
    let Cast {
        layout,
        players,
        backing,
    } = cast_layout(report, checked)?;
    let docs = &checked.docs;
    let lead = string(&report["lead"]);
    let cast = &report["cast"];
    let vocal = &cast[lead];
    let resources = &report["resources"];
    let saved = manifest::snapshot(report, checked, roots)?;
    if let Some(previous) = previous {
        let audio = layout.reuse(out, previous, &saved, report, None)?;
        if let Some(film) = previous.get("film") {
            report["film"] = film.clone();
        }
        return layout.publish(out, report, saved, audio, Some(&previous["build"]["files"]));
    }
    let mut players = players.into_iter();
    let mut request = players.next().ok_or(UNSUPPORTED)?;
    request["additional_players"] = Value::Array(players.collect());
    let start = checked.start.ok_or("missing first phrase")?;
    let (profile, compiled) = calibration(vocal)?;
    request["phrases"] = json!([{
        "abc":fs::read_to_string(path(&vocal["score"]))?,
        "voice":vocal["part"],"lexicon":checked.lexicon,
        "accent":read(&vocal["accent"])?,"profile":profile,"compiled":compiled,
        "start":[start.bar + 1, start.beat.as_f64()],
        "variation":docs["members"][lead]["variation"],"transpose":checked.shift,"syllable_count":0
    }]);
    request["arrangement"] = json!(fs::read_to_string(path(&resources["instrumental_score"]))?);
    request["performance"] = checked.performance.clone();
    if let Some(performance) = &checked.band_performance {
        request["band_performance"] = performance.clone();
    }
    request["mix"] = layout.mix.clone();
    request["lead_offset_ms"] = docs["members"][lead]["offset_ms"].clone();
    request["lead_level_lufs"] = docs["members"][lead]["level_lufs"].clone();
    let mut plan = Session::default().plan_cast(
        serde_json::from_value(request)?,
        Some(&checked.voices[lead]),
        &report["structure"]["performed"]["cues"],
        &mut options,
    )?;
    for (role, _, angle, level) in backing {
        let (profile, compiled) = calibration(&cast[&role])?;
        plan.add_backing(&checked.voices[&role], profile, compiled, angle, level)
            .map_err(|e| format!("cast.{role}: {e}"))?;
    }
    if let Some(controls) = options.film {
        report["film"] = json!({"cr":200,"phrases":plan.events,
            "f0": controls.iter().map(|p|p[0]).collect::<Vec<_>>(),
            "db":controls.iter().map(|p|p[1]).collect::<Vec<_>>()});
    }
    layout.publish(out, report, saved, plan.record()?, None)
}

const UNSUPPORTED: &str = "native render requires a lead singer and at least one harp, guitar, bowed string, whistle, reed pipes or bodhrán";
fn read(source: &Value) -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_slice(&fs::read(path(source))?)?)
}

struct Cast {
    layout: manifest::Layout,
    players: Vec<Value>,
    backing: Vec<(String, String, f64, f64)>,
}
fn cast_layout(report: &Value, checked: &music::Plan) -> Result<Cast, Box<dyn Error>> {
    let docs = &checked.docs;
    let production = &docs["production"];
    let lead = string(&report["lead"]);
    let cast = &report["cast"];
    let resources = &report["resources"];
    if resources.get("pronunciation_guide").is_some() {
        return Err("native render requires no external guide".into());
    }
    let mix = production.get("mix").cloned().unwrap_or_else(|| json!({}));
    for (key, _) in fields(&mix) {
        if !matches!(
            key.as_str(),
            "room" | "stage_degrees" | "band_db" | "wet_db" | "room_change" | "fade"
        ) {
            return Err(format!("unsupported native mix.{key}").into());
        }
    }
    if mix.get("stage_degrees").is_some_and(|v| !v.is_object()) {
        return Err("mix.stage_degrees must map stem names to angles".into());
    }
    let mut players = Vec::new();

    let mut unused: std::collections::BTreeSet<_> = fields(&mix["stage_degrees"])
        .map(|(key, _)| key.clone())
        .collect();
    let individual = fields(cast)
        .filter(|(_, m)| m.get("instrument").is_some())
        .count()
        > 1;
    let mut layout = manifest::Layout::new(lead, mix);
    let mut backing = Vec::new();
    for (role, selected) in fields(cast) {
        let member = &docs["members"][role];
        let harmony = role != lead && selected.get("voice").is_some();
        if selected.get("voice").is_some() {
            let key = if harmony {
                format!("voice_{role}")
            } else {
                "voice".to_owned()
            };
            unused.remove(&key);
            if let Some(angle) = member.get("stage_degrees") {
                layout.mix["stage_degrees"][&key] = angle.clone();
            }
            if harmony {
                let angle = seat(&layout.mix, &key, &key)?;
                let level = member["level_lufs"].as_f64().unwrap_or(-23.);
                backing.push((role.clone(), key, angle, level));
            }
            continue;
        }
        let model = read(selected.get("instrument").ok_or(UNSUPPORTED)?)?;
        let family = match string(&model["family"]) {
            "bowed" => "strings",
            "pipes" => "other",
            name @ ("harp" | "guitar" | "bodhran" | "whistle") => name,
            _ => return Err(UNSUPPORTED.into()),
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
            layout.mix["stage_degrees"][&stem] = angle.clone();
        }
        layout.add(role, &stem, seat(&layout.mix, &stem, family)?, false)?;
        players.push(json!({
            "instrument_part":selected["part"],"instrument":model,"stem":stem,"windows":checked.windows.get(role),
            "variation":member["variation"],"offset_ms":member["offset_ms"],"level_lufs":member["level_lufs"]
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
        layout.add(
            "footfalls",
            "other",
            seat(&layout.mix, "other", "other")?,
            false,
        )?;
    }
    if let Some(key) = unused.first() {
        return Err(format!("unknown native stage position {key}").into());
    }
    for (role, key, angle, _) in &backing {
        layout.add(role, key, *angle, true)?;
    }
    Ok(Cast {
        layout,
        players,
        backing,
    })
}
pub(super) fn accompanied(
    report: &Value,
    plan: &music::Plan,
    roots: &[PathBuf],
    take: &Path,
    origin: f64,
    samples: &[f64],
) -> Result<Vec<u8>, Box<dyn Error>> {
    let previous = manifest::load(take)?;
    let saved = manifest::snapshot(report, plan, roots)?;
    let layout = cast_layout(report, plan)?.layout;
    Ok(layout
        .reuse(take, &previous, &saved, report, Some((origin, samples)))?
        .mix)
}
