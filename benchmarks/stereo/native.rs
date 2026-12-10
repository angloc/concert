use crate::Request;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::{Duration, Instant};

pub(crate) fn run() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [runs, input, output] = args.as_slice() else {
        return Err(concat!(
            "usage: ",
            env!("CARGO_PKG_NAME"),
            " RUNS REQUEST_DIRECTORY OUTPUT_DIRECTORY"
        )
        .into());
    };
    let runs: usize = runs.to_str().ok_or("invalid run count")?.parse()?;
    if runs == 0 {
        return Err("run count must be positive".into());
    }
    let mut files = fs::read_dir(input)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()?;
    files.sort();
    let requests = files
        .iter()
        .map(|file| Request::decode(&fs::read(file)?).map_err(Into::into))
        .collect::<Result<Vec<_>, Box<dyn Error>>>()?;

    let mut durations = Vec::new();
    for run in 0..runs {
        let mut elapsed = Duration::ZERO;
        for (path, request) in files.iter().zip(&requests) {
            let start = Instant::now();
            let channels = request.render();
            elapsed += start.elapsed();
            if run == runs - 1 {
                let dest = Path::new(output).join(path.file_name().ok_or("missing output name")?);
                let mut file = BufWriter::new(File::create(dest)?);
                for sample in channels.into_iter().flatten() {
                    file.write_all(&sample.to_le_bytes())?;
                }
                file.flush()?;
            }
        }
        durations.push(elapsed.as_secs_f64());
    }
    let status = fs::read_to_string("/proc/self/status")?;
    let peak = status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))
        .and_then(|line| line.split_whitespace().next())
        .ok_or("Linux peak resident memory is unavailable")?
        .parse::<usize>()?;
    println!(r#"{{"processor_wall_seconds":{durations:?},"process_peak_rss_kib":{peak}}}"#);
    Ok(())
}
