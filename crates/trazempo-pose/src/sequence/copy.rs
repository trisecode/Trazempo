//! Stage only the montage and the files its source projects know how to open.

use super::{
    MANIFEST, MAX_BYTES, Object, Sequence, SequenceError, TransitionKind, VERSION, read_error,
};
use crate::audio_project::load_mixer;
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::{BTreeSet, HashSet},
    ffi::{CString, OsStr, c_char, c_int},
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::{ffi::OsStrExt, fs::MetadataExt},
    },
    path::{Component, Path, PathBuf},
};

const AUDIO: &str = "audio.json";
const AUDIO_MEDIA: &str = "audio-assets";
const MAX_MEDIA_BYTES: u64 = 128 * 1024 * 1024;
const PROJECT_FILES: &[(&str, bool, u64)] = &[
    ("graph.json", false, MAX_BYTES as u64),
    ("graph-edits.json", true, MAX_BYTES as u64),
    ("contacts.json", true, 512 * 1024),
    ("dialogue.json", true, u64::MAX), // An opaque draft can be larger than a dialogue score.
    ("editor-history.bin", true, 4 * 1024 * 1024),
];

pub(super) fn save(root: &Path, sequence: &Sequence) -> Result<PathBuf, SequenceError> {
    let mut records = Vec::with_capacity(sequence.shots.len());
    let mut seen = HashSet::new();
    let mut projects = Vec::new();
    for shot in &sequence.shots {
        let relative = shot
            .project_dir
            .strip_prefix(root)
            .map_err(|_| invalid("source project is outside sequence root"))?;
        let project = relative
            .to_str()
            .ok_or_else(|| invalid("project path is not UTF-8"))?;
        if seen.insert(relative) {
            projects.push(relative);
        }
        let mut record = json!({
            "id": shot.id,
            "project": project,
            "in_frame": shot.in_frame,
            "out_frame": shot.out_frame,
        });
        if let Some(transition) = shot.transition {
            let kind = match transition.kind {
                TransitionKind::Dissolve => "dissolve",
                TransitionKind::FadeBlack => "fade_black",
            };
            record["transition"] = json!({"kind": kind, "frames": transition.frames});
        }
        records.push(record);
    }
    let manifest = serde_json::to_vec(&json!({
        "version": VERSION,
        "fps": sequence.fps,
        "canvas": {"width": sequence.canvas.width, "height": sequence.canvas.height},
        "shots": records,
    }))
    .map_err(SequenceError::Json)?;
    if manifest.len() > MAX_BYTES {
        return Err(invalid(format!("{MANIFEST} exceeds 1 MiB")));
    }

    let source = Directory::open_root(root)?;
    let mut stage = Stage::new(root)?;
    write_new(&stage.path.join(MANIFEST), &manifest)?;
    copy_audio(&source, &stage.path)?;
    let mut copied = HashSet::new();
    for relative in projects {
        let from = source.descend(relative)?;
        // Case and normalization aliases can name the same directory on APFS.
        // Check the opened directory, never fold distinct paths by spelling.
        let metadata = from.fd.metadata().map_err(|err| read_error(&from.path, err))?;
        if !copied.insert((metadata.dev(), metadata.ino())) {
            continue;
        }
        let to = stage.path.join(relative);
        fs::create_dir_all(&to).map_err(|err| output_error("create", &to, err))?;
        for &(name, optional, limit) in PROJECT_FILES {
            if let Some(file) = from.file(name, optional)? {
                copy_file(file, &from.path.join(name), &to.join(name), limit)?;
            }
        }
        copy_audio(&from, &to)?;
    }
    // Validate the exact staged data, including range changes made to a source
    // graph since the editor opened. Never publish a partially copied montage.
    Sequence::open(&stage.path)?;
    stage.publish(root)
}

// Only extract the asset paths here. The native audio loader validates every
// field, count, digest, and WAV from the staged files before publication.
#[derive(Deserialize)]
struct AudioAssets {
    assets: Vec<Object<AssetPath>>,
}

#[derive(Deserialize)]
struct AssetPath {
    prepared_sha256: String,
}

