//! Sequence v1 manifests referencing existing native graph projects.

mod audio;
mod clock;
mod continuity;
#[cfg(any(
    target_os = "macos",
    all(target_os = "linux", target_env = "gnu", any(target_arch = "x86_64", target_arch = "aarch64"))
))]
mod copy;
#[cfg(not(any(
    target_os = "macos",
    all(target_os = "linux", target_env = "gnu", any(target_arch = "x86_64", target_arch = "aarch64"))
)))]
mod copy {
    use super::{Path, PathBuf, Sequence, SequenceError};

    pub(super) fn save(_: &Path, _: &Sequence) -> Result<PathBuf, SequenceError> {
        Err(SequenceError::Invalid(
            "exclusive sequence Save Copy is not supported on this platform".into(),
        ))
    }
}
mod edit;
mod transition;
pub use audio::{AudioOwnership, SequenceMix};
pub use clock::{Composition, Exposure, SequenceClock};
pub use continuity::{
    AnchorBinding, CheckScope, ContactBinding, ContactKind, ContactPair, ContinuityCheck,
    ContinuityError, CutBindings, CutContinuity, CutSide, PointBinding, WorldFrame,
};
pub use edit::SequenceEditor;
pub use transition::{Blend, RgbaError, Transition, TransitionKind};

use crate::{
    audio_project::AudioProjectError,
    graph::{Canvas, Graph, GraphError},
};
use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, Visitor, value::MapAccessDeserializer},
};
use std::{
    collections::HashSet,
    error::Error,
    fmt,
    fs::{self, File},
    io::{self, Read},
    marker::PhantomData,
    path::{Path, PathBuf},
};

const MANIFEST: &str = "sequence.json";
const MAX_BYTES: usize = 1024 * 1024;
const MAX_SHOTS: usize = 4096;
const VERSION: u32 = 1;

#[derive(Debug)]
pub enum SequenceError {
    Read { path: PathBuf, source: io::Error },
    Json(serde_json::Error),
    Invalid(String),
    Graph {
        project: PathBuf,
        source: GraphError,
    },
    Audio {
        project: PathBuf,
        source: AudioProjectError,
    },
}

impl fmt::Display for SequenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, source } => write!(f, "cannot read {}: {source}", path.display()),
            Self::Json(source) => write!(f, "invalid JSON in {MANIFEST}: {source}"),
            Self::Invalid(message) => f.write_str(message),
            Self::Graph { project, source } => {
                write!(
                    f,
                    "cannot load graph project {}: {source}",
                    project.display()
                )
            }
            Self::Audio { project, source } => {
                write!(f, "cannot load audio in {}: {source}", project.display())
            }
        }
    }
}

impl Error for SequenceError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read { source, .. } => Some(source),
            Self::Json(source) => Some(source),
            Self::Graph { source, .. } => Some(source),
            Self::Audio { source, .. } => Some(source),
            Self::Invalid(_) => None,
        }
    }
}

/// Validated sequence metadata. Source graphs are not retained.
#[derive(Clone, Debug)]
pub struct Sequence {
    canvas: Canvas,
    fps: u32,
    shots: Vec<Shot>,
}

/// One shot from a source project, with a half-open local frame range.
#[derive(Clone, Debug)]
pub struct Shot {
    id: String,
    project_dir: PathBuf,
    source_frames: u32,
    in_frame: u32,
    out_frame: u32,
    transition: Option<Transition>,
}

impl Sequence {
    /// Read `sequence.json` and validate each referenced v3 graph, without
    /// modifying the manifest or any source project. A local frame exists only
    /// if its sample time, `frame / fps`, is strictly before the source duration.
    ///
    /// A non-first shot may declare `"transition": {"kind": "dissolve", "frames": 5}`
    /// (or `"kind": "fade_black"`). This overlaps the preceding shot by that
    /// many frames. Omit the field for a hard cut; `null` is not valid. Both
    /// kinds need at least three frames, and `fade_black` needs an odd count.
    /// The total of both overlaps on a shot cannot exceed its trimmed length.
    pub fn open(root: &Path) -> Result<Self, SequenceError> {
        Self::open_resolved(&resolve_root(root)?)
    }

