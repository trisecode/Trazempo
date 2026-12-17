use trazempo_pose::{
    Action, Adjustment, Joint, Point, Rig,
    motion::Motion,
    timeline::{Channel, Curve, Key},
};

#[test]
fn local_edit_moves_the_hand_before_the_body_transform() {
    let rig = Rig {
        character: "scout",
        pivots: [Point(10., 20.), Point(0., -4.), Point(0., -3.)],
    };
    let action = Action {
        id: "spin",
        rotation: [&[], &[], &[]],
    };
    let edits = [Adjustment {
        character: "scout",
        action: "spin",
        joint: Joint::Elbow,
        rotation: &[(0.5, 90.)],
    }];
    let line = |a, b| {
        Some(Channel::new(vec![Key(0., a, Curve::Linear), Key(1., b, Curve::Linear)]).unwrap())
    };
    let motion = Motion {
        x: line(0., 10.),
        y: line(0., -2.),
        rotation: line(0., 180.),
        scale: line(1., 3.),
        opacity: line(0., 1.),
        wrist: line(0., 30.),
        ..Default::default()
    };
    let frame = motion.evaluate(&rig, &action, 2., 4., &edits);
    let hand = frame.world(Joint::Wrist, Point(10., 20.));
    // Local wrist (13,16), then scale by 2, turn 90° and translate (5,-1).
    assert_eq!(hand.pivot, Point(23., 25.));
    assert_eq!(hand.degrees, 195.);
    assert_eq!(frame.opacity, 0.5);
    assert_eq!(frame.pose.local(Joint::Wrist).degrees, 15.);
}
