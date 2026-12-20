#![cfg(all(
    feature = "persistence",
    any(
        target_os = "macos",
        all(target_os = "linux", target_env = "gnu", any(target_arch = "x86_64", target_arch = "aarch64"))
    )
))]

use serde_json::json;
use std::{
    fs, io,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
use trazempo_pose::{
    graph::Graph,
    sequence::{Sequence, SequenceEditor, Transition, TransitionKind},
};

const GRAPH: &str = r#"{"version":3,"canvas":{"width":8,"height":4},"duration":1.0,"fps":24,"nodes":[{"id":"x","order":0,"parent":null}]}"#;
const EDITS: &str = r#"{"version":3,"nodes":[{"id":"x","deltas":{"x":[[0,2,"hold"]]}}]}"#;
const CONTACTS: &str = r#"{"version":1,"contacts":[]}"#;
const DIALOGUE: &str = r#"{"version":2,"bindings":[]}"#;
const WAV: &[u8] = b"RIFF\x28\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0data\x04\0\0\0\x64\0\x9c\xff";

struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let fixture = loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir().join(format!("trazempo-sequence-copy-{}-{id}", std::process::id()));
            match fs::create_dir(&root) {
                Ok(()) => break Self(root.canonicalize().unwrap()),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create test project: {e}"),
            }
        };
        let root = fixture.root();
        fs::create_dir_all(root.join("shots/café/nested")).unwrap();
        for path in ["shots/café", "shots/café/nested"] {
            fs::write(root.join(path).join("graph.json"), GRAPH).unwrap();
        }
        fs::write(root.join("sequence.json"), json!({
            "version": 1, "canvas": {"width": 8, "height": 4}, "fps": 24,
            "shots": [
                {"id": "a", "project": "shots/café", "in_frame": 0, "out_frame": 8},
                {"id": "b", "project": "shots/café/nested", "in_frame": 2, "out_frame": 10},
                {"id": "repeat", "project": "shots/café", "in_frame": 0, "out_frame": 5}
            ]
        }).to_string()).unwrap();
        fixture
    }

    fn root(&self) -> PathBuf { self.0.join("montage") }
}

impl Drop for Project {
    fn drop(&mut self) { fs::remove_dir_all(&self.0).unwrap(); }
}

fn write_audio(dir: &Path, kind: &str) -> PathBuf {
    use std::{io::Write, process::{Command, Stdio}};
    let mut hash = Command::new("/usr/bin/shasum")
        .args(["-a", "256"]).env_clear().stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    hash.stdin.take().unwrap().write_all(WAV).unwrap();
    let result = hash.wait_with_output().unwrap();
    assert!(result.status.success());
    let digest = std::str::from_utf8(&result.stdout[..64]).unwrap();
    let media = dir.join("audio-assets");
    fs::create_dir(&media).unwrap();
    let relative = PathBuf::from(format!("audio-assets/{digest}.wav"));
    fs::write(dir.join(&relative), WAV).unwrap();
    fs::write(dir.join("audio.json"), json!({
        "version": 1, "sample_rate": 48000,
        "assets": [{"id": "wav", "prepared_sha256": digest, "sample_frames": 1}],
        "tracks": [{"id": "track", "kind": kind}],
        "clips": [{"id": "clip", "asset_id": "wav", "track_id": "track", "start": 0,
                    "source_start": 0, "source_end": 1}]
    }).to_string()).unwrap();
    relative
}

