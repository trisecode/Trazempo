#[path = "../src/bin/trazempo-editor/desktop/facing/form.rs"]
mod form;

use form::{Edit, apply, editable_actor};
use trazempo_pose::graph::{Direction, Facing, Graph, Support, Turn};

fn turn(start: f64, duration: f64, support: Support) -> Turn {
    Turn {
        start,
        duration,
        support,
    }
}

fn save<'a>(index: Option<usize>, start: &'a str, duration: &'a str, support: Support) -> Edit<'a> {
    Edit::SaveTurn {
        index,
        start,
        duration,
        support,
    }
}

fn fixture() -> Graph {
    Graph::parse(
        br#"{
            "version":3,"canvas":{"width":120,"height":120},"duration":4,"fps":24,
            "nodes":[
                {"id":"vela","parent":null,"order":0,"motion":{},"facing":{
                    "initial":"left","turns":[
                        {"start":0,"duration":0.5,"support":"near"},
                        {"start":1,"duration":0.5,"support":"near"},
                        {"start":2,"duration":0.5,"support":"far"}
                    ]}},
                {"id":"oro","parent":null,"order":1,"motion":{}}
            ]
        }"#,
    )
    .unwrap()
}

fn commit(graph: &mut Graph, edit: Edit<'_>) -> Result<bool, String> {
    let current = graph.node("vela").unwrap().facing().cloned();
    apply(current.as_ref(), edit, |facing| {
        *graph = graph
            .with_facing("vela", facing)
            .map_err(|error| error.to_string())?;
        Ok(true)
    })
}

fn facing(graph: &Graph) -> &Facing {
    graph.node("vela").unwrap().facing().unwrap()
}

#[test]
fn facing_requires_a_character_and_a_paused_edited_view() {
    assert_eq!(editable_actor(false, false, false, || Some("vela")), Ok("vela"));
    for (original, playing, dragging, actor, message) in [
        (true, false, false, Some("vela"), "Switch to Edited to change facing."),
        (false, true, false, Some("vela"), "Pause playback to change facing."),
        (false, false, true, Some("vela"), "Finish or cancel the drag before changing facing."),
        (false, false, false, None, "Select a profile character or one of its layers."),
    ] {
        assert_eq!(editable_actor(original, playing, dragging, || actor), Err(message));
    }
}

#[test]
fn initial_direction_keeps_authored_turns_and_implicit_right_is_a_noop() {
    let source = fixture();
    let mut edited = source.clone();
    assert_eq!(commit(&mut edited, Edit::Initial(Direction::Right)), Ok(true));
    assert_eq!(facing(&edited).initial, Direction::Right);
    assert_eq!(facing(&edited).turns, facing(&source).turns);
    assert_eq!(facing(&source).initial, Direction::Left);
    assert!(edited.node("oro").unwrap().facing().is_none());
    assert_eq!(
        apply(None, Edit::Initial(Direction::Right), |_| panic!("no new history")),
        Ok(false),
    );
    let explicit_right = Facing {
        initial: Direction::Right,
        turns: vec![],
    };
    assert_eq!(
        apply(Some(&explicit_right), Edit::Initial(Direction::Right), |_| {
            panic!("preserve authored right")
        }),
        Ok(false),
    );
}

#[test]
fn adding_moving_and_removing_one_turn_preserves_the_rest() {
    let mut graph = fixture();
    let original = facing(&graph).clone();
    assert_eq!(commit(&mut graph, save(None, " 3.5 ", "0.5", Support::Near)), Ok(true));
    let added = turn(3.5, 0.5, Support::Near);
    assert_eq!(facing(&graph).turns, [original.turns.as_slice(), std::slice::from_ref(&added)].concat());
    assert_eq!(commit(&mut graph, save(Some(1), "2.5", "0.75", Support::Far)), Ok(true));
    let moved = turn(2.5, 0.75, Support::Far);
    assert_eq!(facing(&graph).turns, [original.turns[0].clone(), original.turns[2].clone(), moved, added.clone()]);
    assert_eq!(commit(&mut graph, Edit::RemoveTurn(2)), Ok(true));
    assert_eq!(facing(&graph).turns, [original.turns[0].clone(), original.turns[2].clone(), added]);
    assert_eq!(facing(&graph).initial, original.initial);
    assert!(graph.node("oro").unwrap().facing().is_none());

    assert_eq!(commit(&mut graph, Edit::Initial(Direction::Right)), Ok(true));
    for _ in 0..3 {
        assert_eq!(commit(&mut graph, Edit::RemoveTurn(0)), Ok(true));
    }
    assert!(graph.node("vela").unwrap().facing().is_none());
}

#[test]
fn invalid_fields_and_missing_turn_do_not_call_the_setter() {
    let graph = fixture();
    for (edit, error) in [
        (save(Some(0), "", "1", Support::Far), "Start must be a finite number of seconds."),
        (save(None, "1", "NaN", Support::Far), "Duration must be a finite number of seconds."),
        (Edit::RemoveTurn(3), "That turn is no longer available."),
    ] {
        let result = apply(Some(facing(&graph)), edit, |_| panic!("rejected input must not commit"));
        assert_eq!(result, Err(error.into()));
    }
    assert_eq!(apply(Some(facing(&graph)), save(Some(0), "0.0", ".5", Support::Near), |_| panic!("no new history")), Ok(false));
}

#[test]
fn graph_validation_errors_leave_the_original_turns_unchanged() {
    let mut graph = fixture();
    let original = facing(&graph).clone();
    for (edit, error) in [
        (save(None, "0.25", "0.5", Support::Far), "turns must be ordered and cannot overlap"),
        (save(Some(0), "-0.25", "0.5", Support::Far), "turn must have positive duration and fit in the scene"),
        (save(Some(0), "0", "0", Support::Far), "turn must have positive duration and fit in the scene"),
        (save(Some(2), "3.5", "0.75", Support::Near), "turn must have positive duration and fit in the scene"),
    ] {
        let expected = format!("node 'vela' facing {error}");
        assert_eq!(commit(&mut graph, edit), Err(expected));
        assert_eq!(facing(&graph), &original);
        assert!(graph.node("oro").unwrap().facing().is_none());
    }
}
