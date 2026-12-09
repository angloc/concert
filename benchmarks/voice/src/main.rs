use concert_voice::Request;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Instant;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [runs, input, output] = args.as_slice() else {
        return Err("usage: concert-voice RUNS REQUEST_DIRECTORY OUTPUT_DIRECTORY".into());
    };
    let runs: usize = runs.to_str().ok_or("invalid run count")?.parse()?;
    if runs == 0 {
        return Err("run count must be positive".into());
    }
    let request = Request::decode(&fs::read(Path::new(input).join("voice.bin"))?)?;
    let mut times = Vec::with_capacity(runs);
    for run in 0..runs {
        let start = Instant::now();
        let phrase = request.render();
        times.push(start.elapsed().as_secs_f64());
        if run == runs - 1 {
            let mut out = BufWriter::new(File::create(Path::new(output).join("voice.bin"))?);
            out.write_all(&concert_voice::SAMPLE_RATE.to_le_bytes())?;
            out.write_all(&1_u32.to_le_bytes())?;
            out.write_all(&phrase.first.to_le_bytes())?;
            out.write_all(&(phrase.samples.len() as u32).to_le_bytes())?;
            for sample in phrase.samples {
                out.write_all(&sample.to_le_bytes())?;
            }
            out.flush()?;
        }
    }
    let memory = fs::read_to_string("/proc/self/status")?;
    let peak: usize = memory
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))
        .and_then(|line| line.split_whitespace().next())
        .ok_or("Linux peak resident memory is unavailable")?
        .parse()?;
    println!(r#"{{"processor_wall_seconds":{times:?},"process_peak_rss_kib":{peak}}}"#);
    Ok(())
}
