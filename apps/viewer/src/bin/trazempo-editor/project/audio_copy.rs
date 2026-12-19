//! Keep Save Copy independent of audio output, but never publish an unverified bundle.
use objc2::{
    class, msg_send,
    rc::{Retained, autoreleasepool},
    runtime::AnyObject,
};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSError, NSString};
use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{self, Read},
    path::Path,
};
use trazempo_pose::audio_project::{self, AudioDocument};
use trazempo_viewer::RenderResult;

const MANIFEST: &str = "audio.json";
const MEDIA: &str = "audio-assets";
// Bound writes before the shared loader checks the staged bundle.
const MANIFEST_LIMIT: u64 = 1024 * 1024;
const MEDIA_LIMIT: u64 = 128 * 1024 * 1024;
const WAV_LIMIT: usize = 128;

pub(super) enum Snapshot {
    Absent,
    Broken(String),
    Healthy(AudioDocument),
}

impl Snapshot {
    pub(super) fn open(source: &Path) -> Self {
        let load = || -> RenderResult<Self> {
            let before = read_manifest(source);
            // Keep the shared loader's diagnostics for initially broken sidecars.
            let document = audio_project::load_audio_document(source)?;
            let before = before?;
            let opened = document.as_ref().map(AudioDocument::manifest_bytes);
            if before.as_deref() != opened
                || (opened.is_some() && read_manifest(source)?.as_deref() != opened)
            {
                return Err("audio.json changed during open; reopen the project".into());
            }
            Ok(document.map_or(Self::Absent, Self::Healthy))
        };
        load().unwrap_or_else(|error| Self::Broken(error.to_string()))
    }

    pub(super) fn document(&self) -> Result<Option<&AudioDocument>, &str> {
        match self {
            Self::Absent => Ok(None),
            Self::Broken(error) => Err(error),
            Self::Healthy(document) => Ok(Some(document)),
        }
    }

    pub(super) fn stage_into(
        &self,
        source: &Path,
        staged: &Path,
        committed_manifest: Option<&[u8]>,
    ) -> RenderResult<()> {
        let Self::Healthy(document) = self else {
            // Desktop reports Broken on open and continues in graph-only mode.
            return if committed_manifest.is_none() {
                Ok(())
            } else {
                Err("cannot save audio edits without a healthy audio snapshot".into())
            };
        };
        let manifest = document.manifest_bytes();
        require_dir(source)?;
        if read_manifest(source)?.as_deref() != Some(manifest) {
            return Err("audio.json changed since open; reopen the project".into());
        }
        // The opened bytes guard the source; the committed bytes belong in the copy.
        let bytes = committed_manifest.unwrap_or(manifest);
        let digests = asset_digests(bytes)?;
        if !digests.is_empty() {
            let from = source.join(MEDIA);
            let to = staged.join(MEDIA);
            require_dir(&from)?;
            fs::create_dir(&to)?;
            let mut remaining = MEDIA_LIMIT;
            for digest in digests {
                let name = format!("{digest}.wav");
                let path = from.join(&name);
                let input = regular_file(&path, "prepared audio file")?;
                let mut output = File::create(to.join(name))?;
                let size = io::copy(&mut input.take(remaining + 1), &mut output)
                    .map_err(|error| format!("cannot copy {}: {error}", path.display()))?;
                remaining = remaining
                    .checked_sub(size)
                    .ok_or("aggregate prepared audio exceeds 128 MiB")?;
            }
        }
        fs::write(staged.join(MANIFEST), bytes)?;
        // Verify the exact bytes that would publish, including WAV layout, frame
        // counts, digests, mix validity, and assets unused by the audible mix.
        audio_project::load_mixer(staged)?.ok_or("staged audio.json is missing")?;
        Ok(())
    }
}

fn require_dir(path: &Path) -> RenderResult<()> {
    let error = || format!("expected real directory: {}", path.display());
    if !path
        .symlink_metadata()
        .map_err(|e| format!("{}: {e}", error()))?
        .is_dir()
    {
        return Err(error().into());
    }
    Ok(())
}

fn regular_file(path: &Path, description: &str) -> RenderResult<File> {
    let contextual = |error| format!("cannot open {}: {error}", path.display());
    if !path.symlink_metadata().map_err(contextual)?.is_file() {
        return Err(format!("expected regular {description}: {}", path.display()).into());
    }
    Ok(File::open(path).map_err(contextual)?)
}

fn read_manifest(source: &Path) -> RenderResult<Option<Vec<u8>>> {
    let path = source.join(MANIFEST);
    match path.symlink_metadata() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("cannot inspect audio.json: {error}").into()),
        Ok(metadata) if !metadata.is_file() => return Err("expected regular audio.json".into()),
        Ok(_) => {}
    }
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MANIFEST_LIMIT + 1)
        .read_to_end(&mut bytes)?;
    bound_manifest(&bytes)?;
    Ok(Some(bytes))
}

fn bound_manifest(bytes: &[u8]) -> RenderResult<()> {
    if bytes.len() as u64 > MANIFEST_LIMIT {
        Err("audio.json exceeds 1 MiB".into())
    } else {
        Ok(())
    }
}

fn asset_digests(bytes: &[u8]) -> RenderResult<BTreeSet<String>> {
    bound_manifest(bytes)?;
    // Foundation only projects the digest paths; the shared Rust loader remains
    // authoritative for manifest syntax, schema and all media validation.
    autoreleasepool(|_| {
        let data = NSData::with_bytes(bytes);
        // SAFETY: Foundation accepts NSData, NSUInteger options (zero means
        // strict JSON), and an NSError out-parameter. Check returned types below.
        let json: Result<Retained<AnyObject>, Retained<NSError>> = unsafe {
            msg_send![class!(NSJSONSerialization), JSONObjectWithData: &*data, options: 0usize, error: _]
        };
        let json = json
            .map_err(|error| format!("cannot read asset paths from audio.json: {error}"))?
            .downcast::<NSDictionary>()
            .map_err(|_| "expected audio.json object")?;
        let assets = json
            .objectForKey(&NSString::from_str("assets"))
            .and_then(|value| value.downcast::<NSArray>().ok())
            .ok_or("expected audio.json assets array")?;
        let key = NSString::from_str("prepared_sha256");
        let mut digests = BTreeSet::new();
        for index in 0..assets.count() {
            let digest = assets
                .objectAtIndex(index)
                .downcast::<NSDictionary>()
                .ok()
                .and_then(|asset| asset.objectForKey(&key))
                .and_then(|value| value.downcast::<NSString>().ok())
                .ok_or("expected prepared_sha256 in audio asset")?
                .to_string();
            if digest.len() != 64
                || !digest.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
            {
                return Err("expected lowercase SHA-256 hex in audio asset".into());
            }
            digests.insert(digest);
            if digests.len() > WAV_LIMIT {
                return Err("too many distinct prepared WAVs (maximum 128)".into());
            }
        }
        Ok(digests)
    })
}
