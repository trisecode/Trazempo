use super::Exposure;
use serde::Deserialize;
use std::{error::Error, fmt};

/// The visual treatment of an incoming shot's overlap with its predecessor.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(try_from = "String")]
pub enum TransitionKind {
    Dissolve,
    FadeBlack,
}

impl TryFrom<String> for TransitionKind {
    type Error = String;

    fn try_from(kind: String) -> Result<Self, Self::Error> {
        match kind.as_str() {
            "dissolve" => Ok(Self::Dissolve),
            "fade_black" => Ok(Self::FadeBlack),
            _ => Err(format!("unknown variant `{kind}`, expected `dissolve` or `fade_black`")),
        }
    }
}

/// An incoming manifest transition. Both endpoints are included in `frames`.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Transition {
    pub kind: TransitionKind,
    pub frames: u32,
}

/// Both source exposures and the phase of a validated transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blend {
    pub outgoing: Exposure,
    pub incoming: Exposure,
    transition: Transition,
    offset: u32,
}

impl Blend {
    pub(super) fn new(
        outgoing: Exposure,
        incoming: Exposure,
        transition: Transition,
        offset: u32,
    ) -> Self {
        Self {
            outgoing,
            incoming,
            transition,
            offset,
        }
    }

    pub fn transition(&self) -> Transition {
        self.transition
    }

    /// Frame within the overlap, from zero through `transition().frames - 1`.
    pub fn offset(&self) -> u32 {
        self.offset
    }

    /// Composite into `outgoing`, leaving `incoming` untouched. Both pictures
    /// must be tightly packed, premultiplied RGBA8 of the same dimensions.
    /// Each channel, including alpha, is interpolated in byte space and
    /// rounded to the nearest byte (ties up). A fade passes through solid
    /// opaque black; neither kind converts color spaces.
    ///
    /// Returns [RgbaError] without writing if the slices have different
    /// lengths or do not contain whole pixels.
    pub fn mix_rgba(&self, outgoing: &mut [u8], incoming: &[u8]) -> Result<(), RgbaError> {
        if outgoing.len() != incoming.len() || outgoing.len() % 4 != 0 {
            return Err(RgbaError);
        }
        let last = self.transition.frames - 1;
        if self.offset == 0 {
            return Ok(());
        }
        if self.offset == last {
            outgoing.copy_from_slice(incoming);
            return Ok(());
        }

        match self.transition.kind {
            TransitionKind::Dissolve => {
                let mix = interpolate(self.offset, last);
                for (out, &input) in outgoing.iter_mut().zip(incoming) {
                    *out = mix(*out, input);
                }
            }
            TransitionKind::FadeBlack => {
                let midpoint = last / 2;
                let mix = interpolate(self.offset.abs_diff(midpoint), midpoint);
                let from_black = |p: &[u8]| [mix(0, p[0]), mix(0, p[1]), mix(0, p[2]), mix(255, p[3])];
                if self.offset < midpoint {
                    for out in outgoing.chunks_exact_mut(4) {
                        let mixed = from_black(out);
                        out.copy_from_slice(&mixed);
                    }
                } else {
                    for (out, input) in outgoing.chunks_exact_mut(4).zip(incoming.chunks_exact(4)) {
                        out.copy_from_slice(&from_black(input));
                    }
                }
            }
        }
        Ok(())
    }
}

/// The supplied RGBA byte slices differ in size or have a partial pixel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RgbaError;

impl fmt::Display for RgbaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RGBA pictures must have equal byte lengths divisible by 4")
    }
}

impl Error for RgbaError {}

fn interpolate(weight: u32, total: u32) -> impl Fn(u8, u8) -> u8 {
    let (weight, total) = (u64::from(weight), u64::from(total));
    let remaining = total - weight;
    move |a, b| ((u64::from(a) * remaining + u64::from(b) * weight + total / 2) / total) as u8
}
