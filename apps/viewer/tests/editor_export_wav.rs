#[path = "../src/bin/trazempo-editor/export/audio.rs"]
mod audio;

use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::Command,
};
use trazempo_pose::audio_mix::{Clip, Frame, Mixer, Track};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let output = Command::new("mktemp").arg("-d").output().unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(output.stderr.is_empty(), "{output:?}");
        Self(PathBuf::from(
            String::from_utf8(output.stdout).unwrap().trim_end(),
        ))
    }

    fn wav(&self) -> PathBuf {
        self.0.join("mix.wav")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn clip(start: u64, samples: &[Frame]) -> Clip {
    Clip {
        samples: samples.into(),
        source: 0..samples.len(),
        start,
        fade_in: 0,
        fade_out: 0,
    }
}

fn assert_header(path: &Path, frames: usize) -> Vec<u8> {
    let wav = fs::read(path).unwrap();
    assert_eq!(wav.len(), 44 + 4 * frames);
    assert_eq!(&wav[..4], b"RIFF");
    assert_eq!(&wav[4..8], &(36 + 4 * frames as u32).to_le_bytes());
    assert_eq!(
        &wav[8..40],
        b"WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0data"
    );
    assert_eq!(&wav[40..44], &(4 * frames as u32).to_le_bytes());
    wav
}

fn pcm(frame: &[u8]) -> Frame {
    [
        i16::from_le_bytes([frame[0], frame[1]]),
        i16::from_le_bytes([frame[2], frame[3]]),
    ]
}

#[test]
fn decodes_the_shared_mix_at_both_ends_of_a_206_frame_take() {
    const SAMPLES: usize = 412_000;
    let scratch = Scratch::new();
    let path = scratch.wav();
    let mixer = Mixer::new(vec![
        Track {
            clips: vec![
                clip(0, &[[i16::MIN, i16::MAX]]),
                clip(206_000, &[[200, -30]]),
                clip(SAMPLES as u64 - 1, &[[777, -555], [123, 987]]),
            ],
            ..Track::default()
        },
        Track {
            clips: vec![clip(206_000, &[[20, 50]])],
            gain: 0.5,
            ..Track::default()
        },
    ])
    .unwrap();
    assert_eq!(mixer.duration_frames(), SAMPLES as u64 + 1);

    audio::write_mix(&path, &mixer, 206, 24).unwrap();
    let wav = assert_header(&path, SAMPLES);
    let decoded = Command::new("ffmpeg")
        .args(["-nostdin", "-v", "error", "-protocol_whitelist", "file", "-i"])
        .arg(path)
        .args(["-map", "0:a:0", "-c:a", "pcm_s16le", "-f", "s16le", "pipe:1"])
        .output()
        .unwrap();
    assert_eq!(decoded.status.code(), Some(0), "{:?}", decoded.stderr);
    assert!(decoded.stderr.is_empty(), "{:?}", decoded.stderr);
    assert_eq!(decoded.stdout, wav[44..]);
    let mut expected = vec![[0; 2]; SAMPLES];
    mixer.render_block(0, &mut expected).unwrap();
    assert!(
        decoded
            .stdout
            .chunks_exact(4)
            .map(pcm)
            .eq(expected.iter().copied())
    );
    for (index, frame) in [
        (0, [i16::MIN, i16::MAX]),
        (1, [0, 0]),
        (206_000, [210, -5]),
        (SAMPLES - 2, [0, 0]),
        (SAMPLES - 1, [777, -555]),
    ] {
        assert_eq!(pcm(&decoded.stdout[4 * index..]), frame);
    }
}

#[test]
fn rounds_picture_duration_to_nearest_even_and_pads_with_silence() {
    let scratch = Scratch::new();
    let mixer = Mixer::new(vec![Track {
        clips: vec![clip(0, &[[1, -2]])],
        ..Track::default()
    }])
    .unwrap();
    for (index, (frames, fps, expected)) in [
        (1, 769, 62), // Just below half.
        (1, 768, 62), // 62.5 -> even 62.
        (1, 767, 63), // Just above half.
        (3, 768, 188), // 187.5 -> even 188.
        (0, 24, 0),
        (1, u32::MAX, 0),
    ]
    .into_iter()
    .enumerate()
    {
        let path = scratch.0.join(format!("{index}.wav"));
        audio::write_mix(&path, &mixer, frames, fps).unwrap();
        let wav = assert_header(&path, expected);
        if expected > 0 {
            assert_eq!(pcm(&wav[44..48]), [1, -2]);
            assert!(wav[48..].iter().all(|&byte| byte == 0));
        }
    }
}

#[test]
fn rejects_invalid_durations_before_creating_a_file() {
    let scratch = Scratch::new();
    let path = scratch.wav();
    let mixer = Mixer::new(vec![]).unwrap();
    let first_too_large = u64::from((u32::MAX - 36) / 4) + 1;

    for (frames, fps, message) in [
        (206, 0, "WAV export requires a nonzero picture frame rate"),
        (first_too_large, 48_000, "export exceeds the RIFF/WAV size limit"),
        (u64::MAX, 1, "export exceeds the RIFF/WAV size limit"),
    ] {
        let error = audio::write_mix(&path, &mixer, frames, fps).unwrap_err();
        assert_eq!(error.to_string(), message);
        assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 0);
    }
}

