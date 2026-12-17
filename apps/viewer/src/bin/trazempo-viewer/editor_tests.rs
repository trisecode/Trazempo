use super::{editor::Editor, handles, playback::Playback, viewport::Viewport};
use std::{fs, path::PathBuf, process::Command};
use trazempo_pose::{Action, Adjustment, JOINTS, Joint, Point, Project, Rig};
use trazempo_viewer::{Skia, Wave};

const RIG: Rig<'_> = Rig {
    character: "scout",
    pivots: [Point(192.0, 171.0), Point(0.0, -45.0), Point(0.0, -35.0)],
};
const ACTION: Action<'_> = Action {
    id: "greeting-v2",
    rotation: [&[(0.5, 90.0)], &[(0.5, -90.0)], &[(0.5, 10.0)]],
};
const OLD: Adjustment<'_> = Adjustment {
    character: RIG.character,
    action: ACTION.id,
    joint: Joint::Wrist,
    rotation: &[(0.0, 0.0), (0.5, 30.0), (1.0, 0.0)],
};
const OTHER: Adjustment<'_> = Adjustment {
    action: "different-wave",
    ..OLD
};

fn project() -> Project {
    Project::new(&RIG, &ACTION, 2.0, &[OLD, OTHER]).unwrap()
}

fn viewport() -> Viewport {
    Viewport::new((740.0, 640.0), 2.0).unwrap()
}

fn xys() -> [Point; 3] {
    // The square is centered with a 50-point left margin and SVG y points down.
    [
        Point(434.0, 298.0),
        Point(524.0, 298.0),
        Point(524.0, 368.0),
    ]
}

fn angles(editor: &Editor, seconds: f64) -> [f64; 3] {
    editor.sample(seconds).links.map(|link| link.degrees)
}

#[test]
fn editor_drag_selects_each_world_pivot_and_previews_the_local_rotation() {
    let mut playback = Playback::new(2.0);
    for _ in 0..24 {
        playback.step(true);
    }
    let t = playback.seconds();
    for (index, point) in xys().into_iter().enumerate() {
        let mut editor = Editor::new(Wave::from(project()), PathBuf::new());
        assert_eq!(angles(&editor, t), [90.0, 0.0, 40.0]);
        editor.press(viewport(), point, t);
        assert_eq!(editor.selected(), Some(JOINTS[index]));
        editor.drag_to(point.0 + 60.0);
        let expected =
            std::array::from_fn(|i| [90.0, 0.0, 40.0][i] + if i >= index { 30.0 } else { 0.0 });
        assert_eq!(angles(&editor, t), expected);
        assert_eq!(playback.frame(), 24);
        assert!(!playback.playing());
        editor.finish().unwrap();
        assert_eq!(angles(&editor, t), expected);
    }
}

#[test]
fn editor_hit_testing_follows_resize_scale_flip_and_radius() {
    let frame = Wave::from(project()).sample(1.0);
    for backing in [1.0, 2.0, 12.0] {
        let view = Viewport::new((480.0, 720.0), backing).unwrap();
        let wrist = Point(355.5, 396.0);
        assert_eq!(view.hit(&frame, wrist), Some(Joint::Wrist));
        assert_eq!(
            view.hit(&frame, Point(wrist.0 + 11.0, wrist.1)),
            Some(Joint::Wrist)
        );
        assert_eq!(view.hit(&frame, Point(wrist.0 + 13.0, wrist.1)), None);
        assert_eq!(view.hit(&frame, Point(wrist.0, 720.0 - wrist.1)), None);
    }
}

#[test]
fn editor_history_commits_once_per_drag_and_cancels_without_breaking_redo() {
    let mut editor = Editor::new(Wave::from(project()), PathBuf::new());
    let point = xys()[2];
    editor.press(viewport(), point, 1.0);
    editor.drag_to(point.0 + 40.0);
    assert_eq!(angles(&editor, 1.0)[2], 60.0);
    editor.drag_to(point.0 + 60.0);
    editor.finish().unwrap();
    editor.undo();
    assert_eq!(angles(&editor, 1.0)[2], 40.0);
    editor.press(viewport(), point, 1.0);
    editor.drag_to(point.0 - 20.0);
    assert_eq!(angles(&editor, 1.0)[2], 30.0);
    editor.cancel();
    editor.press(viewport(), point, 1.0);
    editor.drag_to(f64::NAN);
    editor.finish().unwrap();
    editor.press(viewport(), point, 1.0);
    editor.finish().unwrap();
    editor.redo();
    assert_eq!(angles(&editor, 1.0)[2], 70.0);
    editor.toggle_compare();
    assert_eq!(angles(&editor, 1.0), [90.0, 0.0, 10.0]);
    editor.press(viewport(), point, 1.0);
    editor.drag_to(point.0 + 60.0);
    editor.finish().unwrap();
    editor.toggle_compare();
    assert_eq!(angles(&editor, 1.0)[2], 70.0);
    editor.undo();
    editor.press(viewport(), Point(point.0 + 30.0, point.1), 1.0);
    editor.drag_to(point.0 + 80.0);
    editor.finish().unwrap();
    assert_eq!(angles(&editor, 1.0)[2], 40.0);
    editor.press(viewport(), point, 1.0);
    editor.drag_to(point.0 + 20.0);
    editor.finish().unwrap();
    editor.redo();
    assert_eq!(angles(&editor, 1.0)[2], 50.0);
}