fn copy_audio(from: &Directory, to: &Path) -> Result<(), SequenceError> {
    let Some(file) = from.file(AUDIO, true)? else {
        return Ok(());
    };
    let manifest = from.path.join(AUDIO);
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|err| read_error(&manifest, err))?;
    if bytes.len() > MAX_BYTES {
        return Err(invalid(format!("{} exceeds 1 MiB", manifest.display())));
    }
    let Object(doc): Object<AudioAssets> = serde_json::from_slice(&bytes)
        .map_err(|err| invalid(format!("invalid JSON in {}: {err}", manifest.display())))?;
    let digests: BTreeSet<_> = doc
        .assets
        .iter()
        .map(|Object(asset)| asset.prepared_sha256.as_str())
        .collect();
    if digests.len() > 128 {
        return Err(invalid(format!("{}: too many distinct prepared WAVs", manifest.display())));
    }
    if !digests.is_empty() {
        let source_media = from.descend(Path::new(AUDIO_MEDIA))?;
        let target_media = to.join(AUDIO_MEDIA);
        fs::create_dir_all(&target_media).map_err(|err| output_error("create", &target_media, err))?;
        let mut budget = MAX_MEDIA_BYTES;
        for digest in digests {
            if digest.len() != 64
                || !digest.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            {
                return Err(invalid(format!("{}: expected lowercase SHA-256 hex", manifest.display())));
            }
            let name = format!("{digest}.wav");
            let input = source_media.open_file(&name)?;
            budget -= copy_file(
                input,
                &source_media.path.join(&name),
                &target_media.join(&name),
                budget,
            )?;
        }
    }
    write_new(&to.join(AUDIO), &bytes)?;
    load_mixer(to).map_err(|source| SequenceError::Audio {
        project: from.path.clone(),
        source,
    })?;
    Ok(())
}

fn copy_file(file: File, from: &Path, to: &Path, limit: u64) -> Result<u64, SequenceError> {
    let len = file.metadata().map_err(|err| read_error(from, err))?.len();
    if len > limit {
        return Err(invalid(format!("{} exceeds copy size limit ({limit} bytes)", from.display())));
    }
    let mut output = new_file(to)?;
    let copied = io::copy(&mut file.take(len.saturating_add(1)), &mut output)
        .map_err(|err| output_error("copy to", to, err))?;
    if copied != len {
        return Err(invalid(format!("{} changed size during copy", from.display())));
    }
    Ok(len)
}

fn new_file(path: &Path) -> Result<File, SequenceError> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|err| output_error("create", path, err))
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), SequenceError> {
    new_file(path)?
        .write_all(bytes)
        .map_err(|err| output_error("write", path, err))
}

struct Directory {
    fd: File,
    path: PathBuf,
}

impl Directory {
    fn open_root(root: &Path) -> Result<Self, SequenceError> {
        let slash = Path::new("/");
        let base = Self {
            fd: File::open(slash).map_err(|err| read_error(slash, err))?,
            path: slash.to_owned(),
        };
        let relative = root
            .strip_prefix(slash)
            .map_err(|_| invalid("sequence root must be absolute"))?;
        base.descend(relative)
    }

    fn descend(&self, relative: &Path) -> Result<Self, SequenceError> {
        let mut path = self.path.clone();
        let mut fd = self.fd.try_clone().map_err(|err| read_error(&path, err))?;
        for component in relative.components() {
            let Component::Normal(name) = component else {
                return Err(invalid("invalid copy path component"));
            };
            path.push(name);
            fd = open_child(&fd, name, O_DIRECTORY).map_err(|err| read_error(&path, err))?;
        }
        Ok(Self { fd, path })
    }

    fn open_file(&self, name: &str) -> Result<File, SequenceError> {
        let path = self.path.join(name);
        let file = open_child(&self.fd, OsStr::new(name), O_NONBLOCK)
            .map_err(|err| read_error(&path, err))?;
        if !file.metadata().map_err(|err| read_error(&path, err))?.is_file() {
            return Err(invalid(format!("expected regular file: {}", path.display())));
        }
        Ok(file)
    }

    fn file(&self, name: &str, optional: bool) -> Result<Option<File>, SequenceError> {
        match self.open_file(name) {
            Ok(file) => Ok(Some(file)),
            Err(SequenceError::Read { source, .. })
                if optional && source.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err),
        }
    }
}

fn open_child(dir: &File, name: &OsStr, flags: c_int) -> io::Result<File> {
    let name = c_path(Path::new(name))?;
    // A single component relative to a held directory; neither a directory nor
    // a leaf symlink can redirect a copy. Nonblocking leaf opens reject FIFOs.
    let fd = unsafe { openat(dir.as_raw_fd(), name.as_ptr(), flags | O_NOFOLLOW | O_CLOEXEC) };
    if fd == -1 {
        Err(io::Error::last_os_error())
    } else {
        // A successful openat gives this call sole ownership of the descriptor.
        Ok(unsafe { File::from_raw_fd(fd) })
    }
}

