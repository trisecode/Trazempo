//! Bridge from the Python SDK's v1 audio sidecar to the shared mixer.

mod edit;
#[cfg(target_os = "macos")]
mod platform_digest;
#[cfg(target_os = "macos")]
use platform_digest::{SHA256_PROVIDER, matches_sha256};
pub use edit::{
    AudioDocument, AudioEdit, ClipStart, EventMarker, PlacementId, PlacementView, VoiceClip,
    WaveformPeak, load_audio_document,
};

use crate::audio_mix::{Clip, Frame, MixInput, Mixer, SAMPLE_RATE, Track};
use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, Visitor, value::MapAccessDeserializer},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
    fs::File,
    io::{self, Read},
    marker::PhantomData,
    path::{Component, Path, PathBuf},
    sync::Arc,
};
#[cfg(not(target_os = "macos"))]
use std::{
    io::Write,
    process::{Command, Stdio},
};

#[cfg(not(target_os = "macos"))]
const SHA256_PROVIDER: &str = "/usr/bin/shasum";

const MANIFEST_BYTES: usize = 1024 * 1024;
const MAX_WAV_BYTES: u64 = 128 * 1024 * 1024;
const MAX_WAVS: usize = 128;
const MAX_CLIP_FRAMES: u64 = 64_000_000;
const MAX_BLOCK_VISITS: u64 = 16_000_000;
const WAV_HEADER: u64 = 44;
const FRAME_BYTES: u64 = 4;
const MAX_WAV_FRAMES: u64 = (u32::MAX as u64 - 36) / FRAME_BYTES;

#[derive(Debug)]
pub struct AudioProjectError {
    message: String,
    source: Option<Box<dyn Error + Send + Sync>>,
}

impl AudioProjectError {
    fn invalid(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            source: None,
        }
    }

    fn caused_by(message: impl Into<String>, source: impl Error + Send + Sync + 'static) -> Self {
        Self {
            message: message.into(),
            source: Some(Box::new(source)),
        }
    }
}

impl fmt::Display for AudioProjectError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.message)?;
        if let Some(source) = &self.source {
            write!(out, ": {source}")?;
        }
        Ok(())
    }
}

impl Error for AudioProjectError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source.as_deref().map(|error| error as &dyn Error)
    }
}

type Result<T> = std::result::Result<T, AudioProjectError>;

