use trazempo_pose::{Action, Adjustment, JOINTS, Joint, Point, Rig};

const SCOUT: Rig = Rig {
    character: "python-scout",
    pivots: [Point(192., 171.), Point(0., -45.), Point(0., -35.)],
};

#[test]
fn wave_matches_the_sdk_at_every_key_and_after_retiming() {
    let wave = Action {
        id: "python-wave",
        rotation: [
            &[(0., 55.), (0.2, 40.), (0.5, 12.), (0.8, 40.), (1., 55.)],
            &[(0., -38.), (0.2, -14.), (0.5, 16.), (0.8, -24.), (1., -38.)],
            &[(0., -6.), (0.2, 18.), (0.5, -10.), (0.8, 18.), (1., -6.)],
        ],
    };
    let correction = [Adjustment {
        character: SCOUT.character,
        action: wave.id,
        joint: Joint::Wrist,
        rotation: &[(0.375, 0.), (0.5, 30.), (0.625, 0.)],
    }];
    for (seconds, angles) in [
        (0., [55., -38., -6.]),
        (0.8, [40., -14., 18.]),
        (2., [12., 16., 20.]),
        (3.2, [40., -24., 18.]),
        (4., [55., -38., -6.]),
    ] {
        let pose = wave.evaluate(&SCOUT, seconds, 4., &correction);
        assert_eq!(JOINTS.map(|j| pose.local(j).degrees), angles);
        assert_eq!(pose, wave.evaluate(&SCOUT, seconds * 2., 8., &correction));
    }
    assert_eq!(
        wave.evaluate(&SCOUT, 2., 4., &[])
            .local(Joint::Wrist)
            .degrees,
        -10.
    );
}

#[test]
fn full_turn_is_not_wrapped_and_holds_outside_four_seconds() {
    let turn = Action {
        id: "turn",
        rotation: [&[(0., 0.), (1., 360.)], &[], &[]],
    };
    for (seconds, expected) in [
        (-1., 0.),
        (0., 0.),
        (1., 90.),
        (2., 180.),
        (3., 270.),
        (4., 360.),
        (5., 360.),
    ] {
        let pose = turn.evaluate(&SCOUT, seconds, 4., &[]);
        assert_eq!(pose.world(Joint::Wrist).degrees, expected);
    }
}
