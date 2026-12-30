use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf, process::Command};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}
fn native() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_concert-native"));
    cmd.env_clear().current_dir(std::env::temp_dir());
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        cmd.env("LLVM_PROFILE_FILE", profile);
    }
    cmd
}

fn check() -> Command {
    let mut cmd = native();
    cmd.arg("check");
    cmd
}

#[test]
fn outside_checkout() {
    for (song, count) in [
        ("row-home/production", 0),
        ("leaving-of-liverpool/production", 0),
        ("danny-boy/production", 84),
        ("wild-rover/ensemble", 60),
        ("wild-rover/production", 60),
    ] {
        let path = root().join(format!("songs/{song}.json"));
        let out = check().arg(&path).arg("--json").output().unwrap();
        assert!(
            out.status.success(),
            "{song}: {}{}",
            String::from_utf8_lossy(&out.stderr),
            String::from_utf8_lossy(&out.stdout)
        );
        let report: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(report["resources"]["production"], json!(path));
        assert_eq!(report["diagnostics"].as_array().unwrap().len(), count);
        assert_eq!(report["ok"], true);
        let out = check().arg(path).output().unwrap();
        assert!(out.status.success() && out.stderr.is_empty());
        assert!(String::from_utf8_lossy(&out.stdout).contains("Production checks passed: "));
    }
}