#[test]
fn editor_correction_is_bounded_even_at_action_endpoints() {
    for seconds in [0.0, 2.0] {
        let mut editor = Editor::new(Wave::from(project()), PathBuf::new());
        let point = xys()[2];
        let before = angles(&editor, seconds)[2];
        editor.press(viewport(), point, seconds);
        editor.drag_to(point.0 + 60.0);
        editor.finish().unwrap();
        assert_eq!(angles(&editor, seconds)[2], before + 30.0);
        let nearby = if seconds == 0.0 { 0.1 } else { 1.9 };
        assert!(
            (angles(&editor, nearby)[2]
                - Wave::from(project()).sample(nearby).links[2].degrees
                - 15.0)
                .abs()
                < 1e-9
        );
        assert_eq!(angles(&editor, 1.0)[2], 40.0);
    }
}

#[test]
fn editor_rejects_invalid_angles_and_exhausted_edit_budget() {
    let point = xys()[2];
    let mut editor = Editor::new(Wave::from(project()), PathBuf::new());
    editor.press(viewport(), point, 1.0);
    editor.drag_to(point.0 + 7202.0);
    assert_eq!(
        editor.finish().unwrap_err().to_string(),
        "edit angles must be within ±3600 degrees"
    );
    assert_eq!(angles(&editor, 1.0)[2], 40.0);
    editor.redo();
    assert_eq!(angles(&editor, 1.0)[2], 40.0);

    let edits: Vec<_> = std::iter::repeat_with(|| Adjustment { ..OTHER })
        .take(32)
        .collect();
    let full = Project::new(&RIG, &ACTION, 2.0, &edits).unwrap();
    let mut editor = Editor::new(Wave::from(full), PathBuf::new());
    editor.press(viewport(), point, 1.0);
    editor.drag_to(point.0 + 60.0);
    assert_eq!(
        editor.finish().unwrap_err().to_string(),
        "at most 32 edits are allowed"
    );
    editor.undo();
    editor.redo();
    assert_eq!(angles(&editor, 1.0)[2], 10.0);
}

#[test]
fn editor_handles_are_visible_at_the_hit_centers() {
    let frame = Wave::from(project()).sample(1.0);
    let view = viewport();
    let mut renderer = Skia::new(view.canvas()).unwrap();
    let clean = renderer.render(&frame).unwrap().to_vec();
    let decorated = renderer
        .render_annotated(&frame, |target| {
            handles::draw(target, &frame, view, Some(Joint::Wrist));
        })
        .unwrap();
    let centers = xys().map(|Point(x, y)| ((640.0 - y) as usize * 2 * 1480 + x as usize * 2) * 4);
    for offset in centers {
        assert_ne!(&decorated[offset..offset + 4], &clean[offset..offset + 4]);
    }
    assert_ne!(
        &decorated[centers[0]..centers[0] + 4],
        &decorated[centers[2]..centers[2] + 4]
    );
    assert_eq!(&decorated[..4], &clean[..4]);
}

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let output = Command::new("mktemp").arg("-d").output().unwrap();
        assert!(output.status.success());
        Self(String::from_utf8(output.stdout).unwrap().trim_end().into())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn editor_saves_new_valid_versions_without_touching_source_or_collision() {
    let scratch = Scratch::new();
    let root = scratch.0.canonicalize().unwrap();
    let source = root.join("greeting-波");
    project().save(&source).unwrap();
    let files = |dir: &PathBuf| {
        [
            fs::read(dir.join("scene.json")).unwrap(),
            fs::read(dir.join("edits.json")).unwrap(),
        ]
    };
    let original = files(&source);
    let collision = root.join("greeting-波-edited");
    fs::create_dir(&collision).unwrap();
    let mut editor = Editor::new(Wave::load(&source).unwrap(), source.clone());
    assert_eq!(
        editor.save().unwrap_err().to_string(),
        "No new corrections to save"
    );
    assert_eq!(fs::read_dir(&root).unwrap().count(), 2);

    let point = xys()[2];
    editor.press(viewport(), point, 1.0);
    editor.drag_to(point.0 + 60.0);
    editor.finish().unwrap();
    editor.toggle_compare();
    let saved = editor.save().unwrap();
    assert_eq!(saved, root.join("greeting-波-edited-2"));
    assert_eq!(editor.save().unwrap(), root.join("greeting-波-edited-3"));
    assert_eq!(fs::read_dir(&root).unwrap().count(), 4);
    assert_eq!(fs::read_dir(&collision).unwrap().count(), 0);
    assert_eq!(files(&source), original);

    let reopened = Project::load(&saved).unwrap();
    assert_eq!(reopened.action().id, ACTION.id);
    assert!(reopened.adjustments()[..2] == [OLD, OTHER]);
    let edits = reopened.adjustments();
    assert_eq!(edits.len(), 3);
    assert_eq!(edits[2].rotation, &[(0.4, 0.0), (0.5, 30.0), (0.6, 0.0)]);
    let retimed = Project::new(&reopened.rig(), &reopened.action(), 4.0, &edits).unwrap();
    let original = Wave::load(&source).unwrap();
    let saved = Wave::load(&saved).unwrap();
    let retimed = Wave::from(retimed);
    assert_eq!(saved.sample(1.0).links[2].degrees, 70.0);
    assert_eq!(saved.sample(1.0).links, retimed.sample(2.0).links);
    assert_eq!(saved.sample(0.5).links, original.sample(0.5).links);
    assert_eq!(saved.sample(1.5).links, original.sample(1.5).links);
}

