//! Snapshot the dialogue companion without activating unrecognized files.
use std::{
    fs::{File, Metadata, OpenOptions},
    io::{self, BufReader, Read},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};
use trazempo_pose::audio_project::AudioDocument;
use trazempo_viewer::{RenderResult, dialogue::Dialogue};

#[path = "dialogue/probe.rs"]
mod probe;

pub(super) const FILE: &str = "dialogue.json";
const LIMIT: u64 = 2 * 1024 * 1024;
const CHANGED: &str = "dialogue.json changed since open; reopen the project";
const UNSAFE: &str = "expected regular dialogue.json";
// Darwin open(2) flags. NONBLOCK also prevents a raced-in FIFO from blocking open.
const O_NONBLOCK: i32 = 0x0004;
const O_NOFOLLOW: i32 = 0x0100;

pub(super) struct Companion {
    stamp: Option<Stamp>,
    score: Option<Vec<u8>>,
}

impl Companion {
    pub(super) fn open(source: &Path) -> RenderResult<Self> {
        let stamp = Stamp::at(source)?;
        let score = if let Some(stamp) = &stamp {
            let file = stamp.open_file(source)?;
            let score = if stamp.file.len <= LIMIT {
                let mut bytes = Vec::new();
                (&file).take(LIMIT + 1).read_to_end(&mut bytes)?;
                if bytes.len() as u64 != stamp.file.len {
                    return Err(CHANGED.into());
                }
                probe::is_score(&bytes[..])?.then_some(bytes)
            } else {
                // An oversized draft is still opaque, but a recognizable score
                // must fail the score limit even if its marker follows padding.
                let recognized = probe::is_score(BufReader::new((&file).take(stamp.file.len)))?;
                if recognized {
                    stamp.verify_file(&file)?;
                    if Stamp::at(source)?.as_ref() != Some(stamp) {
                        return Err(CHANGED.into());
                    }
                    return Err("dialogue.json exceeds 2 MiB".into());
                }
                None
            };
            stamp.verify_file(&file)?;
            score
        } else {
            None
        };
        let snapshot = Self { stamp, score };
        snapshot.require_unchanged(source)?;
        Ok(snapshot)
    }

    pub(super) fn score(&self) -> Option<&[u8]> {
        self.score.as_deref()
    }

    pub(super) fn is_opaque(&self) -> bool {
        self.stamp.is_some() && self.score.is_none()
    }

    pub(super) fn require_unchanged(&self, source: &Path) -> RenderResult<()> {
        let current = Stamp::at(source)?;
        // Only recognized scores have a bounded opening snapshot. An opaque
        // companion must still be the same file when we stream it into a copy.
        if let (Some(bytes), Some(original), Some(now)) =
            (&self.score, &self.stamp, &current)
        {
            if now.directory != original.directory || now.file.len != bytes.len() as u64 {
                return Err(CHANGED.into());
            }
            let file = now.open_file(source)?;
            let mut contents = Vec::with_capacity(bytes.len());
            (&file).take(now.file.len + 1).read_to_end(&mut contents)?;
            now.verify_file(&file)?;
            if contents != *bytes || Stamp::at(source)? != current {
                return Err(CHANGED.into());
            }
        } else if current != self.stamp {
            return Err(CHANGED.into());
        }
        Ok(())
    }

    pub(super) fn stage_opaque(&self, source: &Path, staged: &Path) -> RenderResult<()> {
        if let Some(stamp) = self.stamp.as_ref().filter(|_| self.is_opaque()) {
            let file = stamp.open_file(source)?;
            let mut out = OpenOptions::new().write(true).create_new(true).open(staged.join(FILE))?;
            // Copy no more than the verified opening size. Do not accumulate the
            // file in memory or follow an append indefinitely.
            if io::copy(&mut (&file).take(stamp.file.len), &mut out)? != stamp.file.len {
                return Err(CHANGED.into());
            }
            stamp.verify_file(&file)?;
        }
        Ok(())
    }
}

#[derive(PartialEq, Eq)]
struct Stamp {
    directory: (u64, u64),
    file: FileStamp,
}

impl Stamp {
    fn at(source: &Path) -> RenderResult<Option<Self>> {
        let directory = source.symlink_metadata()?;
        if !directory.is_dir() {
            return Err(CHANGED.into());
        }
        match source.join(FILE).symlink_metadata() {
            Ok(metadata) => Ok(Some(Self {
                directory: (directory.dev(), directory.ino()),
                file: FileStamp::of(&metadata)?,
            })),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(format!("cannot inspect {FILE}: {error}").into()),
        }
    }

    fn open_file(&self, source: &Path) -> RenderResult<File> {
        if Self::at(source)?.as_ref() != Some(self) {
            return Err(CHANGED.into());
        }
        let open = OpenOptions::new().read(true).custom_flags(O_NOFOLLOW | O_NONBLOCK)
            .open(source.join(FILE));
        // Check the path even when open failed so a disappearing or unsafe
        // replacement has the same diagnosis as one found by inspection.
        if Self::at(source)?.as_ref() != Some(self) {
            return Err(CHANGED.into());
        }
        let file = open.map_err(|error| format!("cannot open {FILE}: {error}"))?;
        self.verify_file(&file)?;
        Ok(file)
    }

    fn verify_file(&self, file: &File) -> RenderResult<()> {
        if FileStamp::of(&file.metadata()?)? != self.file {
            return Err(CHANGED.into());
        }
        Ok(())
    }
}

#[derive(PartialEq, Eq)]
struct FileStamp {
    identity: (u64, u64),
    len: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

impl FileStamp {
    fn of(metadata: &Metadata) -> RenderResult<Self> {
        if !metadata.is_file() {
            return Err(UNSAFE.into());
        }
        Ok(Self {
            identity: (metadata.dev(), metadata.ino()),
            len: metadata.len(),
            // ctime also catches edits that restore mtime or keep the same size.
            modified: (metadata.mtime(), metadata.mtime_nsec()),
            changed: (metadata.ctime(), metadata.ctime_nsec()),
        })
    }
}

pub(super) fn decode(bytes: &[u8], audio: &AudioDocument) -> RenderResult<Dialogue> {
    Dialogue::from_json(bytes, |id| audio.voice_clip(id).map(|clip| clip.asset_frames))
        .map_err(|error| format!("invalid {FILE}: {error}").into())
}
