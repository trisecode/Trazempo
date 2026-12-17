use crate::{
    Action, Adjustment, Joint, Point, Rig, Track,
    motion::{CharacterFrame, Motion},
    timeline::Curve,
};
use serde::de::{
    DeserializeOwned, IntoDeserializer, MapAccess, Visitor, value::MapAccessDeserializer,
};
use serde::{Deserialize, Deserializer, Serialize};
use std::error::Error;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::marker::PhantomData;
use std::path::Path;

const SCENE: &str = "scene.json";
const EDITS: &str = "edits.json";
const MAX_FILE_BYTES: usize = 1024 * 1024;
const MAX_KEYS: usize = 256;
const MAX_EDITS: usize = 32;

#[derive(Debug)]
pub struct ProjectError {
    message: String,
    source: Option<Box<dyn Error + Send + Sync>>,
}

impl ProjectError {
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

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for ProjectError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source.as_deref().map(|error| error as &dyn Error)
    }
}

/// A validated, owned scene and its independently stored adjustments.
/// The evaluator views borrow this data rather than requiring static storage.
pub struct Project {
    scene: Scene,
    edits: Vec<Edit>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Scene {
    character: String,
    action: String,
    pivots: [Point; 3],
    duration: f64,
    rotation: [Vec<(f64, f64)>; 3],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    motion: Option<Motion>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct JointEdit {
    character: String,
    action: String,
    #[serde(deserialize_with = "deserialize_joint_name")]
    joint: Joint,
    rotation: Vec<(f64, f64)>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Property {
    X,
    Y,
    Rotation,
    Scale,
    Opacity,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct BodyEdit {
    character: String,
    action: String,
    property: Property,
    delta: Vec<(f64, f64)>,
}

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum Edit {
    Joint(JointEdit),
    Body(BodyEdit),
}

fn deserialize_joint_name<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Joint, D::Error> {
    let name = String::deserialize(deserializer)?;
    Joint::deserialize(name.into_deserializer())
}

/// Require a named JSON object while retaining the struct's duplicate and
/// unknown field checks on the original stream.
struct JsonObject<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for JsonObject<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ObjectVisitor<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for ObjectVisitor<T> {
            type Value = JsonObject<T>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a JSON object")
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(JsonObject)
            }
        }

        deserializer.deserialize_map(ObjectVisitor(PhantomData))
    }
}

impl Project {
    /// Copy authored data into a project, with `duration` in seconds.
    pub fn new(
        rig: &Rig<'_>,
        action: &Action<'_>,
        duration: f64,
        adjustments: &[Adjustment<'_>],
    ) -> Result<Self, ProjectError> {
        let scene = Scene {
            character: rig.character.into(),
            action: action.id.into(),
            pivots: rig.pivots,
            duration,
            rotation: action.rotation.map(<[_]>::to_vec),
            motion: None,
        };
        let edits = adjustments
            .iter()
            .map(|edit| {
                Edit::Joint(JointEdit {
                    character: edit.character.into(),
                    action: edit.action.into(),
                    joint: edit.joint,
                    rotation: edit.rotation.to_vec(),
                })
            })
            .collect();
        Self::validated(scene, edits)
    }

    /// Read `scene.json` and optional `edits.json` without modifying either.
    pub fn load(dir: &Path) -> Result<Self, ProjectError> {
        let scene = match read_json(dir, SCENE)? {
            Some(JsonObject(scene)) => scene,
            None => return Err(ProjectError::invalid("missing scene.json")),
        };
        let edits = read_json::<Vec<JsonObject<Edit>>>(dir, EDITS)?
            .unwrap_or_default()
            .into_iter()
            .map(|JsonObject(edit)| edit)
            .collect();
        Self::validated(scene, edits)
    }

    /// Write the scene and edits to a new directory, never overwriting files.
    pub fn save(&self, dir: &Path) -> Result<(), ProjectError> {
        let scene = encode_json(SCENE, &self.scene)?;
        let edits = encode_json(EDITS, &self.edits)?;
        fs::create_dir(dir).map_err(|error| {
            let message = if error.kind() == io::ErrorKind::AlreadyExists {
                "save directory already exists"
            } else {
                "cannot create save directory"
            };
            ProjectError::caused_by(message, error)
        })?;
        for (name, bytes) in [(SCENE, scene), (EDITS, edits)] {
            File::create_new(dir.join(name))
                .and_then(|mut file| file.write_all(&bytes))
                .map_err(|error| ProjectError::caused_by(format!("cannot write {name}"), error))?;
        }
        Ok(())
    }

    pub fn duration(&self) -> f64 {
        self.scene.duration
    }

    pub fn rig(&self) -> Rig<'_> {
        Rig {
            character: &self.scene.character,
            pivots: self.scene.pivots,
        }
    }

