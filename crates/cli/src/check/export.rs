//! Lossless export from the verified master, without resolving or synthesising the cast.
use super::manifest;
use concert_engine::production::wav_pcm;
use flacenc::{
    bitsink::ByteSink,
    component::BitRepr,
    config::Encoder,
    error::{SourceError, Verify},
    source::{Fill, Source},
};
use serde_json::json;
use std::{error::Error, fs, io::Write, path::Path, process::ExitCode};

// Feed the original bytes a block at a time. Avoid a full-length i32 copy.
struct Stereo<'a>(&'a [u8]);

impl Source for Stereo<'_> {
    fn channels(&self) -> usize {
        2
    }
    fn bits_per_sample(&self) -> usize {
        16
    }
    fn sample_rate(&self) -> usize {
        44100
    }

    fn read_samples<F: Fill>(&mut self, frames: usize, dest: &mut F) -> Result<usize, SourceError> {
        let (block, rest) = self.0.split_at(self.0.len().min(frames * 4));
        if !block.is_empty() {
            dest.fill_le_bytes(block, 2)?;
        }
        self.0 = rest;
        Ok(block.len() / 4)
    }
}

pub fn export(build: &Path, output: &Path) -> Result<ExitCode, Box<dyn Error>> {
    if !output
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("flac"))
        || output.symlink_metadata().is_ok_and(|m| !m.is_file())
    {
        return Err("export needs a separate regular .flac output path".into());
    }
    let saved = manifest::load(build)?;
    let frames = manifest::clock(&saved, &saved["structure"]["performed"])?;
    let master = manifest::recording(build, &saved, "mix.wav")?;
    let source = Stereo(wav_pcm(&master, frames, 2)?);
    let config = Encoder::default().into_verified().map_err(|(_, e)| e)?;
    let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size)?;
    let info = stream.stream_info();
    let mut bytes = ByteSink::new();
    stream.write(&mut bytes)?;

    // Persist by a single rename on the destination filesystem, even for a bare filename.
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(bytes.as_slice())?;
    temp.as_file().sync_all()?;
    temp.persist(output)?;
    println!(
        "{}",
        json!({
            "bytes":bytes.as_slice().len(), "frames":info.total_samples(),
            "sample_rate":info.sample_rate(), "channels":info.channels(),
            "bits_per_sample":info.bits_per_sample(),
            "md5":format!("{:032x}", u128::from_be_bytes(*info.md5_digest()))
        })
    );
    Ok(ExitCode::SUCCESS)
}
