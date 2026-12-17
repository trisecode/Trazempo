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

#[test]
fn easings_and_cubic_solve_time_before_value() {
    for (curve, t, expected) in [
        (Curve::EaseIn, 0.5, 0.25),
        (Curve::EaseOut, 0.5, 0.75),
        (Curve::EaseInOut, 0.25, 0.15625),
        (Curve::Bezier([0., 0., 0., 1.]), 0.125, 0.5),
    ] {
        let ch = Channel::new(vec![Key(0., 0., curve), Key(1., 1., Curve::Linear)]).unwrap();
        assert_eq!(ch.sample(0.), 0.);
        assert!((ch.sample(t) - expected).abs() < 1e-10);
        assert_eq!(ch.sample(1.), 1.);
    }
}
#[test]
fn rejects_invalid_time_handles() {
    for handles in [[-1., 0., 0., 1.], [0., 0., 2., 1.], [0., 0., f64::NAN, 1.]] {
        assert!(
            Channel::new(vec![
                Key(0., 0., Curve::Bezier(handles)),
                Key(1., 1., Curve::Linear)
            ])
            .is_err()
        );
    }
}
