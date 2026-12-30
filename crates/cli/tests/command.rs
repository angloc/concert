use std::process::Command;

#[test]
fn diagnostics_are_separate_from_results() {
    let version = Command::new(env!("CARGO_BIN_EXE_concert-native"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(version.status.success());
    assert!(version.stderr.is_empty());
    assert_eq!(
        version.stdout,
        format!("{}\n", option_env!("CONCERT_VERSION").unwrap_or("0.0.0")).as_bytes()
    );
    for args in [
        vec![],
        vec!["plan", "Cargo.toml"],
        vec!["resolve", "absent.json"],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_concert-native"))
            .args(args)
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
        assert!(String::from_utf8_lossy(&result.stderr).starts_with("concert-native: "));
    }
}

#[test]
fn catalogue_reads_original_score_bytes_without_python() {
    let mut command = Command::new(env!("CARGO_BIN_EXE_concert-native"));
    command.env_clear();
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    let result = command
        .arg("catalogue")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../benchmarks/score-readers/cases/duet.musicxml"
        ))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(result.stdout,br#"{"parts":[{"bars":2,"id":"A","name":"Song","notes":5},{"bars":2,"id":"B","name":"Bass","notes":2}],"title":"Two lines"}"#);
    let data: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(data["title"], "Two lines");
    assert_eq!(
        data["parts"][0],
        serde_json::json!({"name":"Song","id":"A","notes":5,"bars":2})
    );
}

#[test]
fn audition_uses_the_production_clock() {
    let song = "../../songs/row-home/production.json";
    let run = |args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_concert-native"));
        command.env_clear();
        if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
            command.env("LLVM_PROFILE_FILE", profile);
        }
        command.args(args).output().unwrap()
    };
    let plan = run(&["plan", "--production", song]);
    assert!(
        plan.status.success(),
        "{}",
        String::from_utf8_lossy(&plan.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&plan.stdout).unwrap();
    let clock = &report["structure"]["performed"];
    assert_eq!(clock["seconds"], 10.);
    assert_eq!(clock["acoustic_cues"]["interlude"], 4.);
    let onset = clock["acoustic_cues"]["second-row"].as_f64().unwrap();
    assert!(onset < 8. / 3. && onset > 2.5);
    let events = &report["structure"]["voices"]["lead"]["events"];
    assert_eq!(events[1]["acoustic_start"], onset);
    let out = std::env::temp_dir().join(format!("concert-line-{}.f32", std::process::id()));
    let file = out.to_str().unwrap();
    for line in ["0", "1"] {
        let result = run(&["audition", song, "lead", line, file]);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let bytes = std::fs::read(&out).unwrap();
        std::fs::remove_file(&out).unwrap();
        let mut peak = 0_f32;
        for data in bytes.chunks_exact(4) {
            let sample = f32::from_le_bytes(data.try_into().unwrap());
            assert!(sample.is_finite());
            peak = peak.max(sample.abs());
        }
        assert!(peak > 0.0001 && (120000..160000).contains(&(bytes.len() / 4)));
    }
    for (singer, line) in [("lead", "2"), ("unknown", "0")] {
        assert!(
            !run(&["audition", song, singer, line, file])
                .status
                .success()
        );
        assert!(!out.exists());
    }

    std::fs::write(&out, b"existing").unwrap();
    assert!(!run(&["audition", song, "lead", "0", file]).status.success());
    assert_eq!(std::fs::read(&out).unwrap(), b"existing");
    std::fs::remove_file(out).unwrap();
}
