#![cfg(feature = "persistence")]

use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};
use trazempo_pose::{
    audio_mix::{Frame, MixError, MixStats},
    audio_project::load_mixer,
    sequence::{Sequence, SequenceError},
};

struct Project(PathBuf);

impl Project {
    fn new(fps: u32, duration: u32, shots: &[Value]) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let project = loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir()
                .join(format!("trazempo-sequence-audio-{}-{id}", std::process::id()));
            match fs::create_dir(&root) {
                Ok(()) => break Self(root),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("could not create audio fixture directory: {e}"),
            }
        };
        let canvas = json!({"width": 2, "height": 1});
        let graph = json!({"version": 3, "canvas": canvas, "fps": fps, "duration": duration,
                           "nodes": [{"id": "root", "parent": null, "order": 0}]});
        for name in ["a", "b"] {
            let source = project.0.join(name);
            fs::create_dir(&source).unwrap();
            fs::write(source.join("graph.json"), graph.to_string()).unwrap();
        }
        let manifest = json!({"version": 1, "canvas": canvas, "fps": fps, "shots": shots});
        fs::write(project.0.join("sequence.json"), manifest.to_string()).unwrap();
        project
    }

    fn open(&self) -> Sequence {
        Sequence::open(&self.0).unwrap()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn shot(id: &str, project: &str, start: u32, end: u32) -> Value {
    json!({"id": id, "project": project, "in_frame": start, "out_frame": end})
}

fn manifest(asset: Value, tracks: &[Value], clips: &[Value]) -> Value {
    json!({"version": 1, "sample_rate": 48000, "assets": [asset], "tracks": tracks, "clips": clips})
}

fn track(id: &str, kind: &str, gain: f64, mute: bool, solo: bool) -> Value {
    json!({"id": id, "kind": kind, "gain": gain, "mute": mute, "solo": solo})
}

fn clip(id: &str, track: &str, start: u64, len: usize) -> Value {
    json!({"id": id, "track_id": track, "asset_id": "pcm", "start": start,
           "source_start": 0, "source_end": len})
}

fn asset(dir: &Path, pcm: &[Frame]) -> Value {
    let data_len = (pcm.len() * 4) as u32;
    let mut wav = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0data\0\0\0\0".to_vec();
    wav[4..8].copy_from_slice(&(36 + data_len).to_le_bytes());
    wav[40..44].copy_from_slice(&data_len.to_le_bytes());
    wav.extend(pcm.iter().flatten().flat_map(|s| s.to_le_bytes()));
    let mut hash = Command::new("/usr/bin/shasum")
        .args(["-a", "256"])
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    hash.stdin.take().unwrap().write_all(&wav).unwrap();
    let digest = hash.wait_with_output().unwrap();
    assert!(digest.status.success());
    let digest = std::str::from_utf8(&digest.stdout[..64]).unwrap();
    let media = dir.join("audio-assets");
    fs::create_dir_all(&media).unwrap();
    fs::write(media.join(format!("{digest}.wav")), wav).unwrap();
    json!({"id": "pcm", "prepared_sha256": digest, "sample_frames": pcm.len()})
}

fn write_audio(dir: &Path, document: &Value) {
    fs::write(dir.join("audio.json"), document.to_string()).unwrap();
}

fn simple_audio(dir: &Path, start: u64, pcm: &[Frame], kind: &str) {
    let document = manifest(
        asset(dir, pcm),
        &[track("sound", kind, 1.0, false, false)],
        &[clip("sample", "sound", start, pcm.len())],
    );
    write_audio(dir, &document);
}

#[test]
fn hard_cut_keeps_adjacent_voice_impulses_repeats_and_bed() {
    let project = Project::new(
        24,
        2,
        &[
            shot("out", "a", 1, 2),
            shot("in", "b", 2, 3),
            shot("repeat", "a", 1, 2),
        ],
    );
    simple_audio(&project.0, 0, &[[10, -10]; 6002], "music");
    let a = project.0.join("a");
    simple_audio(&a, 3999, &[[111, -11], [901, 901]], "voice");
    let b = project.0.join("b");
    let mut binding = clip("voice", "sound", 3999, 2);
    binding["motion_id"] = json!("talk");
    binding["event_id"] = json!("line");
    let mut document = manifest(
        asset(&b, &[[902, 902], [222, -22]]),
        &[track("sound", "voice", 1.0, false, false)],
        &[],
    );
    document["bindings"] = json!([binding]);
    write_audio(&b, &document);

    let mix = project.open().audio_mix(&project.0).unwrap();
    assert_eq!(mix.duration_frames(), 6000);
    let mut crossing = [[99; 2]; 4];
    mix.render_block(1998, &mut crossing).unwrap();
    assert_eq!(crossing, [[10, -10], [121, -21], [232, -32], [10, -10]]);
    let mut stereo = [[99; 2]; 2];
    mix.render_block(2000, &mut stereo).unwrap();
    assert_eq!(stereo, crossing[2..]);
    mix.render_block(5999, &mut stereo).unwrap();
    assert_eq!(stereo, [[121, -21], [0, 0]]);

    let owners = mix.ownership();
    assert_eq!(owners.len(), 3);
    assert_eq!(owners[0].global_samples, 0..2000);
    assert_eq!(owners[0].map_local_sample(3999), Some(1999));
    assert_eq!(owners[0].map_local_sample(4000), None);
    assert_eq!(owners[1].shot_index, 1);
    assert_eq!(owners[1].global_frames, 1..2);
    assert_eq!(owners[1].local_frames, 2..3);
    assert_eq!(owners[1].map_local_sample(3999), None);
    assert_eq!(owners[1].map_local_sample(4000), Some(2000));
    assert_eq!(owners[2].shot_index, 2);
    assert_eq!(owners[2].map_local_sample(3999), Some(5999));
}

#[test]
fn both_transition_kinds_switch_local_audio_at_the_integer_midpoint() {
    for (kind, frames, local_start) in [("fade_black", 3, 6000), ("dissolve", 4, 8000)] {
        let mut incoming = shot("in", "b", 2, 8);
        incoming["transition"] = json!({"kind": kind, "frames": frames});
        let project = Project::new(24, 2, &[shot("out", "a", 1, 6), incoming]);
        simple_audio(&project.0, 5998, &[[10, -10]; 4], "ambience");
        simple_audio(
            &project.0.join("a"),
            7999,
            &[[100, -100], [900, -900]],
            "voice",
        );
        simple_audio(
            &project.0.join("b"),
            local_start - 1,
            &[[800, -800], [200, -200]],
            "voice",
        );

        let mix = project.open().audio_mix(&project.0).unwrap();
        let mut block = [[99; 2]; 4];
        mix.render_block(5998, &mut block).unwrap();
        assert_eq!(
            block,
            [[10, -10], [110, -110], [210, -210], [10, -10]],
            "{kind}"
        );
        let owners = mix.ownership();
        assert_eq!(owners[0].global_frames, 0..3);
        assert_eq!(owners[0].local_frames, 1..4);
        assert_eq!(owners[1].global_frames, 3..11 - frames);
        assert_eq!(owners[1].local_frames, (2 + frames as u32 / 2)..8);
        assert_eq!(owners[1].map_local_sample(local_start), Some(6000));
        assert_eq!(mix.duration_frames(), (11 - frames) * 2000);
    }
}

#[test]
fn fractional_samples_are_partitioned_by_rounded_absolute_boundaries() {
    let project = Project::new(
        29,
        1,
        &[
            shot("a", "a", 1, 2),
            shot("b", "a", 1, 2),
            shot("c", "a", 1, 2),
        ],
    );
    let mut pcm = [[0; 2]; 1657];
    pcm[0] = [111, -111];
    pcm[1] = [222, -222];
    pcm[1655] = [333, -333];
    pcm[1656] = [444, -444];
    simple_audio(&project.0.join("a"), 1654, &pcm, "voice");
    let mix = project.open().audio_mix(&project.0).unwrap();
    assert_eq!(mix.duration_frames(), 4966);
    assert_eq!(mix.ownership()[0].global_samples, 0..1655);
    assert_eq!(mix.ownership()[1].global_samples, 1655..3310);
    assert_eq!(mix.ownership()[2].global_samples, 3310..4966);
    assert_eq!(mix.ownership()[2].map_local_sample(3310), Some(4965));
    let mut pair = [[99; 2]; 2];
    for boundary in [1655, 3310] {
        mix.render_block(boundary - 1, &mut pair).unwrap();
        assert_eq!(pair, [[333, -333], [222, -222]]);
    }
    mix.render_block(4965, &mut pair).unwrap();
    assert_eq!(pair, [[444, -444], [0, 0]]);
}

#[test]
fn trim_preserves_original_fade_phase_and_sidecar_controls() {
    let project = Project::new(24, 1, &[shot("only", "a", 1, 2)]);
    simple_audio(&project.0, 0, &[[1000, -500]; 2000], "music");
    let a = project.0.join("a");
    let mut head = clip("head", "voice", 1998, 6);
    head["source_start"] = json!(1);
    head["source_end"] = json!(7);
    head["fade_in"] = json!(4);
    let mut tail = clip("tail", "voice", 3996, 6);
    tail["fade_out"] = json!(4);
    let mut pcm = [[8000, -4000]; 7];
    pcm[0] = [9000, 9000];
    let document = manifest(
        asset(&a, &pcm),
        &[
            track("voice", "voice", 2.0, false, true),
            track("other", "effects", 4.0, false, false),
            track("muted", "voice", 4.0, true, true),
        ],
        &[
            head,
            tail,
            clip("excluded", "other", 2000, 6),
            clip("silent", "muted", 2000, 6),
        ],
    );
    write_audio(&a, &document);
    let mix = project.open().audio_mix(&project.0).unwrap();
    let mut block = [[99; 2]; 4];
    mix.render_block(0, &mut block).unwrap();
    assert_eq!(
        block,
        [[9000, -4500], [13000, -6500], [17000, -8500], [17000, -8500]]
    );
    mix.render_block(1998, &mut block).unwrap();
    assert_eq!(block, [[13000, -6500], [9000, -4500], [0, 0], [0, 0]]);
}

#[test]
fn attenuates_once_after_sum_and_preserves_standalone_project_mix() {
    let project = Project::new(24, 1, &[shot("loud", "a", 0, 1), shot("quiet", "b", 0, 1)]);
    let a = project.0.join("a");
    let mut trimmed = clip("trimmed", "voice", 2000, 3);
    trimmed["source_start"] = json!(2);
    let document = manifest(
        asset(&a, &[[30000, -16384], [10000, -5000], [32767, -1]]),
        &[track("voice", "voice", 2.0, false, false)],
        &[clip("heard", "voice", 0, 2), trimmed],
    );
    write_audio(&a, &document);
    let mut bed = [[0; 2]; 2001];
    bed[0] = [10000, 0];
    bed[2000] = [10000, 0];
    simple_audio(&project.0, 0, &bed, "music");

    let mix = project.open().audio_mix(&project.0).unwrap();
    assert_eq!(
        mix.stats(),
        MixStats {
            peak: 70000.0,
            gain: 32767.0 / 70000.0,
        }
    );
    let mut output = [[99; 2]; 2];
    mix.render_block(0, &mut output).unwrap();
    assert_eq!(output, [[32767, -15339], [9362, -4681]]);
    mix.render_block(2000, &mut output).unwrap();
    assert_eq!(output, [[4681, 0], [0, 0]]);

    let standalone = load_mixer(&a).unwrap().unwrap();
    assert_eq!(standalone.duration_frames(), 2001);
    assert_eq!(
        standalone.stats(),
        MixStats {
            peak: 65534.0,
            gain: 0.5,
        }
    );
    standalone.render_block(0, &mut output).unwrap();
    assert_eq!(output, [[30000, -16384], [10000, -5000]]);
}

#[test]
fn missing_sidecars_render_sparse_silence_and_invalid_sidecars_fail_in_place() {
    let shots: Vec<_> = (0..16).map(|i| shot(&format!("s{i}"), "a", 0, 3600)).collect();
    let project = Project::new(1, 3600, &shots);
    let sequence = project.open();
    let mix = sequence.audio_mix(&project.0).unwrap();
    assert_eq!(mix.duration_frames(), 2_764_800_000);
    assert_eq!(
        mix.stats(),
        MixStats {
            peak: 0.0,
            gain: 1.0,
        }
    );
    let mut block = [[99; 2]; 2];
    assert_eq!(
        mix.render_block(u64::MAX, &mut block),
        Err(MixError::TimelineOverflow)
    );
    assert_eq!(block, [[99; 2]; 2]);
    mix.render_block(2_764_799_999, &mut block).unwrap();
    assert_eq!(block, [[0; 2]; 2]);

    let a = project.0.join("a");
    let missing = json!({"id": "pcm", "prepared_sha256": "0".repeat(64), "sample_frames": 1});
    let bad_media = manifest(missing, &[], &[]).to_string();
    for (dir, bytes, why) in [
        (&a, bad_media.as_str(), "expected real audio-assets directory"),
        (&project.0, "{", "invalid JSON in audio.json"),
    ] {
        let sidecar = dir.join("audio.json");
        fs::write(&sidecar, bytes).unwrap();
        let error = sequence.audio_mix(&project.0).err().unwrap();
        let SequenceError::Audio { project, source } = error else {
            panic!("expected audio error, got {error}");
        };
        assert_eq!(project, dir.canonicalize().unwrap());
        assert!(source.to_string().starts_with(why), "{source}");
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), bytes);
    }
}

#[test]
fn contiguous_fractional_splits_preserve_source_phase() {
    for (start, cut, end, impulse, global) in [(3, 6, 9, 9931, 4965), (2, 3, 5, 4965, 1655)] {
        let project = Project::new(29, 1, &[
            shot("left", "a", start, cut),
            shot("right", "a", cut, end),
        ]);
        simple_audio(&project.0.join("a"), impulse, &[[111, -111]], "voice");
        let mix = project.open().audio_mix(&project.0).unwrap();
        let mut pair = [[0; 2]; 2];
        mix.render_block(global, &mut pair).unwrap();
        assert_eq!(pair, [[111, -111], [0, 0]]);
    }
}