#[test]
fn reopens_the_edited_montage_and_preserves_corrections_and_referenced_audio_only() {
    let project = Project::new();
    let root = project.root();
    let shot = root.join("shots/café");
    let edits = [
        ("graph-edits.json", EDITS), ("contacts.json", CONTACTS), ("dialogue.json", DIALOGUE),
        ("editor-history.bin", "opaque history"),
    ];
    for (name, bytes) in edits { fs::write(shot.join(name), bytes).unwrap(); }
    let root_wav = write_audio(&root, "music");
    let local_wav = write_audio(&shot, "voice");
    fs::write(root.join("audio-assets/orphan.wav"), b"unreferenced").unwrap();
    fs::write(shot.join("thumbnail.png"), b"unknown").unwrap();
    symlink(project.0.join("not-there"), root.join("unrelated-link")).unwrap();
    fs::create_dir(root.join("unused-project")).unwrap();
    fs::write(root.join("unused-project/graph.json"), GRAPH).unwrap();

    let original = fs::read(root.join("sequence.json")).unwrap();
    let mut editor = SequenceEditor::open(&root).unwrap();
    editor.move_shot(2, 1).unwrap();
    editor.trim(0, 0, 6).unwrap();
    editor.set_transition(2, Some(Transition { kind: TransitionKind::FadeBlack, frames: 3 })).unwrap();
    let occupied = project.0.join("montage-edited");
    fs::create_dir(&occupied).unwrap();
    let copy = editor.save_copy().unwrap();
    assert_eq!(copy, project.0.join("montage-edited-2"));
    assert_eq!(fs::read_dir(&occupied).unwrap().count(), 0);
    assert!(!copy.join("audio-assets/orphan.wav").exists());
    assert!(!copy.join("shots/café/thumbnail.png").exists());
    assert!(copy.join("unrelated-link").symlink_metadata().is_err());
    assert!(!copy.join("unused-project").exists());
    let reopened = Sequence::open(&copy).unwrap();
    assert_eq!(reopened.shots()[0].project_dir(), copy.join("shots/café"));
    assert_eq!(reopened.shots()[0].project_dir(), reopened.shots()[1].project_dir());
    assert_eq!(reopened.shots()[2].project_dir(), copy.join("shots/café/nested"));
    assert_eq!(reopened.shots().iter().map(|s| s.id()).collect::<Vec<_>>(), ["a", "repeat", "b"]);
    let (current, saved) = (editor.sequence().clock(), reopened.clock());
    assert_eq!(saved.frame_count(), 16);
    for frame in 0..=saved.frame_count() { assert_eq!(current.composition(frame), saved.composition(frame)); }

    for (name, bytes) in edits {
        let path = shot.strip_prefix(&root).unwrap().join(name);
        assert_eq!(fs::read_to_string(copy.join(&path)).unwrap(), bytes);
        assert_eq!(fs::read_to_string(root.join(path)).unwrap(), bytes);
    }
    assert_eq!(Graph::load(reopened.shots()[0].project_dir()).unwrap().sample(0.0).unwrap()[0].local_transform.tx, 2.0);
    for path in [root_wav, Path::new("shots/café").join(local_wav)] {
        assert_eq!(fs::read(copy.join(&path)).unwrap(), WAV);
        assert_eq!(fs::read(root.join(path)).unwrap(), WAV);
    }
    for path in ["audio.json", "shots/café/audio.json", "shots/café/graph.json", "shots/café/nested/graph.json"] {
        assert_eq!(fs::read(copy.join(path)).unwrap(), fs::read(root.join(path)).unwrap());
    }
    let mix = reopened.audio_mix(&copy).unwrap();
    let mut sample = [[0; 2]];
    mix.render_block(0, &mut sample).unwrap();
    assert_eq!(sample, [[200, -200]]);
    mix.render_block(6 * 2000, &mut sample).unwrap();
    assert_eq!(sample, [[100, -100]]);
    assert_eq!(fs::read(root.join("sequence.json")).unwrap(), original);
    assert_eq!(fs::read_dir(&project.0).unwrap().count(), 3);
}

