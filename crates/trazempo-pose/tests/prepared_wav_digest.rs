#![cfg(all(feature = "persistence", target_os = "macos"))]

use serde_json::json;
use std::{
    env,
    ffi::{CStr, c_char, c_int},
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    ptr,
};
use trazempo_pose::{audio_mix::MixStats, audio_project::load_mixer};

struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        for n in 0.. {
            let path = env::temp_dir().join(format!("trazempo-wav-digest-{}-{n}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("test directory: {error}"),
            }
        }
        unreachable!()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn prepared_wav(dir: &Path, id: &str, frame: [i16; 2]) -> (String, PathBuf, Vec<u8>) {
    let mut wav = b"RIFF\x28\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0data\x04\0\0\0".to_vec();
    wav.extend(frame.into_iter().flat_map(i16::to_le_bytes));
    let path = dir.join(id);
    fs::write(&path, &wav).unwrap();
    // Use the established verifier as the independent fixture oracle, before
    // installing the sandbox. The loader itself gets no subprocess access.
    let hash = Command::new("/usr/bin/shasum")
        .args(["-a", "256"])
        .arg(&path)
        .output()
        .unwrap();
    assert_eq!(hash.status.code(), Some(0), "{hash:?}");
    assert!(hash.stderr.is_empty(), "{hash:?}");
    let digest = String::from_utf8(hash.stdout[..64].to_vec()).unwrap();
    let asset = dir.join(format!("{digest}.wav"));
    fs::rename(path, &asset).unwrap();
    (digest, asset, wav)
}

fn deny_subprocesses() {
    // The sandbox is irreversible but applies only to the isolated test child.
    unsafe extern "C" {
        fn sandbox_init(profile: *const c_char, flags: u64, error: *mut *mut c_char) -> c_int;
        fn sandbox_free_error(error: *mut c_char);
    }
    let profile = c"(version 1)(allow default)(deny process-fork)(deny process-exec)";
    let mut error = ptr::null_mut();
    // SAFETY: flags=0 takes a NUL-terminated literal profile and writes an optional error pointer.
    let status = unsafe { sandbox_init(profile.as_ptr(), 0, &mut error) };
    if !error.is_null() {
        // SAFETY: the API supplies a NUL-terminated error owned by the caller.
        let message = unsafe { CStr::from_ptr(error) }.to_string_lossy().into_owned();
        unsafe { sandbox_free_error(error) };
        assert_eq!(status, 0, "sandbox_init: {message}");
    }
    assert_eq!(status, 0, "sandbox_init failed without a diagnostic");
    let denied = Command::new("/usr/bin/shasum")
        .arg("--version")
        .output()
        .expect_err("test sandbox must deny the legacy verifier");
    assert_eq!(denied.kind(), io::ErrorKind::PermissionDenied, "{denied}");
}

#[test]
fn verifies_each_prepared_wav_when_process_creation_is_denied() {
    const CHILD: &str = "TRAZEMPO_WAV_DIGEST_TEST_CHILD";
    if env::var_os(CHILD).is_none() {
        let output = Command::new(env::current_exe().unwrap())
            .args(["--exact", "verifies_each_prepared_wav_when_process_creation_is_denied"])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stdout));
        assert!(output.stderr.is_empty(), "{output:?}");
        return;
    }

    let project = Project::new();
    let media = project.0.join("audio-assets");
    fs::create_dir(&media).unwrap();
    let (audible, audible_path, audible_bytes) = prepared_wav(&media, "heard", [300, -400]);
    let (muted, path, mut bytes) = prepared_wav(&media, "muted", [50, -60]);
    let manifest = json!({"version":1,"sample_rate":48000,
        "assets":[{"id":"heard","prepared_sha256":audible,"sample_frames":1},
                  {"id":"muted","prepared_sha256":muted,"sample_frames":1}],
        "tracks":[{"id":"on","kind":"effects"},{"id":"off","kind":"effects","mute":true}],
        "clips":[{"id":"a","track_id":"on","asset_id":"heard","start":0,"source_start":0,"source_end":1},
                 {"id":"b","track_id":"off","asset_id":"muted","start":0,"source_start":0,"source_end":1}]
    }).to_string();
    let manifest_path = project.0.join("audio.json");
    fs::write(&manifest_path, &manifest).unwrap();
    deny_subprocesses();

    let mixer = load_mixer(&project.0).unwrap().unwrap();
    assert_eq!(mixer.duration_frames(), 1);
    assert_eq!(mixer.stats(), MixStats { peak: 400.0, gain: 1.0 });
    let mut pcm = [[0; 2]; 2];
    mixer.render_block(0, &mut pcm).unwrap();
    assert_eq!(pcm, [[300, -400], [0, 0]]);

    bytes[44] ^= 1;
    fs::write(&path, &bytes).unwrap();
    assert_eq!(
        load_mixer(&project.0).err().expect("no partial mixer").to_string(),
        "prepared audio 'muted': SHA-256 mismatch"
    );
    assert_eq!(fs::read(path).unwrap(), bytes);
    assert_eq!(fs::read(audible_path).unwrap(), audible_bytes);
    assert_eq!(fs::read_to_string(manifest_path).unwrap(), manifest);
    assert_eq!(fs::read_dir(&project.0).unwrap().count(), 2);
    assert_eq!(fs::read_dir(&media).unwrap().count(), 2);
}