// Force JSON objects (serde's derived struct reader also accepts arrays) while
// letting the derived reader reject duplicate and unknown keys on the stream.
struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(de: D) -> std::result::Result<Self, D::Error> {
        struct ObjectVisitor<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for ObjectVisitor<T> {
            type Value = Object<T>;

            fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
                out.write_str("a JSON object")
            }

            fn visit_map<M: MapAccess<'de>>(
                self,
                map: M,
            ) -> std::result::Result<Self::Value, M::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Object)
            }
        }

        de.deserialize_map(ObjectVisitor(PhantomData))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u32,
    sample_rate: u32,
    assets: Vec<Object<Asset>>,
    tracks: Vec<Object<TrackRow>>,
    clips: Vec<Object<Placement>>,
    #[serde(default)]
    bindings: Vec<Object<Placement>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asset {
    id: String,
    prepared_sha256: String,
    sample_frames: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TrackRow {
    id: String,
    kind: String,
    #[serde(default = "unity")]
    gain: f64,
    #[serde(default)]
    mute: bool,
    #[serde(default)]
    solo: bool,
}

fn unity() -> f64 {
    1.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Placement {
    id: String,
    track_id: String,
    asset_id: String,
    start: u64,
    source_start: u64,
    source_end: u64,
    #[serde(default)]
    fade_in: u64,
    #[serde(default)]
    fade_out: u64,
    #[serde(default, deserialize_with = "present_string")]
    motion_id: Option<String>,
    #[serde(default, deserialize_with = "present_string")]
    event_id: Option<String>,
}

// These keys may be omitted but an explicit null is never a Python v1 value.
fn present_string<'de, D: Deserializer<'de>>(
    de: D,
) -> std::result::Result<Option<String>, D::Error> {
    String::deserialize(de).map(Some)
}

/// Load and preflight the optional `audio.json` in a local project directory.
///
/// `Ok(None)` means the project has no sidecar; a present but invalid sidecar
/// or missing/corrupt prepared media is an error, even on inaudible tracks.
/// Paths inside the project must not be symlinks. Load from a stable project
/// tree; the caller is responsible for its location and any concurrent edits.
/// Bound placements use the saved `start`, without reopening graph or originals.
pub fn load_mixer(project_dir: &Path) -> Result<Option<Mixer>> {
    Ok(load_project(project_dir)?.map(|project| project.mixer))
}

/// Use the same validation and decoding as `load_mixer` without attenuating
/// the source: the sequence measures its own peak after trimming and summing.
pub(crate) fn load_mix_input(project_dir: &Path) -> Result<Option<MixInput>> {
    Ok(load_project_with(project_dir, std::convert::identity)?.map(|project| project.mixer))
}

struct LoadedProject<T = Mixer> {
    bytes: Vec<u8>,
    manifest: Manifest,
    samples: Samples,
    mixer: T,
}

fn load_project(project_dir: &Path) -> Result<Option<LoadedProject>> {
    load_project_with(project_dir, Mixer::from_input)
}

fn load_project_with<T>(
    project_dir: &Path,
    finish: impl FnOnce(MixInput) -> T,
) -> Result<Option<LoadedProject<T>>> {
    let Some((dir, bytes)) = read_manifest(project_dir)? else {
        return Ok(None);
    };
    let manifest = parse_manifest(&bytes)?;
    let plan = validate_manifest(&manifest)?;
    let samples = load_samples(&dir, &plan.distinct)?;
    let mixer = finish(plan.build_input(&samples)?);
    Ok(Some(LoadedProject {
        bytes,
        manifest,
        samples,
        mixer,
    }))
}

fn read_manifest(project_dir: &Path) -> Result<Option<(PathBuf, Vec<u8>)>> {
    // Strip trailing separators and `/.` so lstat checks the project entry
    // itself, not the directory a final symlink happens to point into.
    if project_dir
        .components()
        .any(|part| part == Component::ParentDir)
    {
        return Err(AudioProjectError::invalid(
            "expected project directory without traversal",
        ));
    }
    let dir: PathBuf = project_dir.components().collect();
    require_dir(&dir, "project directory")?;
    let path = dir.join("audio.json");
    let metadata = match path.symlink_metadata() {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(AudioProjectError::caused_by(
                "cannot inspect audio.json",
                error,
            ));
        }
    };
    if !metadata.is_file() {
        return Err(AudioProjectError::invalid("expected regular audio.json"));
    }
    let limit = MANIFEST_BYTES as u64;
    let oversized = || AudioProjectError::invalid("audio.json exceeds 1 MiB");
    if metadata.len() > limit {
        return Err(oversized());
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(limit + 1).read_to_end(&mut bytes))
        .map_err(|error| AudioProjectError::caused_by("cannot read audio.json", error))?;
    if bytes.len() > MANIFEST_BYTES {
        return Err(oversized());
    }
    Ok(Some((dir, bytes)))
}

fn parse_manifest(bytes: &[u8]) -> Result<Manifest> {
    let Object(manifest) = serde_json::from_slice(bytes)
        .map_err(|error| AudioProjectError::caused_by("invalid JSON in audio.json", error))?;
    Ok(manifest)
}

type Samples = BTreeMap<String, Arc<[Frame]>>;

struct MixPlan<'a> {
    distinct: BTreeMap<&'a str, &'a Asset>,
    tracks: Vec<Track>,
    placements: Vec<(&'a Placement, usize, &'a str)>,
}