#[test]
fn editor_cleans_staging_if_publication_fails_and_keeps_the_correction() {
    let scratch = Scratch::new();
    let source = scratch.0.join("a".repeat(255));
    project().save(&source).unwrap();
    let mut editor = Editor::new(Wave::load(&source).unwrap(), source.clone());
    let point = xys()[2];
    editor.press(viewport(), point, 1.0);
    editor.drag_to(point.0 + 60.0);
    editor.finish().unwrap();
    assert!(
        editor
            .save()
            .unwrap_err()
            .to_string()
            .starts_with("cannot publish ")
    );
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 1);
    assert_eq!(
        Wave::load(&source).unwrap().sample(1.0).links[2].degrees,
        40.0
    );
    assert_eq!(angles(&editor, 1.0)[2], 70.0);
}

#[test]
fn editor_dispatches_native_mouse_and_shortcut_events_without_a_window() {
    use super::desktop::{handle_key, handle_mouse};
    use objc2::{
        ClassType, msg_send,
        rc::{Retained, autoreleasepool},
    };
    use objc2_app_kit::{NSEvent, NSEventModifierFlags as Mods, NSEventType as Event};
    use objc2_foundation::{NSPoint, NSString};
    use std::time::Instant;

    autoreleasepool(|_| {
        let scratch = Scratch::new();
        let root = scratch.0.canonicalize().unwrap();
        let source = root.join("wave");
        project().save(&source).unwrap();
        let mut editor = Editor::new(Wave::load(&source).unwrap(), source);
        let mut playback = Playback::new(2.0);
        for _ in 0..24 {
            playback.step(true);
        }
        let mut notice = String::new();
        let mouse = |kind: Event, dx: f64, editor: &mut Editor, notice: &mut String| {
            // AppKit allows synthetic mouse events with window 0 and no graphics context.
            // objc2's typed constructor is gated behind unused NSGraphicsContext support.
            let event: Retained<NSEvent> = unsafe {
                msg_send![NSEvent::class(),
                    mouseEventWithType: kind, location: NSPoint::new(524.0 + dx, 450.0),
                    modifierFlags: Mods::empty(), timestamp: 0.0_f64, windowNumber: 0_isize,
                    context: std::ptr::null::<objc2::runtime::AnyObject>(), eventNumber: 0_isize,
                    clickCount: 1_isize, pressure: 1.0_f32
                ]
            };
            assert!(handle_mouse(
                &event,
                |point| Point(point.x, point.y - 82.0),
                viewport(),
                1.0,
                editor,
                notice
            ));
        };
        let mut key = |text: &str, mods: Mods, editor: &mut Editor, notice: &mut String| {
            let chars = NSString::from_str(text);
            // This is a synthetic KeyDown with no associated window or context.
            let event: Retained<NSEvent> = unsafe {
                msg_send![NSEvent::class(),
                    keyEventWithType: Event::KeyDown, location: NSPoint::new(0.0, 0.0),
                    modifierFlags: mods, timestamp: 0.0_f64, windowNumber: 0_isize,
                    context: std::ptr::null::<objc2::runtime::AnyObject>(), characters: &*chars,
                    charactersIgnoringModifiers: &*chars, isARepeat: false, keyCode: 0_u16
                ]
            };
            assert!(handle_key(
                &event,
                &mut playback,
                Instant::now(),
                editor,
                notice
            ));
        };
        key("s", Mods::Command, &mut editor, &mut notice);
        assert_eq!(notice, "Not saved: No new corrections to save");
        mouse(Event::LeftMouseDown, 0.0, &mut editor, &mut notice);
        mouse(Event::LeftMouseDragged, 60.0, &mut editor, &mut notice);
        assert_eq!(angles(&editor, 1.0)[2], 70.0);
        key("\u{1b}", Mods::empty(), &mut editor, &mut notice);
        assert_eq!(angles(&editor, 1.0)[2], 40.0);
        mouse(Event::LeftMouseDown, 0.0, &mut editor, &mut notice);
        mouse(Event::LeftMouseDragged, 60.0, &mut editor, &mut notice);
        mouse(Event::LeftMouseUp, 60.0, &mut editor, &mut notice);
        key("z", Mods::Command, &mut editor, &mut notice);
        assert_eq!(angles(&editor, 1.0)[2], 40.0);
        key("Z", Mods::Command | Mods::Shift, &mut editor, &mut notice);
        assert_eq!(angles(&editor, 1.0)[2], 70.0);
        key("c", Mods::empty(), &mut editor, &mut notice);
        assert_eq!(angles(&editor, 1.0)[2], 10.0);
        key("s", Mods::Command, &mut editor, &mut notice);
        let saved = root.join("wave-edited");
        assert_eq!(notice, format!("Saved: {}", saved.display()));
        assert_eq!(
            Wave::load(&saved).unwrap().sample(1.0).links[2].degrees,
            70.0
        );
        assert_eq!(playback.frame(), 24);
        assert!(!playback.playing());
    });
}

