//! File adapter for the shared engine.
mod check;
use concert_engine::{SingerDesign, preview, production::Session, resolve, score, timing};
use std::{
    env,
    error::Error,
    fs,
    io::{self, Read},
    process::ExitCode,
};

const USAGE: &str = "usage: concert-native --version or check [--json|--structure] [--resource-path DIR] PRODUCTION or render FILE --build DIR [--film] [--strict] [--resource-path DIR] or remix --build DIR or export --build DIR --out FILE.flac or plan --production FILE [--editor] or audition FILE CAST LINE OUTPUT or audition FILE --prosody EDIT --line N --out WAV [--performer CAST|--from-render DIR] or (catalogue|resolve|plan) INPUT or (fit|preview|mix) INPUT OUTPUT";

fn run() -> Result<ExitCode, Box<dyn Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args == ["--version"] {
        println!("{}", option_env!("CONCERT_VERSION").unwrap_or("0.0.0"));
        return Ok(ExitCode::SUCCESS);
    }
    let [operation, path, rest @ ..] = args.as_slice() else {
        return Err(USAGE.into());
    };
    if operation == "check" {
        return check::run(&args[1..], None);
    }
    if operation == "export" {
        let [build, flag, output] = rest else {
            return Err(USAGE.into());
        };
        if path != "--build" || flag != "--out" {
            return Err(USAGE.into());
        }
        return check::export(build.as_ref(), output.as_ref());
    }
    if operation == "remix" {
        let [build] = rest else {
            return Err(USAGE.into());
        };
        if path != "--build" {
            return Err(USAGE.into());
        }
        return check::remix(build.as_ref());
    }
    if operation == "render" {
        let [flag, build, resources @ ..] = rest else {
            return Err(USAGE.into());
        };
        let film = resources.first().is_some_and(|s| s == "--film");
        let resources = &resources[usize::from(film)..];
        let strict = resources.first().is_some_and(|s| s == "--strict");
        let resources = &resources[usize::from(strict)..];
        if flag != "--build"
            || !resources
                .chunks(2)
                .all(|pair| pair.len() == 2 && pair[0] == "--resource-path")
        {
            return Err(USAGE.into());
        }
        let mut options = vec![path.clone()];
        options.extend_from_slice(resources);
        return check::run(
            &options,
            Some(check::Action::Render(
                build.as_ref(),
                concert_engine::production::RenderOptions {
                    strict,
                    film: film.then(Vec::new),
                },
            )),
        );
    }
    if operation == "plan" && path == "--production" {
        if let [source, flag] = rest
            && flag == "--editor"
        {
            return check::run(std::slice::from_ref(source), Some(check::Action::Editor));
        }
        let mut options = vec!["--structure".into()];
        options.extend_from_slice(rest);
        return check::run(&options, None);
    }
    if operation == "audition" {
        let action = match rest {
            [name, line, out] => check::Action::Audition(
                name.to_str().ok_or(USAGE)?,
                line.to_str().ok_or(USAGE)?.parse()?,
                out.as_ref(),
            ),
            [flag, edit, l, line, o, out, options @ ..]
                if flag == "--prosody" && l == "--line" && o == "--out" =>
            {
                let (role, take) = match options {
                    [] => (None, None),
                    [key, name] if key == "--performer" => {
                        (Some(name.to_str().ok_or(USAGE)?), None)
                    }
                    [key, dir] if key == "--from-render" => (None, Some(dir.as_ref())),
                    _ => return Err(USAGE.into()),
                };
                let index = line
                    .to_str()
                    .ok_or(USAGE)?
                    .parse::<usize>()?
                    .checked_sub(1)
                    .ok_or("editor lines start at 1")?;
                check::Action::Edited(role, index, out.as_ref(), edit.as_ref(), take)
            }
            _ => return Err(USAGE.into()),
        };
        return check::run(std::slice::from_ref(path), Some(action));
    }
    let mut input = Vec::new();
    if operation == "catalogue" && rest.is_empty() {
        let reader: Box<dyn Read> = if path == "-" {
            Box::new(io::stdin())
        } else {
            Box::new(fs::File::open(path)?)
        };
        reader
            .take(score::MAX_SCORE_BYTES as u64 + 1)
            .read_to_end(&mut input)?;
        io::Write::write_all(
            &mut io::stdout(),
            &score::catalogue(&path.to_string_lossy(), &input)?,
        )?;
        return Ok(ExitCode::SUCCESS);
    }
    if path == "-" {
        io::stdin().read_to_end(&mut input)?;
    } else {
        input = fs::read(path)?;
    }
    match (operation.to_str(), rest) {
        (Some("resolve"), []) => {
            serde_json::to_writer(io::stdout(), &resolve(&serde_json::from_slice(&input)?)?)?
        }
        (Some("plan"), []) => serde_json::to_writer(
            io::stdout(),
            &timing::plan(&serde_json::from_slice(&input)?)?,
        )?,
        (Some("fit"), [out]) => {
            fs::write(out, serde_json::from_slice::<SingerDesign>(&input)?.fit()?)?
        }
        (Some("preview"), [out]) => {
            let mono = preview::render(serde_json::from_slice(&input)?)?;
            fs::write(out, pcm(&mono))?;
        }
        (Some("mix"), [out]) => {
            let plan = Session::default().plan(serde_json::from_slice(&input)?)?;
            let [left, right] = plan.render()?;
            let mut bytes = pcm(&left);
            bytes.extend(pcm(&right));
            fs::write(out, bytes)?;
            serde_json::to_writer(io::stdout(), &plan.events)?;
        }
        _ => return Err(USAGE.into()),
    }
    Ok(ExitCode::SUCCESS)
}

fn pcm(samples: &[f64]) -> Vec<u8> {
    samples
        .iter()
        .flat_map(|&sample| (sample as f32).to_le_bytes())
        .collect()
}

fn main() -> ExitCode {
    match run() {
        Ok(status) => status,
        Err(error) => {
            eprintln!("concert-native: {error}");
            ExitCode::FAILURE
        }
    }
}