    pub fn action(&self) -> Action<'_> {
        Action {
            id: &self.scene.action,
            rotation: self.scene.rotation.each_ref().map(Vec::as_slice),
        }
    }

    pub fn adjustments(&self) -> Vec<Adjustment<'_>> {
        self.edits
            .iter()
            .filter_map(|edit| match edit {
                Edit::Joint(j) => Some(j),
                Edit::Body(_) => None,
            })
            .map(|edit| Adjustment {
                character: &edit.character,
                action: &edit.action,
                joint: edit.joint,
                rotation: &edit.rotation,
            })
            .collect()
    }

    /// Rebuild a new version with the editor's joint history, preserving body tracks.
    pub fn with_adjustments(&self, adjustments: &[Adjustment<'_>]) -> Result<Self, ProjectError> {
        let mut copy = Self::new(&self.rig(), &self.action(), self.duration(), adjustments)?;
        copy.scene.motion = self.scene.motion.clone();
        copy.edits.extend(self.edits.iter().filter_map(|e| match e {
            Edit::Body(b) => Some(Edit::Body(b.clone())),
            _ => None,
        }));
        Self::validated(copy.scene, copy.edits)
    }
    pub fn has_motion(&self) -> bool {
        self.scene.motion.is_some() || self.edits.iter().any(|e| matches!(e, Edit::Body(_)))
    }
    pub fn sample(&self, seconds: f64) -> CharacterFrame {
        self.sample_with(seconds, &self.adjustments(), true)
    }
    pub fn sample_with(
        &self,
        seconds: f64,
        edits: &[Adjustment<'_>],
        body_edits: bool,
    ) -> CharacterFrame {
        let base = Motion::default();
        let mut frame = self.scene.motion.as_ref().unwrap_or(&base).evaluate(
            &self.rig(),
            &self.action(),
            seconds,
            self.duration(),
            edits,
        );
        if body_edits {
            let t = (seconds / self.duration()).clamp(0., 1.);
            for edit in &self.edits {
                let Edit::Body(e) = edit else { continue };
                if e.character != self.scene.character || e.action != self.scene.action {
                    continue;
                }
                let delta = crate::pose::interpolate(&e.delta, t);
                match e.property {
                    Property::X => frame.translation.0 += delta,
                    Property::Y => frame.translation.1 += delta,
                    Property::Rotation => frame.degrees += delta,
                    Property::Scale => frame.scale += delta,
                    Property::Opacity => frame.opacity += delta,
                }
            }
            frame.opacity = frame.opacity.clamp(0., 1.);
            frame.scale = frame.scale.max(0.);
        }
        frame
    }

    fn validated(scene: Scene, edits: Vec<Edit>) -> Result<Self, ProjectError> {
        if !(0.001..=3600.0).contains(&scene.duration) {
            return Err(ProjectError::invalid(
                "duration must be in [0.001, 3600] seconds",
            ));
        }
        if !valid_id(&scene.character) || !valid_id(&scene.action) {
            return Err(ProjectError::invalid("invalid scene identity"));
        }
        if scene
            .pivots
            .iter()
            .any(|&Point(x, y)| !in_range(x, 10000.0) || !in_range(y, 10000.0))
        {
            return Err(ProjectError::invalid(
                "pivot coordinates must be within ±10000",
            ));
        }
        for track in &scene.rotation {
            validate_track(track, "scene", 3600.)?;
        }
        if edits.len() > MAX_EDITS {
            return Err(ProjectError::invalid(format!(
                "at most {MAX_EDITS} edits are allowed"
            )));
        }
        if let Some(m) = &scene.motion {
            for (track, range) in [
                (&m.x, -10000.0..=10000.),
                (&m.y, -10000.0..=10000.),
                (&m.rotation, -3600.0..=3600.),
                (&m.scale, 0.0..=10000.),
                (&m.opacity, 0.0..=1.),
                (&m.shoulder, -3600.0..=3600.),
                (&m.elbow, -3600.0..=3600.),
                (&m.wrist, -3600.0..=3600.),
            ] {
                let Some(ch) = track else { continue };
                let invalid=ch.keys().iter().any(|k| {
                    !range.contains(&k.1) || matches!(k.2,Curve::Bezier([_,a,_,b]) if !in_range(a,10.) || !in_range(b,10.))
                });
                if ch.keys().len() > MAX_KEYS || invalid {
                    return Err(ProjectError::invalid("motion keys exceed supported limits"));
                }
            }
        }
        for edit in &edits {
            let (character, action, track) = match edit {
                Edit::Joint(e) => (&e.character, &e.action, &e.rotation),
                Edit::Body(e) => (&e.character, &e.action, &e.delta),
            };
            if !valid_id(character) || !valid_id(action) {
                return Err(ProjectError::invalid("invalid edit identity"));
            }
            let limit = match edit {
                Edit::Joint(_) => 3600.,
                Edit::Body(e) => match e.property {
                    Property::Rotation => 3600.,
                    Property::Opacity => 1.,
                    _ => 10000.,
                },
            };
            validate_track(track, "edit", limit)?;
        }
        Ok(Self { scene, edits })
    }
}

fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn in_range(value: f64, magnitude: f64) -> bool {
    (-magnitude..=magnitude).contains(&value)
}

fn validate_track(track: Track<'_>, kind: &str, limit: f64) -> Result<(), ProjectError> {
    if track.len() > MAX_KEYS {
        return Err(ProjectError::invalid(format!(
            "at most {MAX_KEYS} keys per track are allowed"
        )));
    }
    let mut last = -1.0;
    for &(time, angle) in track {
        if !(0.0..=1.0).contains(&time) || time <= last {
            return Err(ProjectError::invalid(format!(
                "{kind} key times must be strictly increasing in [0, 1]"
            )));
        }
        if !in_range(angle, limit) {
            if limit != 3600. {
                return Err(ProjectError::invalid(format!(
                    "edit delta must be within ±{limit}"
                )));
            }
            return Err(ProjectError::invalid(format!(
                "{kind} angles must be within ±3600 degrees"
            )));
        }
        last = time;
    }
    Ok(())
}

fn read_json<T: DeserializeOwned>(dir: &Path, name: &str) -> Result<Option<T>, ProjectError> {
    let file = match File::open(dir.join(name)) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(ProjectError::caused_by(
                format!("cannot read {name}"),
                error,
            ));
        }
    };
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| ProjectError::caused_by(format!("cannot read {name}"), error))?;
    check_size(name, bytes.len())?;
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|error| ProjectError::caused_by(format!("invalid JSON in {name}"), error))
}

fn encode_json(name: &str, data: &impl Serialize) -> Result<Vec<u8>, ProjectError> {
    let mut bytes = serde_json::to_vec_pretty(data)
        .map_err(|error| ProjectError::caused_by(format!("cannot encode {name}"), error))?;
    bytes.push(b'\n');
    check_size(name, bytes.len())?;
    Ok(bytes)
}

fn check_size(name: &str, len: usize) -> Result<(), ProjectError> {
    if len > MAX_FILE_BYTES {
        return Err(ProjectError::invalid(format!("{name} exceeds 1 MiB")));
    }
    Ok(())
}
