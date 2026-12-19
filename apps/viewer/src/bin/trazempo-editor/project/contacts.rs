//! Snapshot the contacts sidecar and reject raced changes at Save Copy time.
use std::{
    fs::{File, Metadata, OpenOptions},
    io::{self, Read},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};
use trazempo_viewer::{RenderResult, contacts::Contacts};

pub(super) const FILE: &str = "contacts.json";
const LIMIT: u64 = 512 * 1024;
const CHANGED: &str = "contacts.json changed since open; reopen the project";
const UNSAFE: &str = "expected regular contacts.json";
// Darwin open(2) flags. NONBLOCK also prevents a raced-in FIFO from blocking open.
const O_NONBLOCK: i32 = 0x0004;
const O_NOFOLLOW: i32 = 0x0100;

pub(super) struct Companion {
    stamp: Option<Stamp>,
    document: Option<Vec<u8>>,
}

impl Companion {
    pub(super) fn open(source: &Path) -> RenderResult<Self> {
        let stamp = Stamp::at(source)?;
        let document = if let Some(stamp) = &stamp {
            if stamp.file.len > LIMIT {
                return Err(format!("contacts.json exceeds {LIMIT} bytes").into());
            }
            let file = stamp.open_file(source)?;
            let mut bytes = Vec::new();
            (&file).take(stamp.file.len + 1).read_to_end(&mut bytes)?;
            if bytes.len() as u64 != stamp.file.len {
                return Err(CHANGED.into());
            }
            stamp.verify_file(&file)?;
            Some(bytes)
        } else {
            None
        };
        let snapshot = Self { stamp, document };
        snapshot.require_unchanged(source)?;
        Ok(snapshot)
    }

    pub(super) fn bytes(&self) -> Option<&[u8]> {
        self.document.as_deref()
    }

    pub(super) fn require_unchanged(&self, source: &Path) -> RenderResult<()> {
        let current = Stamp::at(source)?;
        // A recognized sidecar is compared by content, like dialogue scores:
        // touching it or replacing it with an identical regular file must not
        // strand pending edits. Only different bytes (or a missing/unsafe file)
        // are a conflict. Without a snapshot the stamp alone guards the path.
        if let (Some(bytes), Some(original), Some(now)) = (&self.document, &self.stamp, &current) {
            if now.directory != original.directory || now.file.len != bytes.len() as u64 {
                return Err(CHANGED.into());
            }
            let file = now.open_file(source)?;
            let mut contents = Vec::with_capacity(bytes.len());
            (&file).take(now.file.len + 1).read_to_end(&mut contents)?;
            now.verify_file(&file)?;
            if contents != *bytes || Stamp::at(source)?.as_ref() != Some(now) {
                return Err(CHANGED.into());
            }
        } else if current != self.stamp {
            return Err(CHANGED.into());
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

pub(super) fn decode(bytes: &[u8], duration: f64) -> RenderResult<Contacts> {
    Contacts::from_json(bytes, duration)
        .map_err(|error| format!("invalid {FILE}: {error}").into())
}