fn validate_manifest(manifest: &Manifest) -> Result<MixPlan<'_>> {
    if manifest.version != 1 || manifest.sample_rate != SAMPLE_RATE {
        return Err(AudioProjectError::invalid(
            "unsupported audio manifest version or sample rate",
        ));
    }
    let mut assets = BTreeMap::new();
    let mut distinct = BTreeMap::<&str, &Asset>::new();
    let mut wav_bytes = 0;
    for Object(asset) in &manifest.assets {
        check_id("asset", &asset.id)?;
        if assets.insert(asset.id.as_str(), asset).is_some() {
            return Err(AudioProjectError::invalid(format!(
                "duplicate asset ID {:?}",
                asset.id
            )));
        }
        let digest = &asset.prepared_sha256;
        if digest.len() != 64
            || !digest
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(AudioProjectError::invalid(format!(
                "asset {:?}: expected lowercase SHA-256 hex",
                asset.id
            )));
        }
        if !(1..=MAX_WAV_FRAMES).contains(&asset.sample_frames) {
            return Err(AudioProjectError::invalid(format!(
                "asset {:?}: invalid prepared WAV sample-frame count",
                asset.id
            )));
        }
        if let Some(prior) = distinct.insert(digest, asset) {
            if prior.sample_frames != asset.sample_frames {
                return Err(AudioProjectError::invalid(format!(
                    "asset {:?}: conflicting sample-frame counts for digest {digest}",
                    asset.id
                )));
            }
        } else {
            wav_bytes += WAV_HEADER + FRAME_BYTES * asset.sample_frames;
            if wav_bytes > MAX_WAV_BYTES {
                return Err(AudioProjectError::invalid(
                    "aggregate prepared audio exceeds 128 MiB",
                ));
            }
            if distinct.len() > MAX_WAVS {
                return Err(AudioProjectError::invalid(
                    "too many distinct prepared WAVs (maximum 128)",
                ));
            }
        }
    }

    let mut indices = BTreeMap::new();
    let mut tracks = Vec::with_capacity(manifest.tracks.len());
    for Object(row) in &manifest.tracks {
        check_id("track", &row.id)?;
        if indices.insert(row.id.as_str(), tracks.len()).is_some() {
            return Err(AudioProjectError::invalid(format!(
                "duplicate track ID {:?}",
                row.id
            )));
        }
        if !matches!(
            row.kind.as_str(),
            "ambience" | "music" | "effects" | "voice"
        ) {
            return Err(AudioProjectError::invalid(format!(
                "unknown audio track kind {:?}",
                row.kind
            )));
        }
        if !(0.0..=4.0).contains(&row.gain) {
            return Err(AudioProjectError::invalid(format!(
                "track gain for {:?} must be finite and in [0, 4]",
                row.id
            )));
        }
        tracks.push(Track {
            clips: Vec::new(),
            gain: row.gain,
            mute: row.mute,
            solo: row.solo,
        });
    }

    let mut placements = Vec::new();
    let mut intervals = Vec::new();
    let mut clip_frames = 0;
    let any_solo = tracks.iter().any(|track| track.solo);
    for (kind, rows) in [("clip", &manifest.clips), ("binding", &manifest.bindings)] {
        let mut ids = BTreeSet::new();
        for Object(row) in rows {
            check_id(kind, &row.id)?;
            let invalid =
                |message| AudioProjectError::invalid(format!("{kind} {:?}: {message}", row.id));
            if !ids.insert(&row.id) {
                return Err(AudioProjectError::invalid(format!(
                    "duplicate {kind} ID {:?}",
                    row.id
                )));
            }
            match (&row.motion_id, &row.event_id, kind) {
                (Some(motion), Some(event), "binding") => {
                    check_id("motion", motion)?;
                    check_id("event", event)?;
                }
                (None, None, "clip") => (),
                (_, _, "clip") => return Err(invalid("clip cannot have motion or event IDs")),
                _ => return Err(invalid("binding requires motion and event IDs")),
            }
            let &index = indices.get(row.track_id.as_str()).ok_or_else(|| {
                AudioProjectError::invalid(format!(
                    "{kind} {:?}: unknown audio track {:?}",
                    row.id, row.track_id
                ))
            })?;
            let asset = assets.get(row.asset_id.as_str()).ok_or_else(|| {
                AudioProjectError::invalid(format!(
                    "{kind} {:?}: unknown audio asset {:?}",
                    row.id, row.asset_id
                ))
            })?;
            if row.source_start >= row.source_end || row.source_end > asset.sample_frames {
                return Err(invalid(
                    "source range must be nonempty and within the asset",
                ));
            }
            let len = row.source_end - row.source_start;
            if row.fade_in > len || row.fade_out > len - row.fade_in {
                return Err(invalid("fades must fit within the source range"));
            }
            let end = row
                .start
                .checked_add(len)
                .ok_or_else(|| invalid("position is out of range"))?;
            clip_frames += len;
            if clip_frames > MAX_CLIP_FRAMES {
                return Err(AudioProjectError::invalid(
                    "audio project exceeds the clip-frame budget",
                ));
            }
            let track = &tracks[index];
            if !track.mute && (!any_solo || track.solo) && track.gain != 0.0 {
                intervals.push((row.start, end));
            }
            placements.push((row, index, asset.prepared_sha256.as_str()));
        }
    }
    check_block_visits(&mut intervals)?;
    Ok(MixPlan {
        distinct,
        tracks,
        placements,
    })
}

fn load_samples(dir: &Path, distinct: &BTreeMap<&str, &Asset>) -> Result<Samples> {
    let media = dir.join("audio-assets");
    if !distinct.is_empty() {
        require_dir(&media, "audio-assets directory")?;
    }
    let mut samples = BTreeMap::new();
    for (&digest, asset) in distinct {
        samples.insert(digest.to_owned(), load_wav(&media, asset)?);
    }
    Ok(samples)
}

impl MixPlan<'_> {
    fn build_mixer(self, samples: &Samples) -> Result<Mixer> {
        self.build_input(samples).map(Mixer::from_input)
    }

    fn build_input(mut self, samples: &Samples) -> Result<MixInput> {
        for (row, index, digest) in self.placements {
            // Validated against the bounded decoded asset length above.
            self.tracks[index].clips.push(Clip {
                samples: Arc::clone(&samples[digest]),
                source: row.source_start as usize..row.source_end as usize,
                start: row.start,
                fade_in: row.fade_in as usize,
                fade_out: row.fade_out as usize,
            });
        }
        MixInput::new(self.tracks)
            .map_err(|error| AudioProjectError::caused_by("invalid project mix", error))
    }
}

