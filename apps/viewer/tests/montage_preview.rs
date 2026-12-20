#[path = "../src/bin/trazempo-editor/montage/preview.rs"]
mod preview;
#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use std::{fs, path::PathBuf};
use trazempo_pose::sequence::Sequence;

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn preview_uses_saved_adjustments_and_both_local_exposures() {
    let root = std::env::temp_dir().join(format!("montage-preview-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let _fixture = Fixture(root.clone());
    let scene = r#"{"version":3,"canvas":{"width":4,"height":4},"duration":1,"fps":8,
        "nodes":[{"id":"box","parent":null,"order":0,
        "motion":{"x":[[0,0,"hold"],[0.5,2,"hold"]]},
        "shape":{"geometry":{"kind":"rect","origin":[0,0],"size":[1,1]},"fill":[255,0,0,255]}}]}"#;
    let edits = r#"{"version":3,"nodes":[{"id":"box","deltas":{"y":[[0,1,"hold"]]}}]}"#;
    for name in ["a", "b"] {
        let dir = root.join(name);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("graph.json"), scene).unwrap();
    }
    fs::write(root.join("a/graph-edits.json"), edits).unwrap();
    fs::write(root.join("sequence.json"), r#"{"version":1,"canvas":{"width":4,"height":4},"fps":8,"shots":[
        {"id":"first","project":"a","in_frame":3,"out_frame":8},
        {"id":"next","project":"b","in_frame":0,"out_frame":4,"transition":{"kind":"dissolve","frames":3}}]}"#).unwrap();
    let sequence = Sequence::open(&root).unwrap();
    preview::preflight(&sequence, false, || Ok(())).unwrap();
    let mut renderer = preview::Renderer::new();
    for (frame, pixels) in [
        (0, vec![(4, 255)]),
        (1, vec![(6, 255)]),
        (3, vec![(0, 128), (6, 128)]),
        (5, vec![(0, 255)]),
        (0, vec![(4, 255)]),
    ] {
        let mut expected = vec![0; 64];
        for (index, alpha) in pixels {
            expected[index * 4..index * 4 + 4].copy_from_slice(&[alpha, 0, 0, alpha]);
        }
        assert_eq!(renderer.render(&sequence, frame).unwrap(), expected);
        assert_eq!(
            preview::render(&sequence, frame).unwrap(),
            expected,
            "frame {frame}"
        );
    }
    assert!(preview::render(&sequence, 6).is_err());
    assert!(renderer.render(&sequence, 6).is_err());
    fs::remove_file(root.join("b/graph.json")).unwrap();
    assert!(preview::Renderer::new().render(&sequence, 3).is_err());
    assert_eq!(
        fs::read_to_string(root.join("a/graph-edits.json")).unwrap(),
        edits
    );
}

#[test]
fn editor_routes_invalid_sequence_before_starting_appkit() {
    let root = std::env::temp_dir().join(format!("montage-open-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let _fixture = Fixture(root.clone());
    let manifest = root.join("sequence.json");
    fs::write(&manifest, "{").unwrap();
    let expected = Sequence::open(&root).unwrap_err().to_string();
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_trazempo-editor"))
        .arg(&root)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert_eq!(result.stdout, b"");
    assert_eq!(
        String::from_utf8(result.stderr).unwrap(),
        format!("error: {expected}\n")
    );
    assert_eq!(fs::read_to_string(manifest).unwrap(), "{");
    assert_eq!(fs::read_dir(root).unwrap().count(), 1);
}
