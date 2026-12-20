//! Check authored references against written syllable onsets, without synthesis.
use super::*;
use concert_engine::{
    interpretation::{Mode, mode},
    score::{Fraction, Position},
};

fn coordinate(part: &Part, anchor: &str) -> Result<Position, String> {
    part.clock.position(anchor).map_err(|e| {
        let name = &part.name;
        if e.starts_with("unknown bar") {
            format!("{name}: unknown bar in score coordinate '{anchor}'")
        } else if e.starts_with("offset") {
            format!("{name}: offset outside bar at '{anchor}'")
        } else {
            format!("{name}: {e}")
        }
    })
}

pub(super) fn phrases(score: &Score, part: &Part, member: &Value, perf: &Value) -> Checked<()> {
    let file = path(&member["performance"]);
    let tempo = part
        .marks
        .iter()
        .chain(&score.parts[0].marks)
        .map(|m| &m.value)
        .find(|m| m.kind == "tempo");
    if !tempo.is_some_and(|m| {
        m.value
            .parse::<f64>()
            .or_else(|_| m.value.parse::<Fraction>().map(Fraction::as_f64))
            .is_ok_and(|bpm| bpm.is_finite() && bpm > 0.)
    }) {
        return Err(error(
            path(&member["score"]),
            "",
            "invalid-tempo",
            "Expected a positive written tempo",
        ));
    }
    let starts: Vec<_> = part
        .notes
        .iter()
        .map(|n| &n.value)
        .filter(|n| n.lyrics.iter().any(|l| !l.value.text.is_empty()))
        .map(|n| n.position)
        .collect();
    let mut boundaries = Vec::new();
    let phrases = list(&perf["phrases"]);
    let explicit = mode(perf) == Mode::Explicit;
    for (i, phrase) in phrases.iter().enumerate() {
        let start = string(&phrase["start"]);
        let fail = |msg: String| error(file, &format!("/phrases/{i}/start"), "invalid-phrase", msg);
        let pos = coordinate(part, start).map_err(fail)?;
        let index = starts.iter().position(|p| *p == pos).ok_or_else(|| {
            fail(format!(
                "{}: no sung syllable at phrase start '{start}'",
                part.name
            ))
        })?;
        if (explicit && i == 0 && index != 0)
            || boundaries.last().is_some_and(|prev| *prev >= index)
        {
            return Err(error(
                file,
                "",
                "invalid-performance",
                "Phrase starts must cover the vocal part in score order",
            ));
        }
        boundaries.push(index);
    }
    boundaries.push(starts.len());
    if perf.get("format_version").is_some() {
        let words = part
            .words()
            .map_err(|msg| error(path(&member["score"]), "", "invalid-score", msg))?;
        let onsets: Vec<_> = words
            .iter()
            .map(|w| part.notes[w.syllables[0].notes[0]].value.position)
            .collect();
        for (i, phrase) in phrases.iter().enumerate() {
            let start = string(&phrase["start"]);
            let notes = &starts[boundaries[i]..boundaries[i + 1]];
            for (anchor, _) in fields(&phrase["syllables"]) {
                let fail = |msg: String| {
                    error(
                        file,
                        &format!("/phrases/{i}/syllables/{}", escape(anchor)),
                        "invalid-syllable",
                        msg,
                    )
                };
                if !notes.contains(&coordinate(part, anchor).map_err(fail)?) {
                    return Err(fail(format!(
                        "{}: no sung syllable at '{anchor}' in phrase {start}",
                        part.name
                    )));
                }
            }
            for (anchor, _) in fields(&phrase["words"]) {
                if !part
                    .clock
                    .position(anchor)
                    .is_ok_and(|pos| notes.contains(&pos) && onsets.contains(&pos))
                {
                    return Err(error(
                        file,
                        &format!("/phrases/{i}/words/{}", escape(anchor)),
                        "invalid-word",
                        format!("Word settings in phrase {start} must start a word: {anchor}"),
                    ));
                }
            }
        }
    }
    let mut names = std::collections::HashSet::new();
    for (i, section) in list(&perf["instrumental_sections"]).iter().enumerate() {
        if !names.insert(string(&section["name"])) {
            return Err(error(
                file,
                &format!("/instrumental_sections/{i}/name"),
                "invalid-section",
                "Duplicate instrumental section",
            ));
        }
        if let Some(before) = section["before"].as_str()
            && !phrases.iter().any(|p| p["start"] == before)
        {
            return Err(error(
                file,
                &format!("/instrumental_sections/{i}/before"),
                "invalid-section",
                format!("No phrase starts at '{before}'"),
            ));
        }
    }
    Ok(())
}

