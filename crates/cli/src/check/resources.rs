use super::*;

fn find(
    file: &Path,
    field: &str,
    value: &Value,
    kind: &str,
    roots: &[PathBuf],
) -> Checked<PathBuf> {
    let name = string(value);
    let fail = |msg: String| error(file, field, "unresolved-resource", msg);
    if name.is_empty() {
        return Err(fail(format!("Missing {kind} reference")));
    }
    let relative = Path::new(name);
    if kind.is_empty()
        || name.starts_with('.')
        || relative.extension().is_some()
        || relative.file_name() != Some(name.as_ref())
    {
        let p = absolute(&file.parent().unwrap_or(Path::new(".")).join(relative));
        if p.is_file() {
            return Ok(p);
        }
        return Err(fail(if kind.is_empty() {
            format!("File does not exist: {}", p.display())
        } else {
            format!("{kind}: resource file does not exist: {}", p.display())
        }));
    }
    let layout = match kind {
        "songs" => format!("{name}/song.json"),
        "singers" => format!("{name}/profile.json"),
        "instruments" => format!("{name}/model.json"),
        _ => format!("{name}.json"),
    };
    let folders: Vec<_> = roots.iter().map(|r| r.join(kind)).collect();
    for folder in &folders {
        let candidate = folder.join(&layout);
        if candidate.is_file() {
            return Ok(absolute(&candidate));
        }
    }
    let searched = folders
        .iter()
        .map(|r| r.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    Err(fail(format!(
        "Unknown {kind} resource '{name}'; searched {searched}"
    )))
}

pub(super) fn resolve(file: &Path, roots: &[PathBuf], report: &mut Value) -> Checked<Value> {
    let data = document(file, "production")?;
    let song_file = find(file, "/song", &data["song"], "songs", roots)?;
    let song = document(&song_file, "song")?;
    let mut resources = json!({"production":file,"song":song_file});
    let mut sources = json!({});
    let mut arrangement = json!({});
    let mut origin = file.to_owned();
    for key in [
        "score",
        "performance",
        "cues",
        "lexicon",
        "pronunciation_guide",
    ] {
        if let Some(v) = song.get(key) {
            sources[key] = json!(find(&song_file, &format!("/{key}"), v, "", &[])?)
        }
    }
    if let Some(reference) = data.get("arrangement") {
        let parent = song_file.parent().unwrap();
        origin = find(
            file,
            "/arrangement",
            reference,
            "arrangements",
            &[parent.to_owned()],
        )?;
        arrangement = document(&origin, "arrangement")?;
        resources["arrangement"] = json!(origin);
        if let Some(name) = arrangement["song"].as_str()
            && parent.file_name() != Some(name.as_ref())
        {
            return Err(error(
                &origin,
                "/song",
                "wrong-song",
                "Arrangement belongs to another song",
            ));
        }
        for key in ["score", "vocal_score", "performance", "cues"] {
            if let Some(v) = arrangement.get(key) {
                sources[if key == "score" {
                    "instrumental_score"
                } else {
                    key
                }] = json!(find(&origin, &format!("/{key}"), v, "", &[])?)
            }
        }
    }
    let mut cast = json!({});
    let mut members = json!({});
    let mut lead = string(&data["lead"]);
    let sections: Vec<_> = fields(&song["sections"]).map(|(k, _)| k.as_str()).collect();
    for (name, written) in fields(&data["cast"]) {
        let base = format!("/cast/{}", escape(name));
        let mut member = json!({});
        for (k, v) in fields(&arrangement["cast"][name]).chain(fields(written)) {
            member[k] = v.clone()
        }
        let source = |key: &str| {
            if written.get(key).is_some() {
                file
            } else {
                &origin
            }
        };
        let field = |key: &str| format!("{base}/{key}");
        let lookup =
            |key: &str, kind: &str| find(source(key), &field(key), &member[key], kind, roots);
        if !name.chars().any(char::is_alphanumeric)
            || !name
                .chars()
                .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
        {
            return Err(error(
                file,
                &base,
                "invalid-cast",
                format!("Invalid performer ID: '{name}'"),
            ));
        }
        let voice = member.get("voice").is_some();
        if voice == member.get("instrument").is_some() || member.get("part").is_none() {
            return Err(error(
                file,
                &base,
                "invalid-cast",
                format!("{name}: specify a part and either voice or instrument"),
            ));
        }
        let mut unknown: Vec<_> = list(&member["sections"])
            .iter()
            .map(string)
            .filter(|s| !sections.contains(s))
            .collect();
        if !unknown.is_empty() {
            unknown.sort();
            unknown.dedup();
            return Err(error(
                source("sections"),
                &field("sections"),
                "invalid-section",
                format!(
                    "{name}: unknown sections {}; available: {}",
                    unknown.join(", "),
                    sections.join(", ")
                ),
            ));
        }
        if let Some(angle) = member.get("stage_degrees")
            && !angle.as_f64().is_some_and(|a| (-90.0..=90.0).contains(&a))
        {
            return Err(error(
                source("stage_degrees"),
                &field("stage_degrees"),
                "invalid-cast",
                format!("{name}: stage_degrees must be between -90 and 90"),
            ));
        }
        let mut selected = json!({"part":member["part"]});
        if voice {
            if lead.is_empty() {
                lead = name
            }
            let profile = lookup("voice", "singers")?;
            let score = if member["from_arrangement"] == true {
                "vocal_score"
            } else {
                "score"
            };
            if sources.get(score).is_none() {
                return Err(error(
                    source("from_arrangement"),
                    &field("from_arrangement"),
                    "invalid-cast",
                    "The arrangement has no vocal score",
                ));
            }
            selected["score"] = sources[score].clone();
            selected["accent"] = json!(lookup("accent", "accents")?);
            if member.get("performance").is_some() {
                selected["performance"] = json!(lookup("performance", "")?)
            } else if let Some(perf) = sources.get("performance") {
                selected["performance"] = perf.clone()
            }
            if let Some(v) = member.get("sections") {
                selected["sections"] = v.clone()
            }
            selected["voice"] = json!(profile);
        } else {
            selected["instrument"] = json!(lookup("instrument", "instruments")?);
            if let Some(v) = member.get("sections") {
                selected["sections"] = v.clone()
            }
            for (key, k) in [
                ("instrumental_score", "score"),
                ("performance", "performance"),
            ] {
                if let Some(v) = sources.get(key) {
                    selected[k] = v.clone()
                }
            }
        }
        members[name] = member;
        cast[name] = selected;
    }
    if cast[lead].get("voice").is_none() {
        return Err(error(
            file,
            "/lead",
            "invalid-cast",
            "A production needs a lead cast member with a voice",
        ));
    }
    resources["score"] = cast[lead]["score"].clone();
    for (k, v) in [
        ("instrumental_score", &sources["instrumental_score"]),
        ("performance", &cast[lead]["performance"]),
        ("band_performance", &sources["performance"]),
        ("cues", &sources["cues"]),
        ("lexicon", &sources["lexicon"]),
        ("pronunciation_guide", &sources["pronunciation_guide"]),
        ("accent", &cast[lead]["accent"]),
        ("voice", &cast[lead]["voice"]),
    ] {
        if !v.is_null() {
            resources[k] = v.clone()
        }
    }
    report["lead"] = json!(lead);
    report["resources"] = resources;
    report["cast"] = cast;
    Ok(json!({"production":data,"song":song,"arrangement":arrangement,"members":members}))
}