fn check_id(kind: &str, id: &str) -> Result<()> {
    if !(1..=64).contains(&id.len())
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(AudioProjectError::invalid(format!(
            "invalid {kind} ID {id:?}; expected [A-Za-z0-9_-]{{1,64}}"
        )));
    }
    Ok(())
}

fn check_block_visits(intervals: &mut [(u64, u64)]) -> Result<()> {
    // The mixer scans each connected component in 1024-frame blocks. Each
    // block can inspect every clip in that component, even if already ended.
    // Bound this overhead separately from the number of frames that are summed.
    intervals.sort_unstable();
    let mut remaining = &*intervals;
    let mut visits = 0;
    while let Some(&(start, mut end)) = remaining.first() {
        let mut count = 1;
        while let Some(&(next_start, next_end)) = remaining.get(count) {
            if next_start > end {
                break;
            }
            end = end.max(next_end);
            count += 1;
        }
        visits += (end - start).div_ceil(1024) * count as u64;
        if visits > MAX_BLOCK_VISITS {
            return Err(AudioProjectError::invalid(
                "audio project exceeds the mixer block-visit budget",
            ));
        }
        remaining = &remaining[count..];
    }
    Ok(())
}

fn require_dir(path: &Path, subject: &str) -> Result<()> {
    let msg = || format!("expected real {subject}: {}", path.display());
    if !path
        .symlink_metadata()
        .map_err(|error| AudioProjectError::caused_by(msg(), error))?
        .is_dir()
    {
        return Err(AudioProjectError::invalid(msg()));
    }
    Ok(())
}

fn load_wav(media: &Path, asset: &Asset) -> Result<Arc<[Frame]>> {
    let path = media.join(format!("{}.wav", asset.prepared_sha256));
    let invalid =
        |message| AudioProjectError::invalid(format!("prepared audio '{}': {message}", asset.id));
    let cant_open = |error| {
        AudioProjectError::caused_by(
            format!(
                "cannot open prepared audio '{}' at {}",
                asset.id,
                path.display()
            ),
            error,
        )
    };
    let metadata = path.symlink_metadata().map_err(cant_open)?;
    if !metadata.is_file() {
        return Err(invalid("expected regular prepared audio file"));
    }
    let data_len = FRAME_BYTES * asset.sample_frames;
    let size = WAV_HEADER + data_len;
    if metadata.len() != size {
        return Err(invalid("invalid prepared WAV length"));
    }
    let mut bytes = Vec::with_capacity(size as usize + 1);
    File::open(&path)
        .map_err(cant_open)?
        .take(size + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| {
            AudioProjectError::caused_by(
                format!("cannot read prepared audio '{}'", asset.id),
                error,
            )
        })?;
    if bytes.len() != size as usize {
        return Err(invalid("invalid prepared WAV length"));
    }
    let mut header =
        *b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\0\0\0\0\0\0\0\0\x04\0\x10\0data\0\0\0\0";
    header[4..8].copy_from_slice(&(data_len as u32 + 36).to_le_bytes());
    header[24..28].copy_from_slice(&SAMPLE_RATE.to_le_bytes());
    header[28..32].copy_from_slice(&(SAMPLE_RATE * FRAME_BYTES as u32).to_le_bytes());
    header[40..44].copy_from_slice(&(data_len as u32).to_le_bytes());
    if bytes[..header.len()] != header {
        return Err(invalid("invalid prepared WAV header"));
    }
    if !matches_sha256(&bytes, &asset.prepared_sha256).map_err(|error| {
        AudioProjectError::caused_by(
            format!(
                "cannot verify SHA-256 for prepared audio '{}' using {SHA256_PROVIDER}",
                asset.id
            ),
            error,
        )
    })? {
        return Err(invalid("SHA-256 mismatch"));
    }
    let frames: Vec<_> = bytes[header.len()..]
        .chunks_exact(4)
        .map(|pcm| {
            [
                i16::from_le_bytes([pcm[0], pcm[1]]),
                i16::from_le_bytes([pcm[2], pcm[3]]),
            ]
        })
        .collect();
    drop(bytes);
    Ok(frames.into())
}

#[cfg(not(target_os = "macos"))]
fn matches_sha256(bytes: &[u8], digest: &str) -> io::Result<bool> {
    // Pass exactly the bytes to be decoded, not the path (which could now
    // name a different file). The installed tool emits one short line on EOF.
    let mut child = Command::new("/usr/bin/shasum")
        .args(["-a", "256"])
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let written = child.stdin.take().expect("piped stdin").write_all(bytes);
    let result = child.wait_with_output()?;
    written?;
    if !result.status.success() {
        return Err(io::Error::other(format!(
            "shasum exited with {}",
            result.status
        )));
    }
    Ok(result.stdout == format!("{digest}  -\n").as_bytes())
}
