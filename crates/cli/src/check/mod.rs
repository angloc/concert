//! Resolve declarations before checking scores. Only a complete cast is published.
mod documents;
mod edits;
mod export;
mod guide;
mod manifest;
mod music;
mod references;
mod render;
mod resources;
use concert_engine::score::{Part, Score};
use documents::document;
pub use export::export;
use serde_json::{Value, json};
use std::{
    env,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

type Checked<T> = Result<T, Value>;
fn error(file: &Path, field: &str, code: &str, message: impl ToString) -> Value {
    json!({"file":file,"field":field,"severity":"error","code":code,"message":message.to_string()})
}
fn escape(name: &str) -> String {
    name.replace('~', "~0").replace('/', "~1")
}
fn string(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn fields(v: &Value) -> impl Iterator<Item = (&String, &Value)> {
    v.as_object().into_iter().flatten()
}
fn path(v: &Value) -> &Path {
    Path::new(string(v))
}
fn absolute(p: &Path) -> PathBuf {
    p.canonicalize()
        .unwrap_or_else(|_| std::path::absolute(p).unwrap_or_else(|_| p.into()))
}

pub enum Action<'a> {
    Audition(&'a str, usize, &'a Path),
    Editor,
    Edited(Option<&'a str>, usize, &'a Path, &'a Path, Option<&'a Path>),
    Render(&'a Path, concert_engine::production::RenderOptions),
    Remix(&'a Path, &'a Value),
}

fn compiled_path(member: &Value) -> PathBuf {
    path(&member["voice"]).with_file_name("compiled.voice")
}

fn calibration(member: &Value) -> Result<(Value, Vec<u8>), Box<dyn std::error::Error>> {
    let file = path(&member["voice"]);
    Ok((
        serde_json::from_slice(&fs::read(file)?)?,
        fs::read(compiled_path(member))?,
    ))
}

pub fn run(
    args: &[OsString],
    action: Option<Action>,
) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let mut args = args.iter();
    let mut roots = vec![];
    let mut production = None;
    let mut json = false;
    let mut structure = action.is_some();
    while let Some(arg) = args.next() {
        if arg == "--structure" {
            structure = true;
            json = true
        } else if arg == "--json" {
            json = true
        } else if arg == "--resource-path" {
            roots.push(PathBuf::from(args.next().ok_or(super::USAGE)?))
        } else if arg.to_string_lossy().starts_with('-')
            || production.replace(absolute(Path::new(arg))).is_some()
        {
            return Err(super::USAGE.into());
        }
    }
    let file = production.ok_or(super::USAGE)?;
    if let Some(paths) = env::var_os("CONCERT_PATH") {
        roots.extend(env::split_paths(&paths).filter(|p| !p.as_os_str().is_empty()))
    }
    let exe = env::current_exe()?;
    let bin = exe.parent().unwrap();
    roots.push(
        [
            bin.to_owned(),
            bin.join("../share/concert"),
            // Only host Cargo tests and development builds use checkout data.
            #[cfg(not(target_env = "musl"))]
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
        ]
        .into_iter()
        .map(|p| absolute(&p))
        .find(|p| p.join("songs").is_dir())
        .unwrap_or_else(|| bin.into()),
    );
    execute(file, roots, structure, json, action)
}

pub fn remix(out: &Path) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let previous = manifest::load(out)?;
    let file = path(&previous["production"]);
    let roots: Vec<PathBuf> = serde_json::from_value(previous["build"]["resource_paths"].clone())?;
    if !file.is_absolute() || roots.is_empty() || roots.iter().any(|p| !p.is_absolute()) {
        return Err("invalid production or resource paths".into());
    }
    execute(
        file.to_owned(),
        roots,
        true,
        false,
        Some(Action::Remix(out, &previous)),
    )
}

