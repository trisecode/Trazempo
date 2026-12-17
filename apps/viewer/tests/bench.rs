use std::process::Command;

const BENCH: &str = env!("CARGO_BIN_EXE_viewer-bench");
const USAGE: &str = "Usage: viewer-bench <vello|skia|compare> PROJECT_DIR\n";

#[test]
fn documents_modes_and_rejects_invalid_arguments() {
    let help = Command::new(BENCH).arg("--help").output().unwrap();
    assert_eq!(help.status.code(), Some(0));
    assert_eq!(help.stdout, USAGE.as_bytes());
    assert!(help.stderr.is_empty());

    let wrong = Command::new(BENCH).args(["other", "."]).output().unwrap();
    assert_eq!(wrong.status.code(), Some(1));
    assert!(wrong.stdout.is_empty());
    assert_eq!(wrong.stderr, USAGE.as_bytes());
}