pub(super) fn lead(
    part: &Part,
    resources: &Value,
    docs: &Value,
    perf: &Value,
    cues: &Value,
) -> Checked<()> {
    let versioned = cues.get("format_version").is_some();
    let entries = if versioned { &cues["cues"] } else { cues };
    let file = path(&resources["cues"]);
    let words = part
        .words()
        .map_err(|msg| error(path(&resources["score"]), "", "invalid-score", msg))?;
    for (name, cue) in fields(entries) {
        let base = if versioned { "/cues" } else { "" };
        let fail = |key: &str, msg: String| {
            error(
                file,
                &format!("{base}/{}/{key}", escape(name)),
                "invalid-cue",
                msg,
            )
        };
        if let Some(at) = cue["at"].as_str() {
            coordinate(part, at).map_err(|msg| fail("at", format!("Cue '{name}': {msg}")))?;
        }
        if let Some(section) = cue["section"].as_str() {
            if !list(&perf["instrumental_sections"])
                .iter()
                .any(|s| s["name"] == section)
            {
                return Err(fail(
                    "section",
                    format!("Cue '{name}': unknown instrumental section '{section}'"),
                ));
            }
            if let Some(offset) = cue["offset_quarters"].as_str() {
                offset
                    .parse::<Fraction>()
                    .map_err(|msg| fail("offset_quarters", msg))?;
            }
        }
        if let Some(word) = cue["word"].as_str() {
            let n = cue["occurrence"].as_u64().unwrap_or(1);
            if n == 0
                || (words
                    .iter()
                    .filter(|w| guide::normal(&w.text) == word.to_lowercase())
                    .count() as u64)
                    < n
            {
                return Err(fail("word", format!("no occurrence {n} of '{word}'")));
            }
        }
    }
    let mix = &docs["production"]["mix"];
    let check = |field: &str, v: &Value| -> Checked<()> {
        let cue = string(v);
        if entries.get(cue).is_none() {
            return Err(error(
                path(&resources["production"]),
                field,
                "invalid-mix-cue",
                format!("Unknown cue '{cue}'"),
            ));
        }
        Ok(())
    };
    for (i, v) in list(&mix["fade"]).iter().enumerate() {
        check(&format!("/mix/fade/{i}"), v)?
    }
    if let Some(v) = mix["room_change"].get("cue") {
        check("/mix/room_change/cue", v)?
    }
    let phrases = list(&perf["phrases"]);
    for (name, selectors) in fields(&docs["song"]["sections"]) {
        let fail = |msg: String| {
            error(
                path(&resources["song"]),
                &format!("/sections/{}", escape(name)),
                "invalid-section",
                msg,
            )
        };
        let mut matched = false;
        for selection in list(selectors) {
            if selection.is_array() {
                let endpoint = |v: &Value| {
                    let anchor = string(v);
                    let start = anchor.strip_suffix("@end").unwrap_or(anchor);
                    phrases
                        .iter()
                        .position(|p| p["start"] == start)
                        .map(|i| i + usize::from(start != anchor))
                        .ok_or_else(|| fail(format!("Unknown section or phrase anchor '{anchor}'")))
                };
                if endpoint(&selection[0])? >= endpoint(&selection[1])? {
                    return Err(fail("Section ends before it starts".into()));
                }
                matched = true
            } else {
                matched |= phrases
                    .iter()
                    .any(|p| fields(selection).all(|(k, v)| p[k] == *v))
            }
        }
        if !matched {
            return Err(fail(format!(
                "Section '{name}' does not select any phrases"
            )));
        }
    }
    Ok(())
}
