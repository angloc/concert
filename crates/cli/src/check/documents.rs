use super::*;
use jsonschema::error::ValidationErrorKind;
use std::collections::HashMap;
use std::sync::LazyLock;

// Extend the checker's input contract without changing the Python renderer.
static SCHEMAS: LazyLock<HashMap<&str, jsonschema::Validator>> = LazyLock::new(|| {
    let mut schema: Value = serde_json::from_str(include_str!(
        "../../../../src/concert/performance/authored-v1.schema.json"
    ))
    .unwrap();
    let defs = &mut schema["$defs"];
    defs["song"]["required"] = json!(["score", "lexicon"]);
    defs["song"]["properties"]["pronunciation_guide"] = json!({"type":"string","minLength":1});
    defs["performance"]["required"] = json!(["format_version"]);
    defs["performance"]["properties"]["phrases"]["items"]["required"] = json!(["start"]);
    defs["guide"] = serde_json::from_str(include_str!("guide.schema.json")).unwrap();
    [
        "song",
        "production",
        "arrangement",
        "cues",
        "performance",
        "instrument",
        "guide",
    ]
    .into_iter()
    .map(|kind| {
        schema["$ref"] = json!(format!("#/$defs/{kind}"));
        (kind, jsonschema::validator_for(&schema).unwrap())
    })
    .collect()
});

pub(super) fn document(file: &Path, kind: &str) -> Checked<Value> {
    let invalid = |msg: &str| error(file, "", "invalid-input", msg);
    let data: Value = serde_json::from_slice(&fs::read(file).map_err(|e| invalid(&e.to_string()))?)
        .map_err(|e| invalid(&e.to_string()))?;
    if !data.is_object() {
        return Err(error(file, "", "invalid-setting", "Expected a JSON object"));
    }
    if kind == "performance"
        && data.get("format_version").is_none()
        && (list(&data["phrases"]).is_empty() || !data["colour"].is_object())
    {
        return Err(error(
            file,
            "/format_version",
            "invalid-setting",
            "Missing required setting 'format_version'",
        ));
    }
    if (data.get("format_version").is_some() || matches!(kind, "song" | "arrangement" | "guide"))
        && let Some(schema) = SCHEMAS.get(kind)
        && let Err(e) = schema.validate(&data)
    {
        let mut pointer = e.instance_path().to_string();
        let message = match e.kind() {
            ValidationErrorKind::AdditionalProperties { unexpected } => {
                let k = unexpected.iter().min().unwrap();
                pointer += &format!("/{}", escape(k));
                format!("Unknown setting '{k}'")
            }
            ValidationErrorKind::Required { property } => {
                let k = string(property);
                pointer += &format!("/{}", escape(k));
                format!("Missing required setting '{k}'")
            }
            _ => e.to_string(),
        };
        return Err(error(file, &pointer, "invalid-setting", message));
    }
    if kind == "performance" && data.get("format_version").is_some() {
        for (i, phrase) in list(&data["phrases"]).iter().enumerate() {
            quantity(
                file,
                &format!("/phrases/{i}/tempo/pickup_quarters"),
                &phrase["tempo"]["pickup_quarters"],
            )?;
        }
        for (i, section) in list(&data["instrumental_sections"]).iter().enumerate() {
            for key in ["duration_quarters", "performed_quarters"] {
                quantity(
                    file,
                    &format!("/instrumental_sections/{i}/{key}"),
                    &section[key],
                )?;
            }
        }
    }
    Ok(data)
}

fn quantity(file: &Path, field: &str, value: &Value) -> Checked<()> {
    if let Some(raw) = value.as_str()
        && !raw.parse::<f64>().is_ok_and(f64::is_finite)
        && raw.parse::<concert_engine::score::Fraction>().is_err()
    {
        return Err(error(
            file,
            field,
            "invalid-setting",
            format!("Invalid quarter-note quantity '{raw}'"),
        ));
    }
    Ok(())
}
