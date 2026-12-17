use std::{fs, path::PathBuf, process::Command};

const VIEWER: &str = env!("CARGO_BIN_EXE_trazempo-viewer");
const USAGE: &str = "Usage: trazempo-viewer PROJECT\n";
const HELP: &str = concat!(
    "Usage: trazempo-viewer PROJECT\n",
    "\nInspect and correct a Python-authored Trazempo project on macOS.\n",
    "  Space          Play / pause\n",
    "  Left/Right     Step one frame at 24 fps\n",
    "  R              Restart at frame 0 and pause\n",
    "  Mouse drag     Rotate a joint horizontally while paused\n",
    "  Esc            Cancel the current drag\n",
    "  Cmd+Z          Undo a correction\n",
    "  Cmd+Shift+Z    Redo a correction\n",
    "  C              Compare with all corrections hidden\n",
    "  Cmd+S          Save corrections to a new sibling project\n",
);

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let output = Command::new("mktemp").arg("-d").output().unwrap();
        assert!(output.status.success());
        Self(String::from_utf8(output.stdout).unwrap().trim_end().into())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn prints_help_without_opening_a_window() {
    for flag in ["--help", "-h"] {
        let output = Command::new(VIEWER).arg(flag).output().unwrap();
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(output.stdout, HELP.as_bytes());
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn rejects_invalid_arguments_without_opening_a_window() {
    for args in [&[][..], &["--unknown"], &["project", "extra"]] {
        let output = Command::new(VIEWER).args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert_eq!(output.stderr, USAGE.as_bytes());
    }
}

#[test]
fn reports_project_errors_without_writing_files() {
    let project = Scratch::new();
    let run = |message| {
        let output = Command::new(VIEWER).arg(&project.0).output().unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert_eq!(
            output.stderr,
            format!("error: cannot load {}: {message}\n", project.0.display()).as_bytes()
        );
    };
    run("missing scene.json");
    assert_eq!(fs::read_dir(&project.0).unwrap().count(), 0);

    let scene = project.0.join("scene.json");
    let edits = project.0.join("edits.json");
    let valid = br#"{"character":"scout","action":"wave","pivots":[[192,171],[0,-45],[0,-35]],"duration":2,"rotation":[[],[],[]]}"#;
    fs::write(&scene, valid).unwrap();
    fs::write(&edits, b"not JSON").unwrap();
    run("invalid JSON in edits.json");
    assert_eq!(fs::read_dir(&project.0).unwrap().count(), 2);
    assert_eq!(fs::read(&scene).unwrap(), valid);
    assert_eq!(fs::read(&edits).unwrap(), b"not JSON");
}
