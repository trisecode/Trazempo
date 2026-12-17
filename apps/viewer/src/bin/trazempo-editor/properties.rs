//! Local values derived from the same channels and time grid as graph sampling.
use trazempo_pose::{
    graph::{Graph, NodeMotion},
    timeline::Channel,
};
use trazempo_viewer::RenderResult;

pub use trazempo_pose::graph::AdjustmentProperty as Property;

pub const PROPERTIES: [Property; 5] = [
    Property::X,
    Property::Y,
    Property::Rotation,
    Property::Scale,
    Property::Opacity,
];

pub fn property_name(p: Property) -> &'static str {
    match p {
        Property::X => "X",
        Property::Y => "Y",
        Property::Rotation => "Rotation",
        Property::Scale => "Scale",
        Property::Opacity => "Opacity",
    }
}

pub(super) fn value_at(graph: &Graph, id: &str, progress: f64, property: Property) -> f64 {
    let value = generated(graph, id, progress, property)
        + sample(graph.edit_motion(id), property, progress, 0.);
    match property {
        Property::Scale => value.max(0.),
        Property::Opacity => value.clamp(0., 1.),
        _ => value,
    }
}

pub(super) fn with_value(
    graph: &Graph,
    id: &str,
    seconds: f64,
    property: Property,
    value: f64,
) -> RenderResult<Option<Graph>> {
    let name = property_name(property);
    if !value.is_finite() {
        return Err(format!("{name} must be a finite number.").into());
    }
    let (min, max) = match property {
        Property::X | Property::Y => (-10000., 10000.),
        Property::Rotation => (-3600., 3600.),
        Property::Scale => (0., 10000.),
        Property::Opacity => (0., 1.),
    };
    if !(min..=max).contains(&value) {
        return Err(format!("{name} must be between {min} and {max}.").into());
    }
    let progress = seconds / graph.duration();
    let delta = value - generated(graph, id, progress, property);
    if graph
        .edit_motion(id)
        .and_then(|motion| track(motion, property))
        .is_some_and(|channel| {
            channel
                .keys()
                .iter()
                .any(|key| key.0 == progress && key.1 == delta)
        })
    {
        return Ok(None);
    }
    Ok(Some(
        graph.with_adjustment_key(id, property, progress, delta)?,
    ))
}

fn generated(graph: &Graph, id: &str, progress: f64, property: Property) -> f64 {
    let default = match property {
        Property::Scale | Property::Opacity => 1.,
        _ => 0.,
    };
    sample(
        graph.node(id).and_then(|node| node.motion()),
        property,
        progress,
        default,
    )
}

pub(super) fn track(motion: &NodeMotion, property: Property) -> Option<&Channel<f64>> {
    match property {
        Property::X => &motion.x,
        Property::Y => &motion.y,
        Property::Rotation => &motion.rotation,
        Property::Scale => &motion.scale,
        Property::Opacity => &motion.opacity,
    }
    .as_ref()
}

fn sample(motion: Option<&NodeMotion>, property: Property, progress: f64, default: f64) -> f64 {
    motion
        .and_then(|m| track(m, property))
        .map_or(default, |channel| channel.sample(progress))
}
