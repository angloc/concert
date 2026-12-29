//! Native build identity. Resolve the same inputs again before reusing dry tracks.
use super::*;
use concert_engine::production::{self, Recording, Stage, Track, TrackKind};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    error::Error,
    io::{self, Write},
};

pub(super) fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

pub(super) fn load(out: &Path) -> Result<Value, Box<dyn Error>> {
    let previous: Value = serde_json::from_slice(
        &fs::read(out.join("manifest.json"))
            .map_err(|e| format!("cannot load completed build: {e}"))?,
    )?;
    if previous["format_version"] != 1
        || previous["build"]["version"] != 1
        || previous["ok"] != true
    {
        return Err("unsupported native build manifest. Run concert render".into());
    }
    Ok(previous)
}

pub(super) fn clock(previous: &Value, performed: &Value) -> Result<usize, Box<dyn Error>> {
    let audio = &previous["audio"];
    let frames = production::frame_count(performed["seconds"].as_f64().ok_or("missing clock")?);
    if audio["mix"] != "mix.wav"
        || audio["frames"] != frames
        || audio["sample_rate"] != 44100
        || audio["channels"] != 2
    {
        return Err("invalid recording clock".into());
    }
    Ok(frames)
}

pub(super) fn recording(
    out: &Path,
    previous: &Value,
    name: &str,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let file = out.join(name);
    if !file.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err(format!("missing recording {name}").into());
    }
    let bytes = fs::read(file)?;
    if previous["build"]["files"][name] != digest(&bytes) {
        return Err(format!("recording changed: {name}. Run concert render").into());
    }
    Ok(bytes)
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

struct Slot {
    file: String,
    angle: f64,
    backing: bool,
}

pub(super) struct Layout {
    tracks: Vec<Slot>,
    stems: Value,
    pub mix: Value,
}

impl Layout {
    pub fn new(lead: &str, mix: Value) -> Self {
        Self {
            tracks: Vec::new(),
            stems: json!({(lead):"voice.wav"}),
            mix,
        }
    }

    pub fn add(&mut self, role: &str, key: &str, angle: f64, backing: bool) -> Result<(), String> {
        let file = format!("stem_{key}.wav");
        // The lone undirected piper and footfalls share one physical stem.
        if self.tracks.iter().any(|slot| slot.file == file) {
            return Ok(());
        }
        if self.stems.get(role).is_some() {
            return Err(format!("cast name {role} conflicts with the effects stem"));
        }
        self.stems[role] = json!(file);
        self.tracks.push(Slot {
            file,
            angle,
            backing,
        });
        Ok(())
    }

    fn order(&self) -> Value {
        self.tracks.iter().map(|slot| json!(slot.file)).collect()
    }

    pub fn reuse(
        &self,
        out: &Path,
        previous: &Value,
        saved: &Value,
        report: &Value,
        excerpt: Option<(f64, &[f64])>,
    ) -> Result<Recording, Box<dyn Error>> {
        let old = &previous["build"];
        if old["inputs"] != saved["inputs"] {
            return Err("recording inputs changed. Run concert render".into());
        }
        // Use names derived from the current cast for all file access.
        let audio = &previous["audio"];
        if old["order"] != self.order()
            || audio["stems"] != self.stems
            || fields(&old["files"]).count() != self.tracks.len() + 2
            || fields(&old["stage"]).count() != self.tracks.len() + 1
        {
            return Err("invalid build track list".into());
        }
        let frames = clock(previous, &report["structure"]["performed"])?;
        let read = |name: &str| recording(out, previous, name);
        // Protect an externally edited master before committing a replacement.
        read("mix.wav")?;
        let voice = read("voice.wav")?;
        let mut tracks = Vec::with_capacity(self.tracks.len());
        for &Slot {
            ref file,
            angle,
            backing,
        } in &self.tracks
        {
            let meta = &old["stage"][file];
            tracks.push(Track {
                audio: read(file)?,
                angle,
                kind: if backing {
                    TrackKind::Backing
                } else if serde_json::from_value(meta["distant"].clone())? {
                    TrackKind::Distant
                } else {
                    TrackKind::Instrument
                },
                stage: Stage {
                    position: if backing {
                        production::backing_position(angle)
                    } else {
                        serde_json::from_value(meta["position"].clone())?
                    },
                    send: serde_json::from_value(meta["send"].clone())?,
                    width: serde_json::from_value(meta["width"].clone())?,
                    gain: serde_json::from_value(meta["gain"].clone())?,
                    recording_gain: serde_json::from_value(meta["recording_gain"].clone())?,
                },
            });
        }
        let lead = string(&saved["inputs"]["lead"]);
        let level = saved["inputs"]["cast"][lead]["level_lufs"].as_f64();
        let mut mix = self.mix.clone();
        let (frames, voice) = if let Some((origin, samples)) = excerpt {
            for track in &mut tracks {
                track.excerpt(frames, origin, samples.len())?;
            }
            mix["room"] = json!(false);
            for key in ["fade", "room_change"] {
                mix.as_object_mut().unwrap().remove(key);
            }
            (samples.len(), production::mono_wav(samples))
        } else {
            (frames, voice)
        };
        Ok(production::remix(
            frames,
            voice,
            tracks,
            &mix,
            &report["structure"]["performed"]["cues"],
            level,
        )?)
    }

