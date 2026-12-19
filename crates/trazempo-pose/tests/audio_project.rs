#![cfg(feature = "persistence")]

use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};
use trazempo_pose::{audio_mix::MixStats, audio_project::load_mixer};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir =
                std::env::temp_dir().join(format!("trazempo-audio-{}-{id}", std::process::id()));
            match fs::create_dir(&dir) {
                Ok(()) => return Self(dir),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("test directory: {error}"),
            }
        }
    }

    fn file(&self) -> PathBuf {
        self.0.join("audio.json")
    }

    fn write(&self, document: &Value) {
        fs::write(self.file(), document.to_string()).unwrap();
    }

    fn media(&self) -> PathBuf {
        self.0.join("audio-assets")
    }

    fn put_wav(&self, id: &str, pcm: &[[i16; 2]]) -> Value {
        let samples: Vec<u8> = pcm.iter().flatten().flat_map(|s| s.to_le_bytes()).collect();
        let mut wav = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0data\0\0\0\0".to_vec();
        wav[4..8].copy_from_slice(&(36 + samples.len() as u32).to_le_bytes());
        wav[40..44].copy_from_slice(&(samples.len() as u32).to_le_bytes());
        wav.extend(samples);
        fs::create_dir_all(self.media()).unwrap();
        let asset = json!({"id": id, "prepared_sha256": digest(&wav), "sample_frames": pcm.len()});
        fs::write(self.asset_path(&asset), wav).unwrap();
        asset
    }

    fn asset_path(&self, asset: &Value) -> PathBuf {
        self.media().join(format!(
            "{}.wav",
            asset["prepared_sha256"].as_str().unwrap()
        ))
    }

    fn reject(&self, document: &Value, expected: &str) {
        self.write(document);
        rejects(&self.0, expected);
        assert_eq!(
            fs::read_to_string(self.file()).unwrap(),
            document.to_string()
        );
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn digest(bytes: &[u8]) -> String {
    let mut hash = Command::new("/usr/bin/shasum")
        .args(["-a", "256"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    hash.stdin.take().unwrap().write_all(bytes).unwrap();
    let result = hash.wait_with_output().unwrap();
    assert!(result.status.success());
    String::from_utf8(result.stdout[..64].to_vec()).unwrap()
}

fn rejects(path: &Path, expected: &str) {
    let error = load_mixer(path)
        .err()
        .unwrap_or_else(|| panic!("project should be rejected: {expected}"));
    assert!(
        error.to_string().contains(expected),
        "wanted {expected:?}, got {error}"
    );
}

fn empty() -> Value {
    json!({"version": 1, "sample_rate": 48000, "assets": [], "tracks": [], "clips": []})
}

fn clip(id: &str, track: &str, asset: &str, start: u64, end: u64) -> Value {
    json!({"id": id, "track_id": track, "asset_id": asset, "start": start,
           "source_start": 0, "source_end": end})
}

#[test]
fn missing_and_empty_sidecars_are_distinct_and_size_is_inclusive() {
    let project = Project::new();
    assert!(load_mixer(&project.0).unwrap().is_none());
    let mut bytes = empty().to_string().into_bytes();
    bytes.resize(1024 * 1024, b' ');
    fs::write(project.file(), &bytes).unwrap();
    let mixer = load_mixer(&project.0).unwrap().unwrap();
    assert_eq!(mixer.duration_frames(), 0);
    assert_eq!(
        mixer.stats(),
        MixStats {
            peak: 0.0,
            gain: 1.0
        }
    );
    let mut frames = [[9; 2]];
    mixer.render_block(999, &mut frames).unwrap();
    assert_eq!(frames, [[0; 2]]);
    bytes.push(b' ');
    fs::write(project.file(), &bytes).unwrap();
    rejects(&project.0, "exceeds 1 MiB");
}

#[test]
fn mixes_python_v1_controls_trims_and_resolved_bindings() {
    let project = Project::new();
    let asset = project.put_wav(
        "sound",
        &[
            [900, -900],
            [10_000, -8_000],
            [10_000, -8_000],
            [10_000, -8_000],
            [10_000, -8_000],
        ],
    );
    let mut alias = asset.clone();
    alias["id"] = json!("same_bytes");
    let mut placed = clip("one", "voice", "sound", 1, 5);
    placed["source_start"] = json!(1);
    placed["fade_in"] = json!(2);
    placed["fade_out"] = json!(1);
    let mut bound = clip("one", "music", "same_bytes", 2, 5);
    bound["source_start"] = json!(1);
    bound["motion_id"] = json!("run-1");
    bound["event_id"] = json!("left_contact_1");
    bound["fade_out"] = json!(2);
    let mut document = json!({
        "version": 1, "sample_rate": 48000, "assets": [asset, alias],
        "tracks": [{"id":"voice","kind":"voice","gain":3,"solo":true},
                   {"id":"music","kind":"music","gain":2.0,"solo":true},
                   {"id":"room","kind":"ambience"},
                   {"id":"hit","kind":"effects","mute":true,"solo":true,"gain":4}],
        "clips": [placed, clip("room", "room", "sound", 0, 5), clip("hit", "hit", "sound", 5, 5)],
        "bindings": [bound]
    });
    project.write(&document);
    let solo = load_mixer(&project.0).unwrap().unwrap();
    assert_eq!(solo.duration_frames(), 10);
    assert_eq!(
        solo.stats(),
        MixStats {
            peak: 50_000.0,
            gain: 32767.0 / 50_000.0
        }
    );
    let mut frames = [[9; 2]; 7];
    solo.render_block(0, &mut frames).unwrap();
    assert_eq!(
        frames,
        [
            [0, 0],
            [0, 0],
            [22937, -18350],
            [32767, -26214],
            [6553, -5243],
            [0, 0],
            [0, 0]
        ]
    );

    for track in document["tracks"].as_array_mut().unwrap() {
        track.as_object_mut().unwrap().remove("solo");
    }
    project.write(&document);
    let full = load_mixer(&project.0).unwrap().unwrap();
    assert_eq!(
        full.stats(),
        MixStats {
            peak: 60_000.0,
            gain: 32767.0 / 60_000.0
        }
    );
    let mut frames = [[0; 2]; 3];
    full.render_block(2, &mut frames).unwrap();
    assert_eq!(frames, [[24575, -19660], [32767, -26214], [10922, -8738]]);
}

#[test]
fn rejects_invalid_json_shapes_fields_and_types() {
    let project = Project::new();
    for text in [
        "[1,48000,[],[],[]]",
        r#"{"version":1,"version":1,"sample_rate":48000,"assets":[],"tracks":[],"clips":[]}"#,
        r#"{"version":1,"sample_rate":48000,"assets":[],"tracks":[{"id":"x","id":"y","kind":"music"}],"clips":[]}"#,
        r#"{"version":1,"sample_rate":48000,"assets":[],"tracks":[],"clips":[],"bindings":null}"#,
        r#"{"version":1,"sample_rate":48000,"assets":[],"tracks":[["x","music"]],"clips":[]}"#,
        r#"{"version":1,"sample_rate":48000,"assets":[["x","a",1]],"tracks":[],"clips":[]}"#,
        r#"{"version":1,"sample_rate":48000,"assets":[],"tracks":[],"clips":[["x","y","z",0,0,1]]}"#,
        r#"{"version":1,"sample_rate":48000,"assets":[],"tracks":[],"clips":[],"bindings":[["x","y","z",0,0,1]]}"#,
        r#"{"version":1,"sample_rate":48000,"assets":[],"tracks":[],"clips":[],"extra":true}"#,
        r#"{"version":1,"sample_rate":48000,"assets":[],"tracks":[]}"#,
        r#"{"version":1.0,"sample_rate":48000,"assets":[],"tracks":[],"clips":[]}"#,
    ] {
        fs::write(project.file(), text).unwrap();
        rejects(&project.0, "invalid JSON in audio.json");
        assert_eq!(fs::read_to_string(project.file()).unwrap(), text);
    }
    let mut document = empty();
    for (field, value) in [("version", json!(2)), ("sample_rate", json!(44100))] {
        document[field] = value;
        project.reject(
            &document,
            "unsupported audio manifest version or sample rate",
        );
        document = empty();
    }
    for (field, value, error) in [
        ("gain", json!(true), "invalid JSON"),
        ("mute", json!(0), "invalid JSON"),
        ("solo", Value::Null, "invalid JSON"),
        ("kind", json!({"music": null}), "invalid JSON"),
        ("kind", json!("dialogue"), "track kind"),
        ("gain", json!(4.01), "track gain"),
    ] {
        let mut track = json!({"id":"room","kind":"ambience"});
        track[field] = value;
        document["tracks"] = json!([track]);
        project.reject(&document, error);
    }
}

#[test]
fn validates_names_references_and_placements_before_media_io() {
    let project = Project::new();
    let good = json!({"version":1,"sample_rate":48000,
        "assets":[{"id":"a","prepared_sha256":"0".repeat(64),"sample_frames":3}],
        "tracks":[{"id":"t","kind":"effects","mute":true}], "clips":[clip("c","t","a",0,3)]});
    for (pointer, value, error) in [
        ("/assets/0/id", json!("../a"), "invalid asset ID"),
        (
            "/assets/0/prepared_sha256",
            json!("F".repeat(64)),
            "lowercase SHA-256",
        ),
        ("/assets/0/sample_frames", json!(0), "sample-frame count"),
        ("/tracks/0/id", json!("x".repeat(65)), "invalid track ID"),
        ("/clips/0/id", json!("ñ"), "invalid clip ID"),
        ("/clips/0/track_id", json!("missing"), "unknown audio track"),
        ("/clips/0/asset_id", json!("missing"), "unknown audio asset"),
        ("/clips/0/source_end", json!(0), "source range"),
        ("/clips/0/source_end", json!(4), "source range"),
        (
            "/clips/0/start",
            json!(u64::MAX - 2),
            "position is out of range",
        ),
    ] {
        let mut document = good.clone();
        *document.pointer_mut(pointer).unwrap() = value;
        project.reject(&document, error);
    }
    for (key, error) in [
        ("assets", "duplicate asset ID"),
        ("tracks", "duplicate track ID"),
        ("clips", "duplicate clip ID"),
    ] {
        let mut document = good.clone();
        let duplicate = document[key][0].clone();
        document[key].as_array_mut().unwrap().push(duplicate);
        project.reject(&document, error);
    }
    for (in_len, out_len, error) in [
        (json!(2), json!(2), "fades must fit"),
        (json!(0), json!(-1), "invalid JSON"),
        (Value::Null, json!(0), "invalid JSON"),
    ] {
        let mut document = good.clone();
        document["clips"][0]["fade_in"] = in_len;
        document["clips"][0]["fade_out"] = out_len;
        project.reject(&document, error);
    }
    let mut document = good;
    document["clips"][0]["motion_id"] = json!("run");
    project.reject(&document, "clip cannot have motion or event IDs");
    document["bindings"] = json!([document["clips"].as_array_mut().unwrap().pop().unwrap()]);
    project.reject(&document, "binding requires motion and event IDs");
    document["bindings"][0]["event_id"] = json!("bad.id");
    project.reject(&document, "invalid event ID");
    document["bindings"][0]["event_id"] = json!("left-contact");
    let duplicate = document["bindings"][0].clone();
    document["bindings"].as_array_mut().unwrap().push(duplicate);
    project.reject(&document, "duplicate binding ID");
    assert!(!project.media().exists());
}

#[test]
fn requires_exact_canonical_bytes_even_for_an_unused_asset() {
    let project = Project::new();
    let asset = project.put_wav("a", &[[300, -400], [500, -600]]);
    let mut document = empty();
    document["assets"] = json!([asset]);
    let path = project.asset_path(&asset);
    let good = fs::read(&path).unwrap();
    for bytes in [&good[..good.len() - 1], &[good.as_slice(), &[0]].concat()] {
        fs::write(&path, bytes).unwrap();
        project.reject(&document, "prepared WAV length");
    }
    let mut altered = good.clone();
    altered[44] ^= 1;
    fs::write(&path, &altered).unwrap();
    project.reject(&document, "SHA-256 mismatch");
    assert_eq!(fs::read(&path).unwrap(), altered);
    altered[22] = 1; // Noncanonical mono header, even with a correct checksum.
    document["assets"][0]["prepared_sha256"] = json!(digest(&altered));
    let bad_header = project.asset_path(&document["assets"][0]);
    fs::write(&bad_header, altered).unwrap();
    project.reject(&document, "prepared WAV header");
    document["assets"][0]["prepared_sha256"] = json!("f".repeat(64));
    project.reject(&document, "cannot open prepared audio 'a'");
    fs::write(path, good).unwrap();
    document["assets"] = json!([asset]);
    document["assets"][0]["sample_frames"] = json!(3);
    project.reject(&document, "prepared WAV length");
    let mut conflicting = asset.clone();
    conflicting["id"] = json!("b");
    conflicting["sample_frames"] = json!(3);
    document["assets"] = json!([asset, conflicting]);
    project.reject(&document, "conflicting sample-frame counts");
}

#[cfg(unix)]
#[test]
fn rejects_symlink_manifests_directories_and_prepared_files() {
    use std::os::unix::fs::symlink;

    let real = Project::new();
    let link = Project::new();
    let asset = real.put_wav("a", &[[1, -2]]);
    let mut document = empty();
    document["assets"] = json!([asset]);
    real.write(&document);
    symlink(&real.0, link.0.join("project")).unwrap();
    rejects(&link.0.join("project"), "project directory");
    rejects(&link.0.join("project/."), "project directory");
    symlink(real.file(), link.file()).unwrap();
    rejects(&link.0, "regular audio.json");
    fs::remove_file(link.file()).unwrap();
    symlink(real.0.join("absent"), link.file()).unwrap();
    rejects(&link.0, "regular audio.json");
    fs::remove_file(link.file()).unwrap();
    link.write(&document);
    symlink(real.media(), link.media()).unwrap();
    rejects(&link.0, "audio-assets directory");
    fs::remove_file(link.media()).unwrap();
    fs::create_dir(link.media()).unwrap();
    symlink(real.asset_path(&asset), link.asset_path(&asset)).unwrap();
    rejects(&link.0, "regular prepared audio");
}

#[test]
fn bounds_aggregate_media_and_mixer_preflight_before_opening_assets() {
    let project = Project::new();
    let asset = |id: u32, frames: u32| json!({"id":format!("a{id}"),"prepared_sha256":format!("{id:064x}"),"sample_frames":frames});
    let mut document = empty();
    document["assets"] = json!([asset(0, 20_000_000), asset(1, 20_000_000)]);
    project.reject(&document, "aggregate prepared audio exceeds");
    document["assets"] = json!((0..129).map(|id| asset(id, 1)).collect::<Vec<_>>());
    project.reject(&document, "too many distinct prepared WAVs");
    document["assets"] = json!([asset(0, 16_000_001)]);
    document["tracks"] = json!([{"id":"t","kind":"voice"}]);
    document["clips"] = json!(
        (0..4)
            .map(|id| clip(&format!("c{id}"), "t", "a0", 0, 16_000_001))
            .collect::<Vec<_>>()
    );
    project.reject(&document, "clip-frame budget");
    document["clips"] = json!(
        (0..1100)
            .map(|id| clip(&format!("c{id}"), "t", "a0", id, 1))
            .chain([clip("bridge", "t", "a0", 0, 16_000_001)])
            .collect::<Vec<_>>()
    );
    project.reject(&document, "block-visit budget");
    assert!(!project.media().exists());
}
