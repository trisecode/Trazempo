use trazempo_viewer::dialogue::{Binding, Dialogue, Edit, Mark, Viseme};

fn mark(id: &str, source_sample: u64, viseme: Viseme) -> Mark {
    Mark { id: id.into(), source_sample, viseme }
}

fn binding(clip_id: &str, generated: Vec<Mark>) -> Binding {
    Binding {
        character_id: "pip".into(), clip_id: clip_id.into(), transcript: " ¡Vamos! ".into(),
        generated, overrides: Vec::new(),
    }
}

fn voice(clip: &str) -> Option<u64> {
    matches!(clip, "line-1" | "line-2").then_some(48_000)
}

fn score() -> Dialogue {
    Dialogue::new(vec![
        binding("line-2", vec![mark("close", 10, Viseme::L)]),
        binding("line-1", vec![mark("open", 500, Viseme::A), mark("close", 100, Viseme::Mbp)]),
    ], voice).unwrap()
}

fn effective(score: &Dialogue) -> Vec<(&str, u64, Viseme, bool, bool)> {
    score.effective("line-1").unwrap().iter().map(|row| {
        (row.mark.id.as_str(), row.mark.source_sample, row.mark.viseme, row.manual, row.locked)
    }).collect()
}

#[test]
fn select_move_change_and_lock_by_clip_and_mark_id() {
    let mut score = score();
    assert_eq!(score.bindings().map(|item| item.clip_id.as_str()).collect::<Vec<_>>(), ["line-1", "line-2"]);
    assert_eq!(score.select("line-2", "close").unwrap().mark, mark("close", 10, Viseme::L));
    assert!(score.select("line-2", "open").is_none());
    assert!(score.effective("unknown").is_none());
    assert_eq!(effective(&score), [
        ("close", 100, Viseme::Mbp, false, false), ("open", 500, Viseme::A, false, false),
    ]);
    assert!(score.apply("line-1", Edit::Move { id: "close", source_sample: 47_999 }).unwrap());
    assert!(score.apply("line-1", Edit::Change { id: "close", viseme: Viseme::F }).unwrap());
    assert!(score.apply("line-1", Edit::Lock { id: "close", locked: true }).unwrap());
    assert_eq!(effective(&score), [
        ("open", 500, Viseme::A, false, false), ("close", 47_999, Viseme::F, true, true),
    ]);
    assert_eq!(score.bindings().next().unwrap().generated[0], mark("close", 100, Viseme::Mbp));
    assert_eq!(score.select("line-2", "close").unwrap().mark, mark("close", 10, Viseme::L));
    let locked = score.to_json();
    for edit in [Edit::Move { id: "close", source_sample: 101 }, Edit::Change { id: "close", viseme: Viseme::L }] {
        assert_eq!(score.apply("line-1", edit).unwrap_err().to_string(), "dialogue mark is locked");
        assert_eq!(score.to_json(), locked);
    }
    assert!(score.undo());
    assert!(!score.select("line-1", "close").unwrap().locked);
    assert!(score.redo());
    assert_eq!(score.to_json(), locked);
}

#[test]
fn invalid_edits_are_atomic_and_noops_preserve_the_redo_branch() {
    let mut score = score();
    let before = score.to_json();
    assert!(score.apply("line-1", Edit::Move { id: "close", source_sample: 101 }).unwrap());
    let after = score.to_json();
    assert!(score.undo());
    assert_eq!(score.to_json(), before);
    for (edit, message) in [
        (Edit::Move { id: "close", source_sample: 500 }, "duplicate effective source sample"),
        (Edit::Move { id: "close", source_sample: 48_000 }, "dialogue mark outside source asset"),
        (Edit::Lock { id: "missing", locked: true }, "unknown dialogue mark"),
    ] {
        assert_eq!(score.apply("line-1", edit).unwrap_err().to_string(), message);
        assert_eq!(score.to_json(), before);
    }
    assert!(!score.apply("line-1", Edit::Move { id: "close", source_sample: 100 }).unwrap());
    assert!(!score.undo());
    assert!(score.redo());
    assert_eq!(score.to_json(), after);
    assert!(!score.redo());
    assert!(score.undo());
    assert!(score.apply("line-1", Edit::Change { id: "close", viseme: Viseme::U }).unwrap());
    assert!(!score.redo());
}