#[test]
fn motion_preview_and_saved_copy_share_transformed_wrist() {
    let scratch = Scratch::new();
    let path = scratch.0.join("jump");
    fs::create_dir(&path).unwrap();
    fs::write(path.join("scene.json"),r#"{"character":"scout","action":"jump","duration":4,"pivots":[[192,171],[0,-45],[0,-35]],"rotation":[[],[],[]],"motion":{"x":[[0,10,"hold"]],"opacity":[[0,0,"linear"],[1,1,"hold"]]}}"#).unwrap();
    fs::write(
        path.join("edits.json"),
        r#"[{"character":"scout","action":"jump","property":"x","delta":[[0,0],[0.5,8],[1,0]]}]"#,
    )
    .unwrap();
    let mut editor = Editor::new(Wave::load(&path).unwrap(), path);
    let view = Viewport::new((1920., 1080.), 1.).unwrap();
    let mut playback = Playback::new(4.);
    playback.toggle(std::time::Duration::ZERO);
    playback.toggle(std::time::Duration::from_secs(2));
    assert!(!playback.playing());
    assert_eq!(playback.frame(), 48);
    playback.step(false);
    assert!(editor.character(playback.seconds()).opacity < 0.5);
    playback.step(true);
    let mid = editor.character(playback.seconds());
    assert_eq!(mid.opacity, 0.5);
    let hand = trazempo_viewer::stage::handles(&mid, view.pixels).links[2];
    let Point(x, y) = view.canvas().pixel_point(hand.pivot);
    assert_eq!((x, y), (960. + 61. * 3.375, 540. - 80. * 3.375));
    editor.press(view, Point(x, 1080. - y), 2.);
    editor.drag_to(x + 60.);
    editor.finish().unwrap();
    let saved = Project::load(&editor.save().unwrap()).unwrap();
    assert_eq!(saved.sample(2.).translation.0, 18.);
    assert_eq!(saved.sample(2.).pose.local(Joint::Wrist).degrees, 30.);
    editor.toggle_compare();
    assert_eq!(editor.character(2.).translation.0, 10.);
    let mut stage = trazempo_viewer::stage::Stage::new((480, 270)).unwrap();
    let pixels = |a| {
        let mut f = saved.sample(2.);
        f.opacity = a;
        f
    };
    let mut render = |a| stage.render(&pixels(a), 2., |_| {}).unwrap().to_vec();
    let (bg, half, full) = (render(0.), render(0.5), render(1.));
    assert_ne!(bg, full);
    for ((a, b), c) in bg.iter().zip(full).zip(half) {
        assert!((i16::from(*a) + i16::from(b) - 2 * i16::from(c)).abs() <= 4);
    }
}