#[test]
fn refuses_to_publish_invalid_staged_shots_or_missing_or_linked_companions() {
    let project = Project::new();
    let root = project.root();
    let shot = root.join("shots/café");
    let graph = shot.join("graph.json");
    let manifest = fs::read(root.join("sequence.json")).unwrap();
    let editor = SequenceEditor::open(&root).unwrap();
    let shortened = GRAPH.replace("1.0", "0.125");
    fs::write(&graph, &shortened).unwrap();
    assert!(editor.save_copy().unwrap_err().to_string().contains("out_frame <= 3"));
    assert_eq!(fs::read_to_string(&graph).unwrap(), shortened);
    assert_eq!(fs::read_dir(&project.0).unwrap().count(), 1);
    fs::write(&graph, GRAPH).unwrap();

    let outside = project.0.join("outside");
    fs::write(&outside, b"do not copy this").unwrap();
    let companion = shot.join("dialogue.json");
    symlink(&outside, &companion).unwrap();
    assert!(editor.save_copy().unwrap_err().to_string().contains("dialogue.json"));
    assert_eq!(fs::read_link(&companion).unwrap(), outside);
    assert_eq!(fs::read(&outside).unwrap(), b"do not copy this");
    assert_eq!(fs::read_dir(&project.0).unwrap().count(), 2);
    fs::remove_file(companion).unwrap();

    let media = shot.join(write_audio(&shot, "voice"));
    let audio = fs::read(shot.join("audio.json")).unwrap();
    fs::remove_file(&media).unwrap();
    assert!(editor.save_copy().unwrap_err().to_string().contains(".wav"));
    assert!(!media.exists());
    symlink(&outside, &media).unwrap();
    assert!(editor.save_copy().unwrap_err().to_string().contains(".wav"));
    assert_eq!(fs::read_link(&media).unwrap(), outside);
    assert_eq!(fs::read(&outside).unwrap(), b"do not copy this");
    assert_eq!(fs::read(shot.join("audio.json")).unwrap(), audio);
    assert_eq!(fs::read(root.join("sequence.json")).unwrap(), manifest);
    assert_eq!(fs::read_dir(&project.0).unwrap().count(), 2);
    assert_eq!(editor.sequence().shots()[0].out_frame(), 8);

    let shots = root.join("shots");
    let relocated = project.0.join("relocated");
    fs::rename(&shots, &relocated).unwrap();
    symlink(&relocated, &shots).unwrap();
    assert!(editor.save_copy().unwrap_err().to_string().contains("shots"));
    assert_eq!(fs::read_link(&shots).unwrap(), relocated);
    assert_eq!(fs::read_to_string(relocated.join("café/graph.json")).unwrap(), GRAPH);
    assert_eq!(fs::read(root.join("sequence.json")).unwrap(), manifest);
    assert_eq!(fs::read_dir(&project.0).unwrap().count(), 3);
}

#[test]
fn concurrent_saves_publish_distinct_complete_siblings() {
    let project = Project::new();
    let root = project.root();
    let editor = SequenceEditor::open(&root).unwrap();
    let mut copies = std::thread::scope(|scope| {
        let a = scope.spawn(|| editor.save_copy().unwrap());
        let b = scope.spawn(|| editor.save_copy().unwrap());
        [a.join().unwrap(), b.join().unwrap()]
    });
    copies.sort();
    assert_eq!(copies, [project.0.join("montage-edited"), project.0.join("montage-edited-2")]);
    assert!(copies.iter().all(|path| Sequence::open(path).unwrap().shots().len() == 3));
    assert_eq!(fs::read_dir(&project.0).unwrap().count(), 3);
}

#[test]
fn case_variants_follow_the_filesystem_identity() {
    let project = Project::new();
    let root = project.root();
    let other = root.join("shots/Café");
    let distinct = !other.exists();
    if distinct {
        fs::create_dir(&other).unwrap();
        fs::write(other.join("graph.json"), GRAPH.replace("1.0", "2.0")).unwrap();
    }
    let manifest = root.join("sequence.json");
    let mut doc: serde_json::Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    doc["shots"][2]["project"] = json!("shots/Café");
    let bytes = doc.to_string();
    fs::write(&manifest, &bytes).unwrap();
    let mut editor = SequenceEditor::open(&root).unwrap();
    editor.trim(2, 1, 5).unwrap();
    let copy = editor.save_copy().unwrap();
    let reopened = Sequence::open(&copy).unwrap();
    assert_eq!(reopened.clock().frame_count(), 20);
    assert_eq!(fs::read_to_string(manifest).unwrap(), bytes);
    for name in ["shots/café/graph.json", "shots/Café/graph.json"] {
        assert_eq!(fs::read(copy.join(name)).unwrap(), fs::read(root.join(name)).unwrap());
    }
}