#[test]
fn leaves_existing_outputs_unchanged() {
    let scratch = Scratch::new();
    let path = scratch.wav();
    let dir = scratch.0.join("directory.wav");
    fs::write(&path, b"existing output").unwrap();
    fs::create_dir(&dir).unwrap();
    let mixer = Mixer::new(vec![]).unwrap();
    let reject = |path: &Path| {
        let error = audio::write_mix(path, &mixer, 206, 24).unwrap_err();
        assert_eq!(
            error.downcast_ref::<std::io::Error>().unwrap().kind(),
            ErrorKind::AlreadyExists
        );
    };
    reject(&path);
    reject(&dir);
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let live = scratch.0.join("live.wav");
        let dangling = scratch.0.join("dangling.wav");
        symlink("mix.wav", &live).unwrap();
        symlink("missing", &dangling).unwrap();
        reject(&live);
        reject(&dangling);
        assert_eq!(fs::read_link(&live).unwrap(), Path::new("mix.wav"));
        assert_eq!(fs::read_link(&dangling).unwrap(), Path::new("missing"));
        assert!(!scratch.0.join("missing").exists());
        assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 4);
    }
    assert_eq!(fs::read(&path).unwrap(), b"existing output");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn removes_only_the_partial_created_by_a_failed_write() {
    const CHILD: &str = "TRAZEMPO_TEST_WAV_WRITE_LIMIT";
    if std::env::var_os(CHILD).is_none() {
        // Cap regular-file writes only in the child. A header fits but the mix
        // does not, so the error occurs after exclusive creation.
        let output = Command::new("/bin/sh")
            .args(["-c", "trap '' XFSZ; ulimit -f 1 && exec \"$@\"", "sh"])
            .arg(std::env::current_exe().unwrap())
            .args(["--exact", "removes_only_the_partial_created_by_a_failed_write"])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        assert!(output.stderr.is_empty(), "{output:?}");
        return;
    }
    let scratch = Scratch::new();
    let path = scratch.wav();
    let other = scratch.0.join("other.wav");
    fs::write(&other, b"keep").unwrap();
    let mixer = Mixer::new(vec![]).unwrap();
    let error = audio::write_mix(&path, &mixer, 206, 24).unwrap_err();
    assert_eq!(
        error.downcast_ref::<std::io::Error>().unwrap().kind(),
        ErrorKind::FileTooLarge
    );
    assert!(!path.exists());
    assert_eq!(fs::read(&other).unwrap(), b"keep");
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 1);
}