struct Stage {
    path: PathBuf,
    published: bool,
}

impl Stage {
    fn new(root: &Path) -> Result<Self, SequenceError> {
        let parent = root
            .parent()
            .ok_or_else(|| invalid("sequence root has no sibling directory"))?;
        let template = parent.join(".trazempo-sequence-save-XXXXXX");
        let mut bytes = c_path(&template)
            .map_err(|err| output_error("create", &template, err))?
            .into_bytes_with_nul();
        // mkdtemp replaces the six X bytes and creates an exclusive mode-0700 directory.
        if unsafe { mkdtemp(bytes.as_mut_ptr().cast()) }.is_null() {
            return Err(output_error("create", &template, io::Error::last_os_error()));
        }
        bytes.pop();
        Ok(Self {
            path: PathBuf::from(OsStr::from_bytes(&bytes)),
            published: false,
        })
    }

    fn publish(&mut self, root: &Path) -> Result<PathBuf, SequenceError> {
        let name = root
            .file_name()
            .ok_or_else(|| invalid("sequence root has no directory name"))?;
        for version in 1..=u32::MAX {
            let mut sibling = name.to_os_string();
            sibling.push("-edited");
            if version > 1 {
                sibling.push(format!("-{version}"));
            }
            let dest = root.with_file_name(sibling);
            match rename_exclusive(&self.path, &dest) {
                Ok(()) => {
                    self.published = true;
                    return Ok(dest);
                }
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(err) => return Err(output_error("publish", &dest, err)),
            }
        }
        Err(invalid("no unused edited sibling name"))
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        if !self.published {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

fn invalid(message: impl Into<String>) -> SequenceError {
    SequenceError::Invalid(message.into())
}

fn output_error(operation: &str, path: &Path, err: io::Error) -> SequenceError {
    invalid(format!("cannot {operation} {}: {err}", path.display()))
}

fn c_path(path: &Path) -> io::Result<CString> {
    CString::new(path.as_os_str().as_bytes()).map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))
}

fn rename_exclusive(from: &Path, to: &Path) -> io::Result<()> {
    let (from, to) = (c_path(from)?, c_path(to)?);
    // Both paths are absolute siblings. There is deliberately no fallback to
    // ordinary rename, which could replace an existing empty directory.
    #[cfg(target_os = "macos")]
    let result = unsafe { renamex_np(from.as_ptr(), to.as_ptr(), 0x00000004) }; // RENAME_EXCL
    #[cfg(target_os = "linux")]
    let result = unsafe { renameat2(-100, from.as_ptr(), -100, to.as_ptr(), 1) }; // AT_FDCWD, RENAME_NOREPLACE
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

// Native open(2) flags for the supported copy targets; no new dependencies.
const O_NONBLOCK: c_int = OPEN_FLAGS.0;
const O_NOFOLLOW: c_int = OPEN_FLAGS.1;
const O_DIRECTORY: c_int = OPEN_FLAGS.2;
const O_CLOEXEC: c_int = OPEN_FLAGS.3;
#[cfg(target_os = "macos")]
const OPEN_FLAGS: (c_int, c_int, c_int, c_int) = (0x0004, 0x0100, 0x0010_0000, 0x0100_0000);
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const OPEN_FLAGS: (c_int, c_int, c_int, c_int) = (0o4000, 0o400000, 0o200000, 0o2000000);
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const OPEN_FLAGS: (c_int, c_int, c_int, c_int) = (0o4000, 0o100000, 0o40000, 0o2000000);

unsafe extern "C" {
    fn openat(dir: c_int, name: *const c_char, flags: c_int, ...) -> c_int;
    fn mkdtemp(template: *mut c_char) -> *mut c_char;
    #[cfg(target_os = "macos")]
    fn renamex_np(from: *const c_char, to: *const c_char, flags: std::ffi::c_uint) -> c_int;
    #[cfg(target_os = "linux")]
    fn renameat2(
        from_dir: c_int,
        from: *const c_char,
        to_dir: c_int,
        to: *const c_char,
        flags: std::ffi::c_uint,
    ) -> c_int;
}