fn execute(
    file: PathBuf,
    roots: Vec<PathBuf>,
    structure: bool,
    json: bool,
    action: Option<Action>,
) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let mut report =
        json!({"format_version":1,"production":file,"lead":null,"resources":{},"cast":{}});
    let mut findings = vec![];
    let mut plan = resources::resolve(&file, &roots, &mut report)
        .and_then(|docs| {
            music::check(
                &report,
                docs,
                &mut findings,
                structure,
                match &action {
                    Some(Action::Remix(_, old)) => old.get("film").is_some(),
                    Some(Action::Render(_, options)) => options.film.is_some(),
                    Some(Action::Audition(..)) => false,
                    Some(Action::Editor | Action::Edited(..)) | None => true,
                },
            )
        })
        .unwrap_or_else(|e| {
            findings.push(e);
            music::Plan::default()
        });
    if !plan.structure.is_null() {
        report["structure"] = plan.structure.take();
    }
    let ok = !findings.iter().any(|d| d["severity"] == "error");
    report["diagnostics"] = Value::Array(findings);
    report["ok"] = json!(ok);
    if structure && ok && action.is_none() {
        report["revision"] = json!(edits::revision(&report)?);
    }
    match action.filter(|_| ok) {
        Some(Action::Audition(name, line, out)) => {
            let voice = plan.voices.get(name).ok_or("unknown vocal cast member")?;
            let (profile, compiled) = calibration(&report["cast"][name])?;
            let samples = voice.audition(line, profile, compiled)?;
            write_preview(out, &super::pcm(&samples))?;
        }
        Some(Action::Editor) => {
            let mut score =
                report["structure"]["voices"][string(&report["lead"])]["catalogue"].clone();
            score["production"] = json!(file);
            println!(
                "{}",
                json!({"version":5,"production":file,"score":score,"lines":{}})
            );
        }
        Some(Action::Edited(role, index, out, file, take)) => {
            let name = role.unwrap_or_else(|| string(&report["lead"]));
            let (origin, samples) = edits::audition(&report, &plan, name, index, file)?;
            let wav = if let Some(dir) = take {
                render::accompanied(&report, &plan, &roots, dir, origin, &samples)?
            } else {
                concert_engine::production::mono_wav(&samples)
            };
            write_preview(out, &wav)?;
        }
        Some(Action::Render(out, options)) => {
            println!(
                "{}",
                render::build(&mut report, &plan, &roots, out, None, options)?
            )
        }
        Some(Action::Remix(out, previous)) => println!(
            "{}",
            render::build(
                &mut report,
                &plan,
                &roots,
                out,
                Some(previous),
                Default::default()
            )?
        ),
        None if json => println!("{}", serde_json::to_string_pretty(&report)?),
        None => print_report(&report, ok),
    }
    Ok(if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn write_preview(out: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    fs::File::create_new(out)?.write_all(bytes)
}

fn print_report(report: &Value, ok: bool) {
    for (key, title) in [("resources", "Resources"), ("cast", "Cast")] {
        if fields(&report[key]).next().is_some() {
            println!("{title}")
        }
        for (name, v) in fields(&report[key]) {
            if key == "resources" {
                println!("  {name}: {}", string(v));
                continue;
            }
            println!("  {name}: {}", string(&v["part"]));
            for (k, item) in fields(v).filter(|(k, _)| *k != "part") {
                if item.is_array() {
                    println!(
                        "    {k}: [{}]",
                        list(item)
                            .iter()
                            .map(|s| format!("'{}'", string(s)))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                } else {
                    println!("    {k}: {}", string(item))
                }
            }
        }
    }
    for d in list(&report["diagnostics"]) {
        let mut location = string(&d["file"]).to_owned();
        if let Some(p) = d["position"].as_str() {
            location += &format!(" ({}, {p})", string(&d["part"]))
        } else if !string(&d["field"]).is_empty() {
            location += &format!("#{}", string(&d["field"]))
        }
        let line = format!(
            "{location}: {} [{}] {}",
            string(&d["severity"]),
            string(&d["code"]),
            string(&d["message"])
        );
        if d["severity"] == "error" {
            eprintln!("{line}")
        } else {
            println!("{line}")
        }
    }
    let file = string(&report["production"]);
    if ok {
        println!("Production checks passed: {file}")
    } else {
        eprintln!("Production checks failed: {file}")
    }
}
