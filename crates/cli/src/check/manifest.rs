//! Native build identity. Resolve the same inputs again before reusing dry tracks.
use super::*;
use concert_engine::production::Recording;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    error::Error,
    io::{self, Write},
};

fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

pub(super) fn snapshot(
    report: &Value,
    checked: &music::Plan,
    roots: &[PathBuf],
) -> io::Result<Value> {
    // Production and arrangement can both supply stage angles. Record their
    // original bytes separately from the effective settings that affect PCM.
    let mut resources = report["resources"].clone();
    let mut descriptors = json!({});
    for key in ["production", "arrangement"] {
        if let Some(file) = resources.as_object_mut().unwrap().remove(key) {
            descriptors[key] = json!(digest(&fs::read(path(&file))?));
        }
    }
    let mut paths: BTreeSet<_> = fields(&resources).map(|(_, file)| path(file)).collect();
    let mut cast = report["cast"].clone();
    for (role, member) in fields(&report["cast"]) {
        let input = &mut cast[role];
        if member.get("voice").is_some() {
            input["compiled"] = json!(compiled_path(member));
        }
        // All native loudness targets are applied before the WAV is written.
        for key in ["variation", "offset_ms", "level_lufs"] {
            if let Some(value) = checked.docs["members"][role].get(key) {
                input[key] = value.clone();
            }
        }
    }
    for (_, member) in fields(&cast) {
        for key in [
            "score",
            "performance",
            "voice",
            "compiled",
            "accent",
            "instrument",
        ] {
            if let Some(file) = member.get(key) {
                paths.insert(path(file));
            }
        }
    }
    let mut files = json!({});
    for file in paths {
        files[file.to_string_lossy().as_ref()] = json!(digest(&fs::read(file)?));
    }
    Ok(json!({
        "version":1,
        "resource_paths":roots.iter().map(|p|absolute(p)).collect::<Vec<_>>(),
        "descriptors":descriptors,
        "inputs":{
            "lead":report["lead"], "transpose_semitones":checked.shift,
            "resources":resources, "cast":cast, "files":files
        }
    }))
}

pub(super) fn publish(
    out: &Path,
    report: &mut Value,
    mut saved: Value,
    audio: Recording,
    files: Vec<String>,
    stems: Value,
    mix: Value,
) -> Result<String, Box<dyn Error>> {
    if audio.stems.len() != files.len() {
        return Err("stem count does not match the manifest".into());
    }
    report["audio"] = json!({
        "frames": audio.frames, "sample_rate": audio.sample_rate, "channels": 2,
        "mix": "mix.wav", "stems": stems,
        "settings": mix
    });
    saved["room"] = json!(audio.room);
    saved["target_lufs"] = json!(audio.target_lufs);
    saved["order"] = json!(files);
    saved["stage"]["voice.wav"] = json!({
        "angle":audio.voice_angle, "position":audio.voice_position,
        "send":audio.voice_send, "target_lufs":audio.voice_target_lufs
    });
    // Hash the exact WAV buffers while writing them. Publish only a complete report.
    fs::create_dir(out)?;
    let write = |name: &str, data: &[u8]| fs::File::create_new(out.join(name))?.write_all(data);
    let mut hashes = json!({});
    let mut save = |name: &str, data: Vec<u8>| -> io::Result<()> {
        write(name, &data)?;
        hashes[name] = json!(digest(&data));
        Ok(())
    };
    save("voice.wav", audio.voice)?;
    for (file, track) in files.iter().zip(audio.stems) {
        let stage = track.stage;
        saved["stage"][file] = json!({
            "angle":track.angle, "distant":track.distant, "position":stage.position,
            "send":stage.send, "width":stage.width, "gain":stage.gain,
            "recording_gain":stage.recording_gain
        });
        save(file, track.audio)?;
    }
    save("mix.wav", audio.mix)?;
    saved["files"] = hashes;
    report["build"] = saved;
    let text = serde_json::to_string_pretty(report)?;
    write(".manifest.tmp", text.as_bytes())?;
    fs::rename(out.join(".manifest.tmp"), out.join("manifest.json"))?;
    Ok(text)
}