    fn open_resolved(root: &Path) -> Result<Self, SequenceError> {
        let path = root.join(MANIFEST);
        require_file(&path, false)?;
        let mut bytes = Vec::new();
        File::open(&path)
            .and_then(|file| file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes))
            .map_err(|err| read_error(&path, err))?;
        if bytes.len() > MAX_BYTES {
            return Err(SequenceError::Invalid(format!("{MANIFEST} exceeds 1 MiB")));
        }
        let Object(Manifest {
            version,
            canvas: Object(canvas),
            fps,
            shots,
        }) = serde_json::from_slice(&bytes).map_err(SequenceError::Json)?;
        if version != VERSION {
            return Err(SequenceError::Invalid(format!(
                "unsupported sequence version {version} (expected {VERSION})"
            )));
        }
        if !(1..=MAX_SHOTS).contains(&shots.len()) {
            return Err(SequenceError::Invalid(format!(
                "sequence must contain 1..={MAX_SHOTS} shots"
            )));
        }

        let mut ids = HashSet::with_capacity(shots.len());
        let mut sequence = Self {
            canvas,
            fps,
            shots: Vec::with_capacity(shots.len()),
        };
        for Object(shot) in &shots {
            let id = &shot.id;
            if !(1..=64).contains(&id.len())
                || !id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            {
                return Err(SequenceError::Invalid(format!("invalid shot ID {id:?}")));
            }
            if !ids.insert(id) {
                return Err(SequenceError::Invalid(format!("duplicate shot ID {id:?}")));
            }
            validate_transition(id, sequence.shots.is_empty(), shot.transition)?;
            let (project_dir, source_frames) =
                sequence.validate_source(root, id, &shot.project, (shot.in_frame, shot.out_frame))?;
            sequence.shots.push(Shot {
                id: id.clone(),
                project_dir,
                source_frames,
                in_frame: shot.in_frame,
                out_frame: shot.out_frame,
                transition: shot.transition,
            });
        }
        sequence.validate_overlaps()?;
        Ok(sequence)
    }

    fn validate_source(
        &self,
        root: &Path,
        id: &str,
        project: &str,
        trim: (u32, u32),
    ) -> Result<(PathBuf, u32), SequenceError> {
        let project_dir = resolve_project(root, id, project)?;
        let graph = Graph::load(&project_dir).map_err(|source| SequenceError::Graph {
            project: project_dir.clone(),
            source,
        })?;
        if graph.canvas() != self.canvas {
            return Err(SequenceError::Invalid(format!("shot {id:?}: canvas mismatch")));
        }
        if graph.fps() != self.fps {
            return Err(SequenceError::Invalid(format!("shot {id:?}: fps mismatch")));
        }
        let source_frames = source_frame_count(&graph);
        validate_trim(id, trim.0, trim.1, source_frames)?;
        Ok((project_dir, source_frames))
    }

    fn validate_overlaps(&self) -> Result<(), SequenceError> {
        for (index, shot) in self.shots.iter().enumerate() {
            let incoming = shot.overlap_frames();
            let outgoing = self.shots.get(index + 1).map_or(0, Shot::overlap_frames);
            let length = shot.trimmed_frames();
            if u64::from(incoming) + u64::from(outgoing) > u64::from(length) {
                return Err(SequenceError::Invalid(format!(
                    "shot {:?}: transition overlaps ({incoming} incoming + {outgoing} outgoing) exceed {length} trimmed frames",
                    shot.id
                )));
            }
        }
        Ok(())
    }

    pub fn canvas(&self) -> Canvas {
        self.canvas
    }

    pub fn fps(&self) -> u32 {
        self.fps
    }

    /// Shots in manifest order.
    pub fn shots(&self) -> &[Shot] {
        &self.shots
    }
}

impl Shot {
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Absolute path to the source graph project directory as resolved on open.
    pub fn project_dir(&self) -> &Path {
        &self.project_dir
    }

    pub fn in_frame(&self) -> u32 {
        self.in_frame
    }

    pub fn out_frame(&self) -> u32 {
        self.out_frame
    }

    /// The incoming overlap, or `None` for a hard cut (or the first shot).
    pub fn transition(&self) -> Option<Transition> {
        self.transition
    }

    fn trimmed_frames(&self) -> u32 {
        self.out_frame - self.in_frame
    }