    pub fn publish(
        self,
        out: &Path,
        report: &mut Value,
        mut saved: Value,
        audio: Recording,
        original: Option<&Value>,
    ) -> Result<String, Box<dyn Error>> {
        if audio.stems.len() != self.tracks.len() {
            return Err("stem count does not match the manifest".into());
        }
        report["audio"] = json!({
            "frames": audio.frames, "sample_rate": audio.sample_rate, "channels": 2,
            "mix": "mix.wav", "stems": self.stems,
            "settings": self.mix
        });
        saved["room"] = json!(audio.room);
        saved["target_lufs"] = json!(audio.target_lufs);
        saved["order"] = self.order();
        saved["stage"]["voice.wav"] = json!({
            "angle":audio.voice_angle, "position":audio.voice_position,
            "send":audio.voice_send, "target_lufs":audio.voice_target_lufs
        });
        if original.is_none() {
            fs::create_dir(out)?;
        }
        let mut hashes = original.cloned().unwrap_or_else(|| json!({}));
        let mut save = |name: &str, data: Vec<u8>| -> io::Result<()> {
            if original.is_none() {
                write(&out.join(name), &data)?;
                hashes[name] = json!(digest(&data));
            }
            Ok(())
        };
        save("voice.wav", audio.voice)?;
        for (slot, track) in self.tracks.iter().zip(audio.stems) {
            let file = &slot.file;
            let stage = track.stage;
            saved["stage"][file] = json!({
                "angle":track.angle, "distant":track.kind == TrackKind::Distant, "position":stage.position,
                "send":stage.send, "width":stage.width, "gain":stage.gain,
                "recording_gain":stage.recording_gain
            });
            save(file, track.audio)?;
        }
        hashes["mix.wav"] = json!(digest(&audio.mix));
        saved["files"] = hashes;
        report["build"] = saved;
        let text = serde_json::to_string_pretty(report)?;
        if original.is_some() {
            replace(out, &audio.mix, text.as_bytes())?;
        } else {
            write(&out.join("mix.wav"), &audio.mix)?;
            write(&out.join(".manifest.tmp"), text.as_bytes())?;
            fs::rename(out.join(".manifest.tmp"), out.join("manifest.json"))?;
        }
        Ok(text)
    }
}

fn write(path: &Path, data: &[u8]) -> io::Result<()> {
    fs::File::create_new(path)?.write_all(data)
}

// Stage both files on the destination filesystem. Preserve the previous
// master until the new manifest is in place.
fn replace(out: &Path, mix: &[u8], report: &[u8]) -> io::Result<()> {
    let temp = out.join(".remix");
    fs::create_dir(&temp)?;
    let master = out.join("mix.wav");
    let backup = temp.join("previous.wav");
    let mut keep_backup = false;
    let result = (|| {
        write(&temp.join("mix.wav"), mix)?;
        write(&temp.join("manifest.json"), report)?;
        if fs::hard_link(&master, &backup).is_err() {
            fs::copy(&master, &backup)?;
        }
        fs::rename(temp.join("mix.wav"), &master)?;
        if let Err(error) = fs::rename(temp.join("manifest.json"), out.join("manifest.json")) {
            keep_backup = true;
            fs::rename(&backup, &master)?;
            keep_backup = false;
            return Err(error);
        }
        Ok(())
    })();
    if !keep_backup {
        let _ = fs::remove_dir_all(temp);
    }
    result
}
