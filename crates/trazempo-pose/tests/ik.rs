use trazempo_pose::ik::{solve_two_link, ElbowSide, IkError, TwoLinkPose};

const SIDES: [ElbowSide; 2] = [ElbowSide::Clockwise, ElbowSide::Counterclockwise];

fn assert_lengths(pose: TwoLinkPose, lengths: [f64; 2]) {
    for (end, start, expected) in [
        (pose.elbow, pose.shoulder, lengths[0]),
        (pose.wrist, pose.elbow, lengths[1]),
    ] {
        let actual = (end[0] - start[0]).hypot(end[1] - start[1]);
        assert!(
            (actual / expected - 1.).abs() <= 1e-12,
            "expected length {expected}, got {actual} in {pose:?}"
        );
    }
}

#[test]
fn reaches_target_on_either_explicit_side_in_y_down_space() {
    let shoulder = [2., 3.];
    let target = [2., 7.];
    for (side, expected_x) in SIDES.into_iter().zip([-1., 5.]) {
        let pose = solve_two_link(shoulder, target, [5., 3.], side).unwrap();
        assert_eq!(pose.shoulder, shoulder);
        assert_eq!(pose.wrist, target);
        assert!((pose.elbow[0] - expected_x).abs() < 1e-12);
        assert!((pose.elbow[1] - 7.).abs() < 1e-12);
        assert_lengths(pose, [5., 3.]);
    }
}

#[test]
fn extends_without_stretching_at_and_beyond_outer_radius() {
    for target in [[3., 4.], [6., 8.]] {
        for side in SIDES {
            let pose = solve_two_link([0., 0.], target, [3., 2.], side).unwrap();
            for (actual, expected) in [(pose.elbow, [1.8, 2.4]), (pose.wrist, [3., 4.])] {
                assert!((actual[0] - expected[0]).abs() < 1e-12);
                assert!((actual[1] - expected[1]).abs() < 1e-12);
            }
            assert_lengths(pose, [3., 2.]);
        }
    }
}

#[test]
fn folds_without_stretching_at_and_below_inner_radius() {
    for (lengths, elbow_x) in [([5., 2.], 5.), ([2., 5.], -2.)] {
        for target in [[3., 0.], [1., 0.]] {
            for side in SIDES {
                let pose = solve_two_link([0., 0.], target, lengths, side).unwrap();
                assert_eq!(pose.wrist, [3., 0.]);
                assert_eq!(pose.elbow, [elbow_x, 0.]);
                assert_lengths(pose, lengths);
            }
        }
    }
}

#[test]
fn coincident_target_uses_positive_x_as_reference_axis() {
    let shoulder = [10., 20.];
    for (side, elbow_y) in SIDES.into_iter().zip([24., 16.]) {
        for (lengths, elbow, wrist) in [
            ([4., 4.], [10., elbow_y], shoulder),
            ([5., 2.], [15., 20.], [13., 20.]),
            ([2., 5.], [8., 20.], [13., 20.]),
        ] {
            let pose = solve_two_link(shoulder, shoulder, lengths, side).unwrap();
            assert_eq!(pose.shoulder, shoulder);
            assert_eq!(pose.wrist, wrist);
            assert_eq!(pose.elbow, elbow);
            assert_lengths(pose, lengths);
        }
    }
}

#[test]
fn thin_triangles_keep_the_selected_side_without_snapping_to_alignment() {
    for (side, sign) in SIDES.into_iter().zip([1., -1.]) {
        for (lengths, x) in [
            ([5., 3.], 2.0_f64.next_up()),
            ([5., 3.], 8.0_f64.next_down()),
            ([1., 1.], 1e-200),
            ([1e-30, 1.], 1.),
            ([1., 1e-30], 1.),
        ] {
            let target = [x, 0.];
            let pose = solve_two_link([0., 0.], target, lengths, side).unwrap();
            assert_eq!(pose.wrist, target);
            assert!(pose.elbow[1] * sign > 0., "{pose:?}");
            assert_lengths(pose, lengths);
        }
    }
}

#[test]
fn uniform_length_scaling_does_not_overflow_or_underflow_the_geometry() {
    for scale in [1e-200, 1e200] {
        let target = [4. * scale, 0.];
        let lengths = [5. * scale, 3. * scale];
        let pose = solve_two_link([0., 0.], target, lengths, ElbowSide::Clockwise).unwrap();
        assert_eq!(pose.wrist, target);
        assert!((pose.elbow[0] / scale - 4.).abs() < 1e-12);
        assert!((pose.elbow[1] / scale - 3.).abs() < 1e-12);
        assert_lengths(pose, lengths);
    }
}

#[test]
fn sampling_has_no_history() {
    let sample = |target, side| solve_two_link([0., 0.], target, [5., 3.], side).unwrap();
    let inputs = [
        ([3., 0.], ElbowSide::Clockwise),
        ([0., 0.], ElbowSide::Counterclockwise),
        ([-20., 10.], ElbowSide::Clockwise),
        ([3., 0.], ElbowSide::Counterclockwise),
    ];
    let expected = inputs.map(|(target, side)| sample(target, side));
    for i in [3, 0, 2, 1, 0, 3] {
        let (target, side) = inputs[i];
        assert_eq!(sample(target, side), expected[i]);
    }
}

#[test]
fn rejects_non_finite_points_and_non_positive_or_non_finite_lengths() {
    let valid = [0., 0.];
    let side = ElbowSide::Clockwise;
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for invalid in [[bad, 0.], [0., bad]] {
            for (shoulder, target) in [(invalid, valid), (valid, invalid)] {
                assert_eq!(
                    solve_two_link(shoulder, target, [1., 1.], side),
                    Err(IkError::NonFinitePoint)
                );
            }
        }
    }
    for bad in [0., -0., -1., f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for lengths in [[bad, 1.], [1., bad]] {
            assert_eq!(
                solve_two_link(valid, valid, lengths, side),
                Err(IkError::InvalidLength)
            );
        }
    }
}

#[test]
fn rejects_unrepresentable_distances_and_rounded_away_segments() {
    let max = f64::MAX;
    for (shoulder, target, lengths) in [
        ([0., 0.], [1., 0.], [max, max]),
        ([-max, 0.], [max, 0.], [1., 1.]),
        ([0., 0.], [max, max], [1., 1.]),
        ([1e30, 1e30], [1e30, 1e30], [1., 1.]),
        ([max, 0.], [max, 0.], [max / 2., 1.]),
    ] {
        assert_eq!(
            solve_two_link(shoulder, target, lengths, ElbowSide::Clockwise),
            Err(IkError::Unrepresentable)
        );
    }
}