#[test]
fn regeneration_keeps_manual_and_locked_marks_without_hiding_collisions() {
    let mut score = score();
    assert!(score.apply("line-1", Edit::Lock { id: "close", locked: true }).unwrap());
    assert!(score.apply("line-1", Edit::Move { id: "open", source_sample: 600 }).unwrap());
    let before = score.to_json();
    let after = vec![mark("new", 700, Viseme::O), mark("close", 200, Viseme::Rest)];
    for (marks, error) in [
        (vec![mark("new", 600, Viseme::L)], "duplicate effective source sample"),
        (vec![mark("close", 200, Viseme::A), mark("close", 201, Viseme::L)], "duplicate generated mark ID"),
    ] {
        assert_eq!(score.apply("line-1", Edit::Regenerate(marks)).unwrap_err().to_string(), error);
        assert_eq!(score.to_json(), before);
    }
    assert!(score.apply("line-1", Edit::Regenerate(after.clone())).unwrap());
    assert!(!score.apply("line-1", Edit::Regenerate(after)).unwrap());
    assert_eq!(effective(&score), [
        ("close", 100, Viseme::Mbp, false, true), ("open", 600, Viseme::A, true, false),
        ("new", 700, Viseme::O, false, false),
    ]);
    let regenerated = score.to_json();
    assert!(score.undo());
    assert_eq!(score.to_json(), before);
    assert!(score.redo());
    assert_eq!(score.to_json(), regenerated);
    assert!(score.apply("line-1", Edit::Lock { id: "close", locked: false }).unwrap());
    assert_eq!(effective(&score)[0], ("close", 200, Viseme::Rest, false, false));
    assert!(score.apply("line-1", Edit::Lock { id: "open", locked: true }).unwrap());
    assert!(score.apply("line-1", Edit::Lock { id: "open", locked: false }).unwrap());
    assert_eq!(effective(&score)[1], ("open", 600, Viseme::A, true, false));
}

const V1: &str = r#"{"version":1,"sample_rate":48000,"bindings":[{"character_id":"pip","clip_id":"line-1","transcript":" \"¡\uD83D\uDE00!\n","marks":[{"id":"close","source_sample":100,"viseme":"MBP"}]}]}"#;

#[test]
fn v1_import_and_v2_copy_bytes_reopen_with_both_layers_intact() {
    let mut score = Dialogue::from_json(V1.as_bytes(), voice).unwrap();
    assert_eq!(score.bindings().next().unwrap().transcript, " \"¡😀!\n");
    assert!(score.apply("line-1", Edit::Move { id: "close", source_sample: 110 }).unwrap());
    assert!(score.apply("line-1", Edit::Lock { id: "close", locked: true }).unwrap());
    let copy = score.to_json();
    assert_eq!(copy, r#"{"version":2,"sample_rate":48000,"bindings":[{"character_id":"pip","clip_id":"line-1","transcript":" \"¡😀!\n","generated":[{"id":"close","source_sample":100,"viseme":"MBP"}],"overrides":[{"id":"close","source_sample":110,"viseme":"MBP","manual":true,"locked":true}]}]}"#);
    let mut reopened = Dialogue::from_json(copy.as_bytes(), voice).unwrap();
    assert_eq!(reopened.to_json(), copy);
    assert_eq!(effective(&reopened), [("close", 110, Viseme::Mbp, true, true)]);
    assert!(!reopened.undo());
    assert!(!reopened.redo());
    for invalid in [
        copy.replace("\"manual\":true", "\"manual\":false").replace("\"locked\":true", "\"locked\":false"),
        copy.replace("\"manual\":true", "\"manual\":null"),
        copy.replace("\"manual\":true,", ""),
        copy.replace("\"manual\":true", "\"manual\":true,\"manual\":true"),
    ] {
        assert!(Dialogue::from_json(invalid.as_bytes(), voice).is_err(), "{invalid}");
    }
}

#[test]
fn strict_json_and_asset_validation_reject_invalid_companions() {
    let invalid = [
        V1.replace("\"version\":1", "\"version\":1,\"versi\\u006fn\":1"),
        V1.replace("\"version\":1", "\"version\":3"),
        V1.replace("\"version\":1", "\"version\":2"),
        V1.replace("48000", "44100"),
        V1.replace("\"marks\":", "\"extra\":"),
        V1.replace("\"sample_rate\":48000,", ""),
        V1.replace("100", "1e2"),
        V1.replace("100", "0100"),
        V1.replace("100", "48000"),
        V1.replace("100", "-1"),
        V1.replace("100", "18446744073709551616"),
        V1.replace("MBP", "mbp"),
        V1.replace("line-1", "music"),
        V1.replace("line-1", "line/1"),
        V1.replace("\\uDE00", "\\u0041"),
        format!("{V1}{{}}"),
        String::from(r#"[1,48000,[]]"#),
    ];
    for json in invalid {
        assert!(Dialogue::from_json(json.as_bytes(), voice).is_err(), "{json}");
    }
    assert!(Dialogue::from_json(&[0xff], voice).is_err());
    let invalid_id = V1.replace("line-1", "line/1");
    assert!(Dialogue::from_json(invalid_id.as_bytes(), |_| panic!("invalid clip ID reached resolver")).is_err());
    let too_large = vec![b' '; 2 * 1024 * 1024 + 1];
    assert_eq!(
        Dialogue::from_json(&too_large, voice).unwrap_err().to_string(),
        "dialogue.json exceeds 2 MiB",
    );
}
