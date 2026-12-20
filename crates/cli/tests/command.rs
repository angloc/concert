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
