use super::{animation::present, font, Object};
use crate::Point;
use serde::{Deserialize, Deserializer, Serialize};

const PIXELS: f64 = 10_000.;
const MIN_SIZE: f64 = 0.001;
const MAX_COMMANDS: usize = 256;

/// A vector drawable in node-local pixels, filled before it is stroked.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(try_from = "Object<ShapeFields>")]
pub struct Shape(ShapeFields);

impl Shape {
    pub fn geometry(&self) -> &Geometry {
        &self.0.geometry.0
    }

    /// Straight RGBA8 color, if filled.
    pub fn fill(&self) -> Option<[u8; 4]> {
        self.0.fill
    }

    pub fn stroke(&self) -> Option<&Stroke> {
        self.0.stroke.as_ref().map(|Object(stroke)| stroke)
    }

    pub(super) fn with_path_commands(&self, commands: Vec<PathCommand>) -> Self {
        Self(ShapeFields {
            geometry: Object(Geometry::Path { commands }),
            fill: self.0.fill,
            stroke: self.0.stroke.clone(),
        })
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct ShapeFields {
    geometry: Object<Geometry>,
    #[serde(default, deserialize_with = "present")]
    fill: Option<[u8; 4]>,
    #[serde(default, deserialize_with = "present")]
    stroke: Option<Object<Stroke>>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Geometry {
    Line {
        from: Point,
        to: Point,
    },
    Ellipse {
        origin: Point,
        size: Point,
    },
    Rect {
        origin: Point,
        size: Point,
    },
    Path {
        #[serde(deserialize_with = "path_commands")]
        commands: Vec<PathCommand>,
    },
    Text {
        text: String,
        origin: Point,
        size: f64,
        align: TextAlign,
    },
}

impl Geometry {
    /// For text from a validated graph, return the positioned contours in
    /// node-local pixels. Close each contour and fill using the even-odd rule.
    pub fn text_outlines(&self) -> Option<impl Iterator<Item = impl Iterator<Item = Point>> + '_> {
        match self {
            Self::Text {
                text,
                origin,
                size,
                align,
            } => Some(font::outlines(text, *origin, *size, *align)),
            _ => None,
        }
    }
}

/// Horizontal alignment of the measured text advance around its baseline origin.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Stroke {
    /// Straight RGBA8 color.
    pub color: [u8; 4],
    /// Width in local pixels; caps and joins are round.
    pub width: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum PathCommand {
    MoveTo {
        to: Point,
    },
    LineTo {
        to: Point,
    },
    QuadTo {
        control: Point,
        to: Point,
    },
    CubicTo {
        control1: Point,
        control2: Point,
        to: Point,
    },
    Close {},
}

impl PathCommand {
    /// Decode a node-local path command array, using the graph's path validation.
    pub fn parse_drawing(json: &str) -> Result<Vec<Self>, super::GraphError> {
        use super::GraphError;
        #[derive(Deserialize)]
        #[serde(transparent)]
        struct Commands(#[serde(deserialize_with = "path_commands")] Vec<PathCommand>);

        if json.len() > super::MAX_FILE_BYTES {
            return Err(GraphError::Invalid("Hand drawing exceeds 1 MiB".into()));
        }
        let Commands(commands) = serde_json::from_str(json)
            .map_err(|error| GraphError::Invalid(format!("Invalid hand drawing: {error}")))?;
        validate_path(&commands).map_err(|message| GraphError::Invalid(message.into()))?;
        Ok(commands)
    }

    // Controls in curve order, then the endpoint; Close adds no point.
    pub(super) fn points_mut(&mut self) -> impl Iterator<Item = &mut Point> {
        match self {
            Self::MoveTo { to } | Self::LineTo { to } => [Some(to), None, None],
            Self::QuadTo { control, to } => [Some(control), Some(to), None],
            Self::CubicTo {
                control1,
                control2,
                to,
            } => [Some(control1), Some(control2), Some(to)],
            Self::Close {} => [None, None, None],
        }
        .into_iter()
        .flatten()
    }
}

pub(super) fn path_commands<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<PathCommand>, D::Error> {
    Vec::<Object<PathCommand>>::deserialize(d).map(|commands| {
        commands
            .into_iter()
            .map(|Object(command)| command)
            .collect()
    })
}

impl TryFrom<Object<ShapeFields>> for Shape {
    type Error = &'static str;

    fn try_from(Object(fields): Object<ShapeFields>) -> Result<Self, Self::Error> {
        let shape = Self(fields);
        let fill = shape.fill();
        let stroke = shape.stroke();
        if stroke.is_some_and(|s| !valid_size(s.width)) {
            return Err("stroke width must be in [0.001, 10000]");
        }
        match shape.geometry() {
            Geometry::Line { from, to } => {
                if fill.is_some() || stroke.is_none() {
                    return Err("line requires stroke and forbids fill");
                }
                check_points(&[*from, *to])?;
            }
            _ if fill.is_none() && stroke.is_none() => return Err("shape requires fill or stroke"),
            Geometry::Ellipse { origin, size } | Geometry::Rect { origin, size } => {
                check_points(&[*origin])?;
                if !valid_size(size.0) || !valid_size(size.1) {
                    return Err("shape size must be in [0.001, 10000]");
                }
            }
            Geometry::Path { commands } => validate_path(commands)?,
            Geometry::Text {
                text, origin, size, ..
            } => {
                check_points(&[*origin])?;
                if !valid_size(*size) {
                    return Err("text size must be in [0.001, 10000]");
                }
                font::validate(text)?;
            }
        }
        Ok(shape)
    }
}

fn valid_size(n: f64) -> bool {
    (MIN_SIZE..=PIXELS).contains(&n)
}

fn check_points(points: &[Point]) -> Result<(), &'static str> {
    if points
        .iter()
        .all(|Point(x, y)| x.abs() <= PIXELS && y.abs() <= PIXELS)
    {
        Ok(())
    } else {
        Err("shape coordinates must be within ±10000")
    }
}

pub(super) fn validate_path(commands: &[PathCommand]) -> Result<(), &'static str> {
    if commands.len() > MAX_COMMANDS {
        return Err("shape supports at most 256 path commands");
    }
    let invalid = "each path subpath must start with move_to and contain a segment";
    // None between subpaths; Some(false) after a move without a segment yet.
    let mut subpath = None;
    for command in commands {
        match *command {
            PathCommand::MoveTo { to } if subpath != Some(false) => {
                check_points(&[to])?;
                subpath = Some(false);
            }
            PathCommand::Close {} if subpath == Some(true) => subpath = None,
            _ if subpath.is_none() => return Err(invalid),
            _ => {
                match *command {
                    PathCommand::LineTo { to } => check_points(&[to])?,
                    PathCommand::QuadTo { control, to } => check_points(&[control, to])?,
                    PathCommand::CubicTo {
                        control1,
                        control2,
                        to,
                    } => check_points(&[control1, control2, to])?,
                    _ => return Err(invalid),
                }
                subpath = Some(true);
            }
        }
    }
    if commands.is_empty() || subpath == Some(false) {
        return Err(invalid);
    }
    Ok(())
}