    fn overlap_frames(&self) -> u32 {
        self.transition.map_or(0, |transition| transition.frames)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u32,
    canvas: Object<Canvas>,
    fps: u32,
    shots: Vec<Object<ShotRecord>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShotRecord {
    id: String,
    project: String,
    in_frame: u32,
    out_frame: u32,
    #[serde(default, deserialize_with = "deserialize_transition")]
    transition: Option<Transition>,
}

// Only a missing field defaults to None. A present value must be an object.
fn deserialize_transition<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Transition>, D::Error> {
    Object::deserialize(deserializer).map(|Object(transition)| Some(transition))
}

// Struct derives also accept arrays. Require a map without buffering its fields,
// so the derived duplicate- and unknown-field checks see the original stream.
struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ObjectVisitor<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for ObjectVisitor<T> {
            type Value = Object<T>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a JSON object")
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Object)
            }
        }

        deserializer.deserialize_map(ObjectVisitor(PhantomData))
    }
}

fn validate_transition(
    id: &str,
    first: bool,
    transition: Option<Transition>,
) -> Result<(), SequenceError> {
    if let Some(transition) = transition {
        let reason = if first {
            Some("first shot cannot have an incoming transition")
        } else if transition.frames < 3 {
            Some("transition requires at least 3 frames")
        } else if transition.kind == TransitionKind::FadeBlack && transition.frames % 2 == 0 {
            Some("fade_black transition requires an odd frame count")
        } else {
            None
        };
        if let Some(reason) = reason {
            return Err(SequenceError::Invalid(format!("shot {id:?}: {reason}")));
        }
    }
    Ok(())
}

fn validate_trim(id: &str, start: u32, end: u32, source_frames: u32) -> Result<(), SequenceError> {
    if start >= end || end > source_frames {
        return Err(SequenceError::Invalid(format!(
            "shot {id:?}: expected 0 <= in_frame < out_frame <= {source_frames}"
        )));
    }
    Ok(())
}

fn source_frame_count(graph: &Graph) -> u32 {
    let fps = f64::from(graph.fps());
    let duration = graph.duration();
    let count = (duration * fps).ceil() as u32;
    // Match the viewer and SDK: multiplication can round across an integer
    // boundary, so check the actual sample grid around the estimated endpoint.
    if f64::from(count - 1) / fps >= duration {
        count - 1
    } else if f64::from(count) / fps < duration {
        count + 1
    } else {
        count
    }
}

fn resolve_root(root: &Path) -> Result<PathBuf, SequenceError> {
    let root: PathBuf = root.components().collect();
    require_dir(&root, "sequence root")?;
    root.canonicalize().map_err(|err| read_error(&root, err))
}

fn resolve_project(root: &Path, id: &str, project: &str) -> Result<PathBuf, SequenceError> {
    let parts = project.split('/');
    if project.contains(['\\', ':'])
        || project.chars().any(char::is_control)
        || parts.clone().any(|part| matches!(part, "" | "." | ".."))
    {
        return Err(SequenceError::Invalid(format!(
            "shot {id:?}: invalid project path {project:?}"
        )));
    }
    let mut path = root.to_path_buf();
    for part in parts {
        path.push(part);
        require_dir(&path, "project directory")?;
    }
    require_file(&path.join("graph.json"), false)?;
    // Graph::load also opens this optional sidecar; it must not redirect reads.
    require_file(&path.join("graph-edits.json"), true)?;
    Ok(path)
}

fn read_error(path: &Path, source: io::Error) -> SequenceError {
    SequenceError::Read {
        path: path.to_owned(),
        source,
    }
}

fn require_dir(path: &Path, subject: &str) -> Result<(), SequenceError> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => Ok(()),
        Ok(_) => Err(SequenceError::Invalid(format!(
            "expected real {subject}: {}",
            path.display()
        ))),
        Err(err) => Err(SequenceError::Invalid(format!(
            "cannot access {subject} {}: {err}",
            path.display()
        ))),
    }
}

fn require_file(path: &Path, optional: bool) -> Result<(), SequenceError> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => Ok(()),
        Ok(_) => Err(SequenceError::Invalid(format!(
            "expected regular file: {}",
            path.display()
        ))),
        Err(err) if optional && err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(read_error(path, err)),
    }
}
