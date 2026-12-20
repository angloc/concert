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
    let result = Command::new(env!("CARGO_BIN_EXE_concert-native"))
        .env_clear()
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
    let data: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(data["title"], "Two lines");
    assert_eq!(
        data["parts"][0],
        serde_json::json!({"name":"Song","id":"A","notes":5,"bars":2})
    );
}
