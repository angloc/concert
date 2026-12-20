use std::process::Command;

#[test]
fn diagnostics_are_separate_from_results() {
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