#[test]
fn sparse_and_guided() {
    let dir = std::env::temp_dir().join(format!("concert-check-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let write = |file: &str, data: Value| fs::write(dir.join(file), data.to_string()).unwrap();
    let run = |ok: bool| {
        let out = check()
            .arg("--json")
            .arg(dir.join("production.json"))
            .output()
            .unwrap();
        assert!(
            out.stderr.is_empty(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let report: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(out.status.success(), ok, "{report}");
        assert_eq!(report["ok"], ok);
        report
    };
    let song = root().join("songs/row-home");
    write(
        "production.json",
        json!({"format_version":1,"song":"song.json","cast":{"a":{"part":"Voice","voice":"baritone","accent":"irish-performance"}}}),
    );
    let mut doc = json!({"score":song.join("score.abc"),"lexicon":song.join("lexicon.txt")});
    write("song.json", doc.clone());
    assert!(run(true)["resources"].get("performance").is_none());
    let take = || {
        let file = dir.join("production.json");
        let plan = check().arg("--structure").arg(&file).output().unwrap();
        assert!(plan.status.success());
        let report: Value = serde_json::from_slice(&plan.stdout).unwrap();
        let path = dir.join("line.f32");
        let result = Command::new(env!("CARGO_BIN_EXE_concert-native"))
            .arg("audition")
            .arg(file)
            .args(["a", "0"])
            .arg(&path)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let audio = fs::read(&path).unwrap();
        fs::remove_file(path).unwrap();
        assert!(audio.iter().any(|&v| v != 0));
        (
            report["structure"].clone(),
            audio,
            report["revision"].clone(),
        )
    };
    let automatic = take();
    let mut score = automatic.0["voices"]["a"]["catalogue"].clone();
    score["production"] = json!("production.json");
    assert_eq!(automatic.2.as_str().unwrap().len(), 64);
    let mut edit = json!({"version":5,"production":"production.json","revision":automatic.2,
        "lines":{"2:0":{"syllables":[{},{"shift":1200,"level":"f"},{}]}}});
    let preview = || {
        native()
            .arg("audition")
            .arg(dir.join("production.json"))
            .arg("--prosody")
            .arg(dir.join("edit.json"))
            .args(["--line", "1", "--out"])
            .arg(dir.join("edited.wav"))
            .output()
            .unwrap()
    };
    write("edit.json", edit.clone());
    let edited = preview();
    assert!(
        edited.status.success(),
        "{}",
        String::from_utf8_lossy(&edited.stderr)
    );
    let wav = fs::read(dir.join("edited.wav")).unwrap();
    assert_eq!(&wav[..4], b"RIFF");
    assert!(wav[44..].iter().any(|v| *v != 0));
    assert_ne!(
        wav[44..],
        automatic
            .1
            .chunks_exact(4)
            .flat_map(
                |b| ((f32::from_le_bytes(b.try_into().unwrap()) * 32768.) as i16).to_le_bytes()
            )
            .collect::<Vec<_>>()
    );
    fs::remove_file(dir.join("edited.wav")).unwrap();
    let mut stale = edit.clone();
    stale["revision"] = json!("stale");
    write("edit.json", stale);
    assert!(!preview().status.success());
    edit.as_object_mut().unwrap().remove("revision");
    edit["score"] = score;
    write("edit.json", edit.clone());
    assert!(preview().status.success());
    fs::remove_file(dir.join("edited.wav")).unwrap();
    edit["score"]["lines"][0]["text"] = json!("stale");
    write("edit.json", edit);
    assert!(!preview().status.success());
    assert!(!dir.join("edited.wav").exists());
    doc["performance"] = json!("how.json");
    write("song.json", doc.clone());
    assert_eq!(run(false)["diagnostics"][0]["field"], "/performance");
    write("how.json", json!({"format_version":1}));
    assert_eq!(automatic, take());
    write(
        "how.json",
        json!({"format_version":1,"rules":{"weights":{"phrase_arch":1.0,"final_ritard":0.055,"punctuation":0.012,"duration_contrast":0.008,"high_loud":0.18,"melodic_charge":0.12}}}),
    );
    assert_eq!(automatic, take());
    write(
        "how.json",
        json!({"format_version":1,"phrases":[{"start":"2:0","verse":1}]}),
    );
    run(true);
    let structure = |settings: Value, ok: bool| {
        write(
            "how.json",
            json!({"format_version":1,"phrases":[{"start":"2:0","syllables":settings}]}),
        );
        let result = check()
            .arg("--structure")
            .arg(dir.join("production.json"))
            .output()
            .unwrap();
        let report: Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(result.status.success(), ok, "{report}");
        report["structure"]["voices"]["a"]["events"].clone()
    };
    let original = structure(json!({}), true);
    let changed = structure(
        json!({"2:0":{"join_next_as":"home"},"2:2":{"vowel_pair":{"from":"FLEECE","to":"TRAP","turn":0.35}}}),
        true,
    );
    assert_eq!(original[3], changed[2]);
    assert_eq!(changed[0]["sung_as"], "home");
    for bad in [
        json!({"2:2":{"join_next_as":"row"}}),
        json!({"2:0":{"join_next_as":"row"},"2:1":{"gain_db":2}}),
        json!({"2:0":{"vowel_pair":{"from":"missing","to":"TRAP","turn":0.4}}}),
        json!({"2:0":{"vowel_pair":{"from":"FLEECE","to":"TRAP","turn":0.01}}}),
        json!({"2:0":{"join_next_as":"unknown"}}),
        json!({"2:1":{"late_seconds":-1.0}}),
    ] {
        structure(bad, false);
    }
    // A named interlude can end at the inferred return after a rest.
    write(
        "how.json",
        json!({"format_version":1,"instrumental_sections":[
            {"name":"interlude","before":"4:0","duration_quarters":3,"performed_quarters":3}
        ]}),
    );
    let mut ranged = doc.clone();
    ranged["sections"] = json!({"return":[["4:0","4:0@end"]]});
    write("song.json", ranged);
    run(true);
    let out = check()
        .arg("--structure")
        .arg(dir.join("production.json"))
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["structure"]["sections"]["interlude"], "6");
    assert_eq!(
        report["structure"]["voices"]["a"]["phrases"][1]["start"],
        "4:0"
    );
    write("song.json", doc.clone());
    write("how.json", json!({"format_version":1,"bad/~":1}));
    assert_eq!(run(false)["diagnostics"][0]["field"], "/bad~1~0");
    write("how.json", json!({"format_version":1}));
    doc["pronunciation_guide"] = json!("guide.json");
    write("song.json", doc);
    for (reading, code) in [
        (
            json!({"word":"row","reading":"rów","occurrence":1,"accent":"irish-performance"}),
            "",
        ),
        (json!({"word":"row","reading":"ró̀w"}), "conflicting-stress"),
        (
            json!({"word":"home","reading":"ho-me"}),
            "unassigned-syllable",
        ),
        (
            json!({"word":"row","pronunciation":"missing"}),
            "unavailable-reading",
        ),
    ] {
        write(
            "guide.json",
            json!({"format_version":1,"readings":[reading]}),
        );
        let report = run(code.is_empty());
        if !code.is_empty() {
            assert_eq!(report["diagnostics"][0]["code"], code);
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn sources_and_errors() {
    let dir = std::env::temp_dir().join(format!("concert-sources-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("production.json");
    let write = |name: &str, data: Value| fs::write(dir.join(name), data.to_string()).unwrap();
    let song = root().join("songs/row-home");
    let production = json!({"format_version":1,"song":"./song.json","cast":{"lead":{"part":"Voice","voice":"baritone","accent":"irish-performance"}}});
    let descriptor = json!({"score":"score.abc","lexicon":"lexicon.txt","performance":"how.json","cues":"cues.json"});
    let score = fs::read_to_string(song.join("score.abc")).unwrap();
    let restore = || {
        write("production.json", production.clone());
        write("song.json", descriptor.clone());
        fs::write(dir.join("score.abc"), &score).unwrap();
        for (from, to) in [
            ("lexicon.txt", "lexicon.txt"),
            ("performance.json", "how.json"),
            ("cues.json", "cues.json"),
        ] {
            fs::copy(song.join(from), dir.join(to)).unwrap();
        }
    };
    let run = |cmd: &mut Command, ok: bool| {
        let out = cmd.arg(&file).arg("--json").output().unwrap();
        assert!(
            out.stderr.is_empty(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let report: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(out.status.success(), ok, "{report}");
        report
    };
    let bad = |code: &str, pointer: &str| {
        let report = run(&mut check(), false);
        let d = list_errors(&report);
        assert_eq!(d["code"], code, "{report}");
        if !pointer.is_empty() {
            assert_eq!(d["field"], pointer, "{report}")
        }
        restore()
    };
    restore();
    for folder in ["one", "two"] {
        let path = dir.join(folder).join("singers/baritone");
        fs::create_dir_all(&path).unwrap();
        write(
            &format!("{folder}/singers/baritone/profile.json"),
            json!({"pitch_range_midi":[10,20]}),
        );
    }
    let report = run(
        check()
            .env("CONCERT_PATH", dir.join("one"))
            .arg("--resource-path")
            .arg(dir.join("two")),
        true,
    );
    assert_eq!(
        report["resources"]["voice"],
        json!(dir.join("two/singers/baritone/profile.json"))
    );
    assert_eq!(report["diagnostics"][0]["code"], "out-of-range");
    assert_eq!(
        run(check().env("CONCERT_PATH", dir.join("one")), true)["resources"]["voice"],
        json!(dir.join("one/singers/baritone/profile.json"))
    );
    for (key, value, code, field) in [
        ("song", json!("missing"), "unresolved-resource", "/song"),
        (
            "song",
            json!("./missing.json"),
            "unresolved-resource",
            "/song",
        ),
        ("cast", json!({"a/b":{}}), "invalid-cast", "/cast/a~1b"),
        ("cast", json!({"a":{}}), "invalid-cast", "/cast/a"),
        ("lead", json!("missing"), "invalid-cast", "/lead"),
        (
            "mix",
            json!({"fade":["unknown","outro"]}),
            "invalid-mix-cue",
            "/mix/fade/0",
        ),
        (
            "mix",
            json!({"room_change":{"cue":"unknown"}}),
            "invalid-mix-cue",
            "/mix/room_change/cue",
        ),
        ("arrangement", json!("wrong.json"), "wrong-song", "/song"),
    ] {
        write("wrong.json", json!({"song":"elsewhere"}));
        let mut p = production.clone();
        p[key] = value;
        write("production.json", p);
        bad(code, field);
    }
    for (key, value, code) in [
        ("voice", json!("no-singer"), "unresolved-resource"),
        ("part", json!("missing"), "invalid-part"),
        ("from_arrangement", json!(true), "invalid-cast"),
        ("sections", json!(["absent"]), "invalid-section"),
        ("voice", json!("bad.json"), "invalid-profile"),
    ] {
        write("bad.json", json!({"pitch_range_midi":[66,20]}));
        let mut p = production.clone();
        p["cast"]["lead"][key] = value;
        write("production.json", p);
        bad(code, "");
    }
    for (cue, key) in [
        (json!({"word":"moon","occurrence":1,"edge":"onset"}), "word"),
        (json!({"section":"missing"}), "section"),
        (json!({"at":"23:0"}), "at"),
        (json!({"at":"1:9"}), "at"),
        (json!({"at":"bad"}), "at"),
    ] {
        write(
            "cues.json",
            json!({"format_version":1,"cues":{"light/on":cue}}),
        );
        bad("invalid-cue", &format!("/cues/light~1on/{key}"))
    }
    for (selection, ok) in [
        (json!([["2:0", "4:0@end"]]), true),
        (json!([["2:0", "8:0"]]), false),
        (json!([["4:0", "2:0"]]), false),
        (json!([{"verse":88}]), false),
    ] {
        let mut d = descriptor.clone();
        d["sections"] = json!({"part":selection});
        write("song.json", d);
        if ok {
            run(&mut check(), true);
        } else {
            bad("invalid-section", "/sections/part")
        }
    }
    for (data, code) in [
        (
            json!({"format_version":1,"phrases":[{"start":"1:0"}]}),
            "invalid-phrase",
        ),
        (
            json!({"format_version":1,"phrases":[{"start":"4:0"},{"start":"2:0"}]}),
            "invalid-performance",
        ),
        (
            json!({"format_version":1,"phrases":[{}]}),
            "invalid-setting",
        ),
        (
            json!({"format_version":1,"phrases":[{"start":"2:0","tempo":{"final_stretch":0}}]}),
            "invalid-setting",
        ),
        (
            json!({"format_version":1,"instrumental_sections":[{"name":"intro","before":"4:1","duration_quarters":3,"performed_quarters":3}]}),
            "invalid-section",
        ),
        (
            json!({"format_version":1,"phrases":[{"start":"2:0","syllables":{"4:0":{}}},{"start":"4:0"}]}),
            "invalid-syllable",
        ),
        (
            json!({"format_version":1,"phrases":[{"start":"2:0","words":{"3:0":{}}}]}),
            "invalid-word",
        ),
        (
            json!({"format_version":1,"phrases":[{"start":"2:0","tempo":{"pickup_quarters":"1/0"}}]}),
            "invalid-setting",
        ),
        (
            json!({"format_version":1,"instrumental_sections":[{"name":"open","duration_quarters":"bad","performed_quarters":3}]}),
            "invalid-setting",
        ),
        (json!([]), "invalid-setting"),
        (json!({}), "invalid-setting"),
    ] {
        write("how.json", data);
        bad(code, "");
    }
    for (replacement, code) in [
        (score.replace("Q:1/4=90\n", ""), "invalid-tempo"),
        (
            score.replace("Row row home Row row home", "Row row home Row row"),
            "unassigned-syllable",
        ),
        (score.replace("Row", "Moon"), "unknown-word"),
        (score.replace("E F G", "E F G2"), "bar-length"),
        ("broken".into(), "invalid-score"),
    ] {
        fs::write(dir.join("score.abc"), replacement).unwrap();
        bad(code, "")
    }
    for (lex, code) in [
        ("row R GOAT1\nrow R GOAT1", "invalid-lexicon"),
        ("row R GOAT1 GOAT1", "lyric-syllables"),
        ("row R UNKNOWN1", "invalid-lexicon"),
    ] {
        fs::write(dir.join("lexicon.txt"), lex).unwrap();
        bad(code, "")
    }
    // Keep the instrumented run short. With both seats hard left, a dry
    // master has a silent right channel even though the harp stem is stereo.
    let mut pair = production;
    pair["arrangement"] = json!("band.json");
    pair["cast"]["player"] = json!({"instrument":"lever-harp"});
    pair["mix"] = json!({"room":false,"stage_degrees":{"voice":-90}});
    write("production.json", pair.clone());
    write(
        "band.json",
        json!({"score":"band.abc","cast":{"player":{"part":"Harp","stage_degrees":-90}}}),
    );
    let part = |file: &str, name: &str, notes: &str| {
        fs::write(
            dir.join(file),
            format!("X:1\nM:1/4\nL:1/4\nQ:1/4=90\nV:V name=\"{name}\"\nK:C\n[V:V] {notes}\n"),
        )
        .unwrap();
    };
    part("score.abc", "Voice", "E |]\nw: Row");
    part("band.abc", "Harp", "!arpeggio![C,CE] |]");
    let bare = json!({"score":"score.abc","lexicon":"lexicon.txt"});
    let mut directed = bare.clone();
    directed["performance"] = json!("player.json");
    write("song.json", directed.clone());
    write(
        "player.json",
        json!({"format_version":1,"players":{"Harp":{
            "seed":21,"roll_centre":0.35,"lay_back_seconds":0.04,
            "timing_spread_seconds":0.007,"velocity_spread":0.022,
            "overrides":{"1:0:60":{"order":0,"velocity":0.45},"1:0:64":{"order":1},
            "1:0:48":{"order":2,
                "start":{"offset_quarters":0.25,"offset_seconds":0.02},
                "ring_seconds":0.2,"kind":"harm","final_velocity":0.6
            }}
        }}}),
    );
    let build = dir.join("take");
    part("score.abc", "Voice", "E/16 z15/16 |]\nw: Row");
    let rejected = native()
        .arg("render")
        .arg(&file)
        .arg("--build")
        .arg(&build)
        .arg("--strict")
        .output()
        .unwrap();
    let diagnostic = String::from_utf8_lossy(&rejected.stderr);
    assert!(
        !rejected.status.success() && diagnostic.contains("vocal shortfall"),
        "{diagnostic}"
    );
    assert!(!build.exists());
    part("score.abc", "Voice", "E |]\nw: Row");
    let render = || {
        native()
            .arg("render")
            .arg(&file)
            .arg("--build")
            .arg(&build)
            .arg("--film")
            .output()
            .unwrap()
    };
    let read = |file: &str| fs::read(build.join(file)).unwrap();
    let checked_take = || {
        let out = render();
        assert!(
            out.status.success(),
            "{}{}",
            String::from_utf8_lossy(&out.stderr),
            String::from_utf8_lossy(&out.stdout)
        );
        let report: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&read("manifest.json")).unwrap(),
            report
        );
        let saved = &report["build"];
        assert_eq!(saved["version"], 1);
        assert!(
            saved["resource_paths"]
                .as_array()
                .unwrap()
                .contains(&json!(root()))
        );
        let inputs = &saved["inputs"];
        let compiled = PathBuf::from(report["cast"]["lead"]["voice"].as_str().unwrap())
            .with_file_name("compiled.voice");
        assert_eq!(inputs["cast"]["lead"]["compiled"], json!(compiled));
        for path in [
            compiled,
            dir.join("band.abc"),
            PathBuf::from(report["cast"]["player"]["instrument"].as_str().unwrap()),
        ] {
            assert_eq!(
                inputs["files"][path.to_str().unwrap()],
                format!("{:x}", Sha256::digest(fs::read(&path).unwrap()))
            );
        }
        assert!(inputs["cast"]["player"].get("stage_degrees").is_none());
        let audio = &report["audio"];
        assert_eq!(saved["stage"]["voice.wav"]["angle"], -90.);
        assert_eq!(saved["room"], false);
        let count = audio["stems"].as_object().unwrap().len();
        assert_eq!(saved["stage"].as_object().unwrap().len(), count);
        assert_eq!(saved["files"].as_object().unwrap().len(), count + 1);
        let frames = (report["structure"]["performed"]["seconds"]
            .as_f64()
            .unwrap()
            * 44100.)
            .round() as usize;
        assert_eq!(audio["frames"], frames);
        assert_eq!(audio["sample_rate"], 44100);
        let files = audio["stems"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(role, file)| (role.as_str(), file));
        for (role, file) in files.chain([("master", &audio["mix"])]) {
            let channels = if role == "lead" { 1 } else { 2 };
            let bytes = read(file.as_str().unwrap());
            assert_eq!(
                saved["files"][file.as_str().unwrap()],
                format!("{:x}", Sha256::digest(&bytes))
            );
            assert_eq!(&bytes[..4], b"RIFF");
            assert_eq!(bytes.len(), 44 + frames * channels * 2);
            assert_eq!(bytes[22] as usize, channels);
            let silent = report["cast"][role]["sections"] == json!([]);
            assert_eq!(bytes[44..].iter().all(|&x| x == 0), silent, "{role}");
        }
        report
    };
    let first_take = checked_take();
    let film = &first_take["film"];
    assert_eq!(film["cr"], 200);
    assert!(
        film["f0"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v.as_f64().unwrap() > 0.)
    );
    assert_eq!(
        film["f0"].as_array().unwrap().len(),
        film["db"].as_array().unwrap().len()
    );
    assert_eq!(film["phrases"][0][0]["ph"], "R");
    let score = native()
        .args(["plan", "--production"])
        .arg(&file)
        .arg("--editor")
        .output()
        .unwrap();
    assert!(
        score.status.success(),
        "{}",
        String::from_utf8_lossy(&score.stderr)
    );
    let mut edit: Value = serde_json::from_slice(&score.stdout).unwrap();
    assert_eq!(edit["score"]["lines"][0]["text"], "Row");
    edit["lines"]["1:0"] = json!({"syllables":[{"level":"f"}]});
    write("line.json", edit);
    let excerpt = dir.join("line.wav");
    let with_band = || {
        native()
            .arg("audition")
            .arg(&file)
            .arg("--prosody")
            .arg(dir.join("line.json"))
            .args(["--line", "1", "--out"])
            .arg(&excerpt)
            .arg("--from-render")
            .arg(&build)
            .output()
            .unwrap()
    };
    let result = with_band();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let stereo = fs::read(&excerpt).unwrap();
    assert_eq!(stereo[22], 2);
    assert!(stereo[44..].iter().any(|x| *x != 0));
    fs::remove_file(&excerpt).unwrap();
    let harp = read("stem_harp.wav");
    fs::write(build.join("stem_harp.wav"), b"changed").unwrap();
    assert!(!with_band().status.success());
    assert!(!excerpt.exists());
    fs::write(build.join("stem_harp.wav"), &harp).unwrap();
    // Python do_harp and do_guitar, left channel, one PCM step for rounding.
    let check_samples = |stem: &[u8], samples: &[(usize, i16)]| {
        for &(frame, reference) in samples {
            let offset = 44 + 4 * frame;
            let value = i16::from_le_bytes([stem[offset], stem[offset + 1]]);
            assert!(value.abs_diff(reference) <= 1, "frame {frame}: {value}");
        }
    };
    check_samples(
        &harp,
        &[
            (8000, -1901),
            (9000, 4507),
            (11500, 471),
            (15800, 203),
            (18000, -1695),
            (21000, -1802),
            (24500, 1095),
            (30000, 2275),
        ],
    );
    write("song.json", bare);
    let original = read("mix.wav");
    assert!(
        original[44..]
            .chunks_exact(4)
            .all(|frame| frame[2..] == [0, 0])
    );
    assert!(!render().status.success());
    assert_eq!(original, read("mix.wav"));

    let voice = read("voice.wav");
    fs::write(
        dir.join("band.abc"),
        format!(concat!(
            "X:1\nM:1/4\nL:1/4\nQ:1/4=90\nV:V name=\"Harp\"\nV:B name=\"Bass\"\nV:S name=\"Strings\"\nV:F name=\"Section\"\nV:D name=\"Drum\" clef=perc\nV:W name=\"Whistle\"\nV:P name=\"Pipes\"\nK:C\n",
            "[V:V] v!arpeggio![CEG]/4-[CEG]/4 u!arpeggio!.[CEG]/ |]\n[V:B] C, |]\n",
            "[V:S] {0}\n[V:F] {0}\n[V:D] !mf!!accent!C/4-C/4 z/4 .C/4 |]\n[V:W] !mf!(D/4E/4) z/4 G/4 |]\n[V:P] !mf![GC,C]/4-[GC,C]/2 [D,AD]/4 |]\n"
        ), r#""^pizz."E/8 F/8 "^arco."v(C/4D/4) uF/4 |]"#
        ),
    )
    .unwrap();
    let guitar = |instrument: &str| {
        fs::remove_dir_all(&build).unwrap();
        let mut take = pair.clone();
        take["cast"]["player"]["instrument"] = json!(instrument);
        write("production.json", take);
        let mut manifest = checked_take();
        assert_eq!(manifest["audio"]["stems"]["player"], "stem_guitar.wav");
        assert_eq!(voice, read("voice.wav"));
        assert!(!build.join("stem_harp.wav").exists());
        (
            read("stem_guitar.wav"),
            read("mix.wav"),
            manifest["build"].take(),
        )
    };
    let steel = guitar("acoustic-guitar");
    // The tie must not excite a second attack.
    check_samples(
        &steel.0,
        &[
            (500, 532),
            (7000, 77),
            (14000, 178),
            (17000, -252),
            (19500, -138),
            (25000, -2),
        ],
    );
    assert_ne!(original, steel.1);
    let nylon = guitar("nylon-guitar");
    // Compare high-frequency emphasis independently of playback gain.
    // Use the first channel of the stereo PCM16 stems.
    let brightness = |wav: &[u8]| {
        let (mut energy, mut change, mut previous) = (0., 0., 0.);
        for frame in wav[44..].chunks_exact(4) {
            let x = f64::from(i16::from_le_bytes([frame[0], frame[1]]));
            energy += x * x;
            change += (x - previous) * (x - previous);
            previous = x;
        }
        assert!(energy > 0.);
        change / energy
    };
    assert!(brightness(&nylon.0) < 0.8 * brightness(&steel.0));
    assert!(steel.1 != nylon.1);
    assert_ne!(steel.2["inputs"], nylon.2["inputs"]);
    assert!(nylon == guitar("nylon-guitar"), "nylon repeat changed");
    assert!(steel == guitar("acoustic-guitar"), "steel did not restore");

    fs::remove_dir_all(&build).unwrap();
    // Reuse both dry references. The two guitars share a part but sit
    // on opposite sides. The harp reads a different line on the same clock.
    pair["cast"]["player"]["instrument"] = json!("acoustic-guitar");
    pair["cast"]["second"] = json!({"part":"Harp","instrument":"nylon-guitar","stage_degrees":90});
    // The three voices share a written note but enter independently.
    pair["lead"] = json!("lead");
    pair["cast"]["lead"]["offset_ms"] = json!(20);
    pair["cast"]["lead"]["level_lufs"] = json!(-27);
    pair["cast"]["second"]["offset_ms"] = json!(-40);
    pair["cast"]["second"]["level_lufs"] = json!(-28);
    pair["cast"]["upper"] =
        json!({"part":"Voice","voice":"tenor","accent":"irish-performance","stage_degrees":-45});
    pair["cast"]["answer"] = json!({"part":"Voice","voice":"tenor-2","accent":"irish-performance","stage_degrees":65,"level_lufs":-21,"offset_ms":20,"performance":"answer.json"});
    write(
        "answer.json",
        json!({"format_version":1,"colour":{"plain":[0.4,0.5]},
            "phrases":[{"start":"1:0","verse":1,"mood":"plain","syllables":{"1:0":{"late_seconds":0.21}}}]
        }),
    );
    pair["cast"]["bass"] = json!({"part":"Bass","instrument":"lever-harp"});
    pair["cast"]["drones"] = json!({"part":"Pipes","instrument":"reed-pipes"});
    pair["cast"]["piper"] = json!({"part":"Whistle","instrument":"low-whistle"});
    pair["cast"]["drummer"] = json!({"part":"Drum","instrument":"bodhran"});
    pair["cast"]["cello"] = json!({"part":"Strings","instrument":"cello"});
    pair["cast"]["fiddle"] = json!({"part":"Section","instrument":"fiddle"});
    directed["sections"] = json!({"entry":[["1:0","1:0@end"]]});
    for name in [
        "lead", "answer", "second", "drones", "fiddle", "drummer", "piper",
    ] {
        pair["cast"][name]["sections"] = json!(["entry"]);
    }
    pair["cast"]["resting"] = json!({"part":"Harp","instrument":"acoustic-guitar","sections":[]});
    pair["cast"]["silent"] =
        json!({"part":"Voice","voice":"tenor","accent":"irish-performance","sections":[]});
    directed["cues"] = json!("cues.json");
    pair["mix"]["room_change"] = json!({"cue":"cut","offset_seconds":-0.5});
    write(
        "cues.json",
        json!({"format_version":1,"cues":{
            "entry":{"at":"1:0"}, "cut":{"elapsed_seconds":0.5}
        }}),
    );
    write("song.json", directed);
    write(
        "player.json",
        json!({"format_version":1,"footfalls":[
            {"at_quarters":0,"weight":0.45},
            {"at_quarters":"1/2","offset_seconds":0.013,"weight":0.8}
        ],"players":{"Drum":{"lay_back_seconds":0.01},"Pipes":{
            "seed":9,"overrides":{"1:0:67":{"start":{"offset_seconds":0.01},"controls":{
                "seed":17,"peak":0.85,"shape_quarters":[["1/8",0.7],[0.375,1],["5/8",0.2],["3/4",0]]
            }}}
        },"Whistle":{
            "phrases":{"1:3/4":{}},
            "overrides":{
                "1:0:62":{"controls":{"b":[0.4,0.58,0.58],"slide":-70,"st":0.16}},
                "1:1/4:64":{"controls":{"cut":2},"duration_precision":4},
                "1:3/4:67":{"controls":{"rel":0.07}}
            }
        },"Section":{
            "players":2,"seed":17,
            "phrases":{"1:1/4":{"players":1,"gain":0.8,"order":3},"1:3/4":{"players":3}},
            "overrides":{"1:1/4:60":{"controls":{"dyn":[0.2,0.5,0.4],"att":0.03}}}
        }}}),
    );
    pair["mix"]["stage_degrees"]["harp"] = json!(-90);
    pair["mix"]["stage_degrees"]["other"] = json!(-90);
    pair["mix"]["stage_degrees"]["whistle"] = json!(-90);
    pair["mix"]["stage_degrees"]["bodhran"] = json!(-90);
    pair["mix"]["stage_degrees"]["strings"] = json!(-90);
    for role in ["upper", "bass"] {
        pair["cast"][role]["variation"] = json!({"seed":77,"pitch_cents":8,"timing_ms":6});
    }
    write("production.json", pair.clone());
    let manifest = checked_take();
    let saved = &manifest["build"];
    assert_eq!(saved["stage"]["stem_guitar_second.wav"]["angle"], 90.);
    assert_eq!(
        saved["stage"]["stem_voice_answer.wav"]["send"],
        json!([0.42, 0.42])
    );
    assert_eq!(saved["stage"]["voice.wav"]["target_lufs"], -27.);
    assert_eq!(saved["inputs"]["cast"]["answer"]["level_lufs"], -21);
    assert_eq!(saved["inputs"]["cast"]["bass"]["variation"]["seed"], 77);
    assert_eq!(saved["inputs"]["cast"]["second"]["offset_ms"], -40);
    let stage = &manifest["audio"]["settings"]["stage_degrees"];
    assert_eq!(stage["guitar_player"], -90);
    assert_eq!(stage["guitar_second"], 90);
    let stems = &manifest["audio"]["stems"];
    assert_eq!(stems.as_object().unwrap().len(), 14);
    assert_eq!(stage["voice_upper"], -45);
    assert_eq!(stage["voice_answer"], 65);
    assert_eq!(stems["answer"], "stem_voice_answer.wav");
    let track = |role: &str| read(stems[role].as_str().unwrap());
    assert_eq!(
        manifest["structure"]["voices"]["lead"]["events"][0]["start"],
        0.02
    );
    // The existing reference takes give the waveform before delay and gain.
    for (role, original, delay, channels) in
        [("lead", &voice, 882, 1), ("second", &nylon.0, 1764, 2)]
    {
        let dry = track(role);
        // The lead enters late and can breathe before its first note.
        // The guitarist enters early, leaving silence at the end.
        let skip = delay * channels * 2;
        let (before, after) = if role == "lead" {
            (&original[44..], &dry[44 + skip..])
        } else {
            assert!(dry[dry.len() - skip..].iter().all(|&b| b == 0));
            (&original[44 + skip..], &dry[44..])
        };
        let samples = |s: &[u8]| f64::from(i16::from_le_bytes([s[0], s[1]]));
        let mut xx = 0.;
        let mut xy = 0.;
        let mut yy = 0.;
        for (x, y) in before.chunks_exact(2).zip(after.chunks_exact(2)) {
            let (x, y) = (samples(x), samples(y));
            xx += x * x;
            xy += x * y;
            yy += y * y;
        }
        assert!(xy > 0.999 * (xx * yy).sqrt(), "{role}");
        assert!(if role == "lead" {
            yy < xx / 2.
        } else {
            yy > xx * 2.
        });
    }
    let upper = track("upper");
    let answer = track("answer");
    // Breathing precedes the delayed attack. Compare energy rather than silence.
    let energy = |wav: &[u8], start: usize| {
        wav[44 + 4 * start..44 + 4 * (start + 4000)]
            .chunks_exact(4)
            .map(|f| i64::from(i16::from_le_bytes([f[0], f[1]])).pow(2))
            .sum::<i64>()
    };
    assert!(energy(&upper, 0) > 100 * energy(&answer, 0));
    assert!(energy(&answer, 16000) > energy(&upper, 16000));
    let start = manifest["structure"]["voices"]["answer"]["events"][0]["start"]
        .as_f64()
        .unwrap();
    assert!((start - 0.23).abs() < 1e-8);
    assert_eq!(track("player"), steel.0);
    assert_eq!(stems["bass"], "stem_harp_bass.wav");
    check_samples(&track("bass"), &[(500, 89), (5000, -672), (10000, -686)]);
    assert_eq!(stems["drummer"], "stem_bodhran_drummer.wav");
    assert_eq!(stems["piper"], "stem_whistle_piper.wav");
    assert_eq!(stems["drones"], "stem_other_drones.wav");
    // Python do_other: clipped heel, toe, then an overlapping opposite step.
    assert_eq!(stems["footfalls"], "stem_other.wav");
    let feet = track("footfalls");
    check_samples(
        &feet,
        &[
            (100, -477),
            (1300, 553),
            (7700, -325),
            (9100, 341),
            (15500, 44),
            (15900, 175),
            (17000, -2456),
            (24100, -721),
            (29800, 122),
        ],
    );
    check_samples(
        &feet[2..],
        &[(100, -516), (9100, 370), (17000, -2282), (24100, -663)],
    );
    // Python do_other: tied reeds share an authored swell, then a fresh
    // chord takes the written dynamic and the next player seed.
    let pipes = track("drones");
    check_samples(
        &pipes,
        &[
            (800, 0),
            (1350, 25),
            (3100, 98),
            (6300, 89),
            (7700, 413),
            (9800, 264),
            (12200, 101),
            (15500, -262),
            (18800, 47),
            (21300, -13),
            (23250, -2),
            (23750, -35),
            (25100, 37),
            (27700, -15),
            (29900, -1),
            (30900, 4),
        ],
    );
    // The distant right channel arrives 330 frames later.
    assert!(
        pipes[44..]
            .chunks_exact(4)
            .take(441 + 441 + 330)
            .all(|f| f[2..] == [0, 0])
    );
    // Python do_whistle, including the slide, slurred cut, tail and fresh breath.
    check_samples(
        &track("piper"),
        &[
            (60, 3),
            (500, -25),
            (1300, -59),
            (3800, -383),
            (7200, 595),
            (7900, 1299),
            (8700, -781),
            (11200, 1178),
            (14600, -205),
            (16800, -111),
            (21900, 1),
            (23600, 4),
            (26100, -261),
            (28800, -834),
            (30900, 533),
        ],
    );
    let drum = track("drummer");
    // Python bodhran.strike, seeds 791 and 792. The tied hit rings over
    // its continuation, then a rest separates the hand-damped stroke.
    check_samples(
        &drum,
        &[
            (440, 0),
            (444, 310),
            (498, 3015),
            (729, -877),
            (1441, 418),
            (2941, -828),
            (5641, 506),
            (8941, 192),
        ],
    );
    let frames = &drum[44..];
    // Three quarters of the performed beat, plus 10 ms of lay-back.
    let onset = frames.len() / 4 * 3 / 4 + 441;
    assert!(frames[16400 * 4..onset * 4].iter().all(|&v| v == 0));
    check_samples(
        &drum,
        &[
            (onset + 3, 308),
            (onset + 57, 2059),
            (onset + 288, -217),
            (onset + 1000, 380),
            (onset + 2500, -270),
            (onset + 5200, -30),
        ],
    );
    assert!(frames[(onset + 6100) * 4..].iter().all(|&v| v == 0));
    let cello = track("cello");
    let fiddle = track("fiddle");
    assert_eq!(stems["cello"], "stem_strings_cello.wav");
    // Python harp.pluck and bow_string with the same controls, summed
    // before bowed.radiate. Probe both plucks, the slur and the upstroke.
    check_samples(
        &cello,
        &[
            (500, 360),
            (1800, -190),
            (3000, -252),
            (4500, 1049),
            (5500, 580),
            (6600, -406),
            (8800, 304),
            (13000, 1651),
            (17200, -960),
            (21000, -767),
            (26800, -1117),
            (30300, -91),
        ],
    );
    for range in [2000..6800, 8600..14000, 15800..21900, 24900..29500] {
        let samples = 44 + 4 * range.start..44 + 4 * range.end;
        assert_ne!(&cello[samples.clone()], &fiddle[samples.clone()]);
        for stem in [&cello, &fiddle] {
            assert!(stem[samples.clone()].iter().any(|&v| v != 0));
        }
    }
    // The section widens on either side of the centred solo phrase.
    let width = |start: usize, end: usize| {
        fiddle[44 + start * 4..44 + end * 4]
            .chunks_exact(4)
            .map(|f| {
                i16::from_le_bytes([f[0], f[1]]).abs_diff(i16::from_le_bytes([f[2], f[3]])) as usize
            })
            .sum::<usize>()
            / (end - start)
    };
    assert!(width(1000, 6000) > 10);
    assert!(width(19500, 22000) < 5);
    assert!(width(25500, 29500) > 10);
    let master = read("mix.wav");
    assert!(master[44..].chunks_exact(4).any(|f| f[2..] != [0, 0]));
    // Reuse the existing take. Only the master and manifest may change.
    let remix = || {
        native()
            .args(["remix", "--build"])
            .arg(&build)
            .output()
            .unwrap()
    };
    let published = || {
        let out = remix();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let report: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(
            report,
            serde_json::from_slice::<Value>(&read("manifest.json")).unwrap()
        );
        assert_eq!(
            report["build"]["files"]["mix.wav"],
            format!("{:x}", Sha256::digest(read("mix.wav")))
        );
        for file in stems.as_object().unwrap().values() {
            let name = file.as_str().unwrap();
            assert_eq!(
                saved["files"][name],
                format!("{:x}", Sha256::digest(read(name)))
            );
        }
        report
    };
    let mut wet = pair.clone();
    wet["mix"].as_object_mut().unwrap().remove("room_change");
    wet["mix"]["room"] = json!(true);
    wet["mix"]["stage_degrees"]["harp"] = json!(23);
    wet["cast"]["answer"]["stage_degrees"] = json!(-55);
    wet["mix"]["band_db"] = json!(-6);
    write("production.json", wet.clone());
    let changed = published();
    assert_ne!(master, read("mix.wav"));
    assert_eq!(changed["build"]["room"], true);
    let reduced = read("mix.wav");
    wet["mix"]["wet_db"] = json!(-9);
    write("production.json", wet.clone());
    let quieter_room = published();
    assert_ne!(reduced, read("mix.wav"));
    assert_eq!(changed["build"]["stage"], quieter_room["build"]["stage"]);
    wet["mix"]["band_db"] = json!(0);
    write("production.json", wet.clone());
    assert_ne!(
        published()["build"]["files"]["mix.wav"],
        quieter_room["build"]["files"]["mix.wav"]
    );
    assert_eq!(
        changed["build"]["stage"]["stem_voice_answer.wav"]["angle"],
        -55.
    );
    assert_eq!(
        changed["build"]["stage"]["stem_harp_bass.wav"]["angle"],
        23.
    );
    let before_change = read("mix.wav");
    wet["mix"]["room_change"] = pair["mix"]["room_change"].clone();
    write("production.json", wet.clone());
    let moved = published();
    assert_eq!(
        moved["audio"]["settings"]["room_change"],
        wet["mix"]["room_change"]
    );
    assert_ne!(read("mix.wav"), before_change);
    wet["mix"]["fade"] = json!(["entry", "cut"]);
    write("production.json", wet.clone());
    published();
    let faded = read("mix.wav");
    let cut = 44 + 22050 * 4;
    assert!(faded[44..cut].iter().any(|&x| x != 0));
    assert!(faded[cut..].iter().all(|&x| x == 0));
    assert!(before_change[cut..].iter().any(|&x| x != 0));
    write("production.json", pair.clone());
    assert_eq!(published(), manifest);
    assert_eq!(read("mix.wav"), master);
    // Export this same take, then replace it without running another render.
    let output = dir.join("exports/take.FLAC");
    let export = |path: &std::path::Path| {
        native()
            .args(["export", "--build"])
            .arg(&build)
            .arg("--out")
            .arg(path)
            .output()
            .unwrap()
    };
    let encode = || {
        let out = export(&output);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let bytes = fs::read(&output).unwrap();
        let report: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(report["bytes"], bytes.len());
        assert_eq!(report["frames"], manifest["audio"]["frames"]);
        bytes
    };
    let flac = encode();
    let mut reader = claxon::FlacReader::new(flac.as_slice()).unwrap();
    let info = reader.streaminfo();
    assert_eq!(
        (info.sample_rate, info.channels, info.bits_per_sample),
        (44100, 2, 16)
    );
    assert_eq!(info.samples, manifest["audio"]["frames"].as_u64());
    assert_ne!(info.md5sum, [0; 16]);
    let pcm: Vec<_> = reader
        .samples()
        .flat_map(|s| i16::try_from(s.unwrap()).unwrap().to_le_bytes())
        .collect();
    assert_eq!(pcm, master[44..]);
    fs::write(&output, b"previous export").unwrap();
    assert_eq!(encode(), flac);
    assert!(!export(&build.join("mix.wav")).status.success());
    assert_eq!(read("mix.wav"), master);
    let reject = |message: &str| {
        let before = read("manifest.json");
        let out = remix();
        assert!(!out.status.success());
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(error.contains(message), "{error}");
        assert_eq!(read("mix.wav"), master);
        assert_eq!(read("manifest.json"), before);
    };
    let mut reversed = pair.clone();
    reversed["mix"]["fade"] = json!(["cut", "entry"]);
    write("production.json", reversed);
    reject("fade");
    wet["mix"]["wet_db"] = json!(1000);
    write("production.json", wet.clone());
    reject("wet_db");
    wet["mix"]["wet_db"] = json!("loud");
    write("production.json", wet);
    reject("wet_db");
    let mut stale = pair.clone();
    stale["cast"]["answer"]["level_lufs"] = json!(-19);
    write("production.json", stale);
    reject("inputs");
    write("production.json", pair.clone());
    let corrupt = |pointer: &str, value: Value, message: &str| {
        let mut invalid = manifest.clone();
        *invalid.pointer_mut(pointer).unwrap() = value;
        fs::write(build.join("manifest.json"), invalid.to_string()).unwrap();
        reject(message);
    };
    corrupt("/build/version", json!(2), "unsupported");
    corrupt(
        "/build/resource_paths",
        json!(["relative"]),
        "resource paths",
    );
    corrupt("/build/order/0", json!("../other.wav"), "track");
    corrupt("/audio/frames", json!(1), "clock");
    corrupt("/build/files/mix.wav", json!("wrong"), "mix.wav");
    assert!(!export(&output).status.success());
    assert_eq!(fs::read(&output).unwrap(), flac);
    assert_eq!(fs::read_dir(output.parent().unwrap()).unwrap().count(), 1);
    fs::write(build.join("manifest.json"), manifest.to_string()).unwrap();
    let mut damaged = read("voice.wav");
    damaged[44] ^= 1;
    fs::write(build.join("voice.wav"), damaged).unwrap();
    reject("voice.wav");
    damaged = read("voice.wav");
    damaged[22] = 2;
    fs::write(build.join("voice.wav"), &damaged).unwrap();
    corrupt(
        "/build/files/voice.wav",
        json!(format!("{:x}", Sha256::digest(&damaged))),
        "WAV",
    );
    fs::remove_file(build.join("voice.wav")).unwrap();
    reject("voice.wav");
    fs::remove_dir_all(&build).unwrap();
    let mut model: Value = serde_json::from_slice(
        &fs::read(root().join("instruments/nylon-guitar/model.json")).unwrap(),
    )
    .unwrap();
    model["body"]["modes"][0][1] = json!(0);
    write("bad.json", model);
    pair["cast"]["player"]["instrument"] = json!("bad.json");
    write("production.json", pair);
    let bad_body = render();
    assert!(!bad_body.status.success());
    assert!(String::from_utf8_lossy(&bad_body.stderr).contains("body.modes[0]"));
    assert!(!build.exists());

    write("production.json", json!({"format_version":1}));
    let out = check().arg(file).output().unwrap();
    assert!(String::from_utf8_lossy(&out.stderr).contains("#/song: error [invalid-setting]"));
    fs::remove_dir_all(dir).unwrap();
}
fn list_errors(report: &Value) -> &Value {
    report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["severity"] == "error")
        .unwrap()
}

#[test]
fn accent_and_occurrence_select_readings_without_respacing_notes() {
    let dir = std::env::temp_dir().join(format!("concert-guide-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let write = |name: &str, data: Value| fs::write(dir.join(name), data.to_string()).unwrap();
    let song = root().join("songs/leaving-of-liverpool");
    write(
        "production.json",
        json!({"format_version":1,"song":"./song.json","cast":{"solo":{"part":"Voice","voice":"baritone","accent":"scouse"}}}),
    );
    let mut text = fs::read_to_string(song.join("lexicon.txt")).unwrap();
    text.push_str("\nlonger K TRAP0 L KIT0 F NORTH1 N KIT0 commA0\n");
    fs::write(dir.join("lexicon.txt"), text).unwrap();
    write(
        "song.json",
        json!({"score":song.join("score.abc"),"lexicon":"lexicon.txt","pronunciation_guide":"guide.json"}),
    );
    let first = json!({"word":"California","reading":"Càl-i-fór-nia","connection":[null,null,null,"glide"]});
    write(
        "guide.json",
        json!({"format_version":1,"readings":[first,{"word":"California","occurrence":2,"stress":["primary",null,null,null]}]}),
    );
    let out = check()
        .arg(dir.join("production.json"))
        .arg("--structure")
        .output()
        .unwrap();
    let plan: Value = serde_json::from_slice(&out.stdout).unwrap();
    let events = plan["structure"]["voices"]["solo"]["events"]
        .as_array()
        .unwrap();
    let cal: Vec<_> = events
        .iter()
        .filter(|e| e["word"] == "california")
        .collect();
    let guide = plan["structure"]["voices"]["solo"]["guide"]
        .as_array()
        .unwrap();
    assert!(
        guide
            .iter()
            .any(|choice| choice["marks"][2]["stress"] == "primary")
    );
    assert_eq!(cal.len(), 8);
    assert_eq!(cal[0]["articulation"]["stress"], "secondary");
    assert_eq!(cal[4]["articulation"]["stress"], "primary");
    assert_eq!(cal[6]["articulation"]["stress"], "unstressed");
    assert_eq!(cal[7]["articulation"]["glide"], true);
    assert_eq!(cal[2]["weak"], false);
    assert!(
        events
            .iter()
            .any(|e| e["word"] == "for" && e["weak"] == true)
    );
    for (entries, code) in [
        (
            json!([first,{"word":"California","occurrence":2,"accent":"scouse","reading":"Ca\u{300}l-i-fo\u{301}r-nia","stress":["secondary","unstressed","primary",null],"connection":[null,null,null,"separate"]}]),
            "",
        ),
        (json!([first, first]), "conflicting-reading"),
        (
            json!([{"word":"California","occurrence":3,"reading":"Cal-i-for-nia"}]),
            "unavailable-reading",
        ),
        (
            json!([{"word":"California","accent":"other","reading":"Cal-i-for-nia"}]),
            "unavailable-reading",
        ),
        (
            json!([{"word":"California","reading":"Càl-i-fór-ni-a","pronunciation":"longer"}]),
            "unassigned-syllable",
        ),
        (
            json!([{"word":"California","pronunciation":"longer"}]),
            "unavailable-reading",
        ),
        (
            json!([{"word":"California","reading":"Càl-i-fór-nia","stress":[null,null,"unstressed",null]}]),
            "conflicting-stress",
        ),
        (
            json!([{"word":"California","reading":"Cál-i-fór-nia"}]),
            "conflicting-stress",
        ),
        (
            json!([{"word":"California","reading":"Cal--for-nia"}]),
            "invalid-reading",
        ),
        (
            json!([{"word":"California","reading":"Cál-i-fór-nia","stress":[null]}]),
            "invalid-reading",
        ),
        (
            json!([{"word":"California","reading":"Ćal-i-for-nia"}]),
            "invalid-reading",
        ),
        (
            json!([{"word":"California","reading":"un-re-la-ted"}]),
            "unavailable-reading",
        ),
    ] {
        write("guide.json", json!({"format_version":1,"readings":entries}));
        let out = check()
            .arg(dir.join("production.json"))
            .arg("--json")
            .output()
            .unwrap();
        let report: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(out.status.success(), code.is_empty(), "{entries}: {report}");
        if !code.is_empty() {
            let d = list_errors(&report);
            assert_eq!(d["code"], code, "{entries}: {d}");
            assert_eq!(d["file"], json!(dir.join("guide.json")));
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn arrangement_origins_and_equivalent_scores() {
    let dir = std::env::temp_dir().join(format!("concert-duet-{}", std::process::id()));
    fs::create_dir_all(dir.join("band")).unwrap();
    let write = |name: &str, data: Value| fs::write(dir.join(name), data.to_string()).unwrap();
    let run = |ok: bool| {
        let out = check()
            .arg("--json")
            .arg(dir.join("production.json"))
            .output()
            .unwrap();
        let report: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(out.status.success(), ok, "{report}");
        report
    };
    let production = json!({"format_version":1,"song":"./song.json","arrangement":"./band/arr.json","cast":{"solo":{"voice":"baritone","accent":"irish-performance"},"lower":{"instrument":"lever-harp"}}});
    write("production.json", production.clone());
    fs::write(
        dir.join("lexicon.txt"),
        "go G GOAT1\non LOT1 N\nhome HH GOAT1 M\n",
    )
    .unwrap();
    write(
        "band/how.json",
        json!({"format_version":1,"colour":{"plain":[0.3,0.4]},"phrases":[{"start":"1:0","mood":"plain","verse":1}]}),
    );
    let mut band = json!({"format_version":1,"cast":{"solo":{"part":"Song","performance":"how.json"},"lower":{"part":"Bass","sections":["first"]}}});
    let mut expected = None;
    for ext in ["abc", "musicxml"] {
        let file = root().join(format!("benchmarks/score-readers/cases/duet.{ext}"));
        write(
            "song.json",
            json!({"score":file,"lexicon":"lexicon.txt","sections":{"first":[{"verse":1}]}}),
        );
        band["score"] = json!(file);
        write("band/arr.json", band.clone());
        let report = run(true);
        assert_eq!(
            report["cast"]["solo"]["performance"],
            json!(dir.join("band/how.json"))
        );
        assert_eq!(
            report["diagnostics"],
            *expected.get_or_insert_with(|| report["diagnostics"].clone())
        );
    }
    band["cast"]["lower"]["part"] = json!("missing");
    write("band/arr.json", band.clone());
    let report = run(false);
    assert_eq!(list_errors(&report)["code"], "invalid-part");
    assert_eq!(
        list_errors(&report)["file"],
        json!(dir.join("band/arr.json"))
    );
    band.as_object_mut().unwrap().shift_remove("score");
    write("band/arr.json", band);
    assert_eq!(list_errors(&run(false))["code"], "invalid-arrangement");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn written_structure() {
    for song in [
        "row-home/production",
        "wild-rover/ensemble",
        "danny-boy/production",
        "leaving-of-liverpool/production",
        "wild-rover/production",
    ] {
        let out = native()
            .args(["plan", "--production"])
            .arg(root().join(format!("songs/{song}.json")))
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{song}: {}{}",
            String::from_utf8_lossy(&out.stderr),
            String::from_utf8_lossy(&out.stdout)
        );
        let report: Value = serde_json::from_slice(&out.stdout).unwrap();
        let s = &report["structure"];
        let performed = &s["performed"];
        assert!(
            performed["seconds"].as_f64().unwrap_or_default() > 0.,
            "{song}"
        );
        for (name, voice) in s["voices"].as_object().unwrap() {
            let events = voice["events"].as_array().unwrap();
            assert!(!events.is_empty());
            let lines = voice["catalogue"]["lines"]
                .as_array()
                .expect("native editor catalogue");
            assert_eq!(
                lines.len(),
                events
                    .iter()
                    .map(|e| e["line"].as_u64().unwrap())
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
            );
            for line in lines {
                assert_eq!(
                    line["syllables"].as_array().unwrap().len(),
                    line["notation"]["starts"].as_array().unwrap().len()
                );
            }
            for e in events {
                assert!(e["end"].as_f64().unwrap() > e["start"].as_f64().unwrap());
                if song.ends_with("ensemble") && name != "lead" {
                    assert_eq!(
                        voice["phrases"][e["line"].as_u64().unwrap() as usize]["mood"],
                        "chorus"
                    );
                }
            }
        }
        if song.starts_with("row-home") {
            let first = &s["voices"]["lead"]["catalogue"]["lines"][0];
            assert_eq!(first["text"], "Row row home");
            assert_eq!(
                first["notation"],
                json!({"bars":[["2",0.,"3/4"]],"beats":3.,"starts":[0.,1.,2.]})
            );
            assert_eq!(performed["seconds"], 10.);
            assert_eq!(performed["cues"]["interlude"], 4.);
            assert!((performed["cues"]["second-row"].as_f64().unwrap() - 8. / 3.).abs() < 1e-9);
            assert_eq!(s["quarters"], "15");
            assert_eq!(s["seconds"], 10.0);
            assert_eq!(s["voices"]["lead"]["phrases"][1]["start"], "4:0");
            assert_eq!(s["voices"]["lead"]["phrases"][1]["verse"], 2);
            assert_eq!(
                s["voices"]["lead"]["gaps"],
                json!([["0", "3"], ["6", "9"], ["12", "15"]])
            );
            assert_eq!(s["cues"]["interlude"]["section"], "interlude");
            assert_eq!(s["sections"]["interlude"], "6");
            let lines = &s["voices"]["lead"]["expression"];
            assert_eq!(lines[1]["start"], "4:0");
            assert_eq!(lines[1]["syllables"][2]["stretch"], 1.0);
        }
        if song.starts_with("danny-boy") {
            let entries = &s["voices"]["lead"]["catalogue"]["lines"];
            assert_eq!(entries[0]["arc"][3], 0.44);
            assert_eq!(entries[3]["arc"][3], 0.34);
            let cues = &performed["cues"];
            let last = s["voices"]["lead"]["events"]
                .as_array()
                .unwrap()
                .last()
                .unwrap();
            assert_eq!(cues["outro"], last["end"]);
            assert!(cues["fade-end"].as_f64().unwrap() < performed["seconds"].as_f64().unwrap());
        }
        if song.ends_with("ensemble") {
            // Python vary_singer, seed 6103. Each dimension has its own draw.
            let events = &s["voices"]["lead"]["events"];
            let cents = events[0]["notes"][0]["pitch_error_cents"].as_f64().unwrap();
            assert!((cents - 3.701503125171631).abs() < 1e-10);
            let delta = events[1]["start"].as_f64().unwrap()
                - events[1]["notes"][0]["start"].as_f64().unwrap();
            assert!((delta - 0.01233723601624323).abs() < 1e-9, "{delta}");
            assert_eq!(s["voices"].as_object().unwrap().len(), 4);
            for voice in s["voices"].as_object().unwrap().values() {
                assert_eq!(voice["phrases"].as_array().unwrap().len(), 32);
            }
        }
    }
}

#[test]
fn sung_words_keep_the_score_and_share_vowel_time() {
    let song = root().join("songs/leaving-of-liverpool/production.json");
    let result = check().arg("--structure").arg(song).output().unwrap();
    let report: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert!(result.status.success(), "{}", report["diagnostics"]);
    let events = report["structure"]["voices"]["lead"]["events"]
        .as_array()
        .unwrap();
    let at = |key: &str| events.iter().find(|e| e["anchor"] == key).unwrap();
    for pair in events.windows(2).filter(|w| w[0]["line"] == w[1]["line"]) {
        assert!(
            pair[0]["end"].as_f64().unwrap() <= pair[1]["start"].as_f64().unwrap() + 1e-8,
            "{} overlaps {}",
            pair[0]["anchor"],
            pair[1]["anchor"]
        );
    }
    let contracted = at("7:1/2");
    assert_eq!(contracted["sung_as"], "i'm");
    assert_eq!(contracted["notes"].as_array().unwrap().len(), 2);
    assert_eq!(contracted["joined"]["word"], "am");
    let length = |s: &Value| s["t1"].as_f64().unwrap() - s["t0"].as_f64().unwrap();
    for (anchor, minimum) in [("7:5/2", 0.43), ("19:1/2", 0.12)] {
        let segments = at(anchor)["segments"].as_array().unwrap();
        assert_eq!(
            segments
                .iter()
                .map(|s| s["ph"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["B", "AW", "N", "D"]
        );
        assert!(length(&segments[1]) > minimum, "{segments:?}");
        assert!(segments.iter().all(|s| length(s) > 0.04));
    }
    for key in ["19:1", "19:5/2"] {
        let e = at(key);
        assert_eq!(e["start"], e["notes"][0]["start"]);
    }
    for bar in ["8", "20"] {
        let nia = at(&format!("{bar}:3"));
        assert_eq!(nia["notes"].as_array().unwrap().len(), 1);
        let parts = nia["segments"].as_array().unwrap();
        assert_eq!(
            parts
                .iter()
                .map(|s| s["ph"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["N", "IY", "AA"]
        );
        assert_eq!(parts[1]["t1"], parts[2]["t0"]);
        assert!(length(&parts[1]) > 0.16 && length(&parts[2]) > 0.20);
        let stressed = at(&format!("{bar}:5/2"));
        assert!(length(&stressed["segments"][1]) > 0.40);
    }
}
