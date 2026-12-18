use serde_json::Value;
use std::{fs, path::Path};
fn targets(
    dir: &Path,
    seen: &mut Vec<std::path::PathBuf>,
) -> Result<Value, Box<dyn std::error::Error>> {
    let path = fs::canonicalize(dir.join("targets.json"))?;
    if seen.contains(&path) {
        return Err("Cyclic posture priors".into());
    }
    seen.push(path.clone());
    let s: Value = serde_json::from_slice(&fs::read(path)?)?;
    let Some(parent) = s["posture_priors"].as_str() else {
        return Ok(s);
    };
    if parent.contains(['/', '\\']) || parent.starts_with('.') {
        return Err("Invalid posture prior name".into());
    }
    let base = targets(
        &dir.parent().ok_or("Missing singer directory")?.join(parent),
        seen,
    )?;
    let mut out = serde_json::Map::new();
    for (k, v) in s["formants_hz"]
        .as_object()
        .ok_or("Missing formant targets")?
    {
        out.insert(
            k.clone(),
            serde_json::json!({"prior":base[k]["prior"],"formants":v}),
        );
    }
    Ok(Value::Object(out))
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [profile, output] = args.as_slice() else {
        return Err("usage: concert-fit PROFILE OUTPUT".into());
    };
    let p = Path::new(profile);
    let spec = serde_json::from_slice(&fs::read(p)?)?;
    let bytes = concert_fit::compile(
        &spec,
        &targets(p.parent().ok_or("Missing singer directory")?, &mut vec![])?,
    )?;
    fs::write(output, bytes)?;
    Ok(())
}
