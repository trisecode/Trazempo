use trazempo_pose::timeline::{Channel, Curve, Key};

#[test]
fn scalar_holds_until_exact_key_then_interpolates_in_any_order() {
    let track = Channel::new(vec![
        Key(0., 0., Curve::Hold),
        Key(0.5, 180., Curve::Linear),
        Key(1., 360., Curve::Linear),
    ])
    .unwrap();
    for (t, value) in [
        (2., 360.),
        (0.75, 270.),
        (0.499, 0.),
        (0.5, 180.),
        (-1., 0.),
    ] {
        assert_eq!(track.sample(t), value);
    }
}

#[test]
fn vector_components_share_timing() {
    let track = Channel::new(vec![
        Key(0., [0., 10.], Curve::Linear),
        Key(1., [20., -10.], Curve::Hold),
    ])
    .unwrap();
    assert_eq!(track.sample(0.25), [5., 5.]);
}
