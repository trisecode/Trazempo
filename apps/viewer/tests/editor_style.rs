#![cfg(target_os = "macos")]

#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;
#[allow(dead_code)]
#[path = "editor_characters/fixture.rs"]
mod fixture;

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};
use trazempo_pose::{Point, graph::{ArtStyle, Graph, StylePreset}};
use trazempo_viewer::{contacts, dialogue};
use workspace::{Workspace, Zoom, project::OpenedProject, properties::Property, timeline::Transport};

const CARTOON: ArtStyle = ArtStyle { preset: StylePreset::Cartoon, texture: false };
const ANIME: ArtStyle = ArtStyle { preset: StylePreset::Anime, texture: true };
const MINIMAL: ArtStyle = ArtStyle { preset: StylePreset::Minimal, texture: false };
const KEYS: &str = r#"{"version":3,"nodes":[{"id":"courier","deltas":{"x":[[0,3,"hold"]]}},{"id":"missing","deltas":{"y":[[0,1,"hold"]]}}]}"#;
const CONTACTS: &str = r#"{"version":1,"contacts":[{"id":"grip","prop_id":"door","grip":"handle","actor_id":"courier","hand":"near","t0":0.25,"t1":0.75,"offset":[0,0],"reach_margin":10}]}"#;
const DIALOGUE: &str = r#"{"version":1,"sample_rate":48000,"bindings":[{"character_id":"courier","clip_id":"line","transcript":"A brief line","marks":[{"id":"beat","source_sample":12000,"viseme":"A"}]}]}"#;

fn scene() -> String {
    let scene = fixture::scene()
        .replace(r#""id":"stage","#, r#""id":"stage","style":{"preset":"cartoon"},"#)
        .replace(r#""id":"courier","#, r#""id":"courier","style":{"preset":"anime","texture":true},"#)
        .replace(r#""fill":[0,120,0,255]}"#, r#""fill":[0,120,0,255]},"paint_role":"cloth""#);
    let mut added = vec![
        r#"{"id":"door","parent":"stage","order":0,"motion":{"x":[[0,25,"hold"]],"y":[[0,30,"hold"]]}}"#.into(),
        r#"{"id":"door-handle","parent":"door","order":0,"motion":{"opacity":[[0,0,"hold"]]},
            "shape":{"geometry":{"kind":"rect","origin":[-1,-1],"size":[2,2]},"fill":[255,255,255,255]}}"#.into(),
        r#"{"id":"courier_viseme","parent":"courier--head","order":0}"#.into(),
        r#"{"id":"courier_viseme--profile-pip","parent":"courier_viseme","order":0}"#.into(),
    ];
    for viseme in ["rest", "legacy", "MBP", "F", "A", "EI", "O", "U", "L"] {
        let parent = if matches!(viseme, "rest" | "legacy") {
            "courier_viseme"
        } else {
            "courier_viseme--profile-pip"
        };
        added.push(format!(r#"{{"id":"courier_viseme--{viseme}","parent":"{parent}","order":0,"motion":{{"opacity":[[0,0,"hold"]]}}}}"#));
    }
    added.push(r#"{"id":"mouth-F","parent":"courier_viseme--F","order":0,"paint_role":"detail","shape":{"geometry":{"kind":"rect","origin":[-1,-2],"size":[2,1]},"fill":[255,255,255,255]}}"#.into());
    let (nodes, _) = scene.rsplit_once("]}").unwrap();
    format!("{nodes},{}]}}", added.join(","))
}

fn command(cmd: &mut Command) -> Vec<u8> {
    let out = cmd.output().unwrap();
    assert!(out.status.success() && out.stderr.is_empty(), "{cmd:?}: {out:?}");
    out.stdout
}

struct ProjectFixture {
    root: PathBuf,
    source: PathBuf,
    scene: String,
}

impl ProjectFixture {
    fn new() -> Self {
        let template = std::env::temp_dir().join("trazempo-editor-style.XXXXXXXX");
        let temp = command(Command::new("/usr/bin/mktemp").arg("-d").arg(template));
        let root = PathBuf::from(std::str::from_utf8(&temp).unwrap().trim());
        let source = root.join("scene");
        let scene = scene();
        let assets = source.join("audio-assets");
        fs::create_dir_all(&assets).unwrap();
        for (name, bytes) in [("graph.json", scene.as_str()), ("graph-edits.json", KEYS), ("contacts.json", CONTACTS), ("dialogue.json", DIALOGUE)] {
            fs::write(source.join(name), bytes).unwrap();
        }
        // A silent PCM asset validates the dialogue timing; no audio device or mix is used.
        let frames = 36_000u32;
        let mut wav = b"RIFF".to_vec();
        wav.extend((36 + frames * 4).to_le_bytes());
        wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0data");
        wav.extend((frames * 4).to_le_bytes());
        wav.resize(44 + frames as usize * 4, 0);
        let input = root.join("silent.wav");
        fs::write(&input, wav).unwrap();
        let hash = command(Command::new("/usr/bin/shasum").args(["-a", "256"]).arg(&input));
        let hash = std::str::from_utf8(&hash).unwrap().split_whitespace().next().unwrap();
        fs::rename(input, assets.join(format!("{hash}.wav"))).unwrap();
        fs::write(source.join("audio.json"), format!(r#"{{"version":1,"sample_rate":48000,
            "assets":[{{"id":"take","prepared_sha256":"{hash}","sample_frames":{frames}}}],
            "tracks":[{{"id":"voice","kind":"voice"}}],
            "clips":[{{"id":"line","track_id":"voice","asset_id":"take","start":0,"source_start":0,"source_end":{frames}}}]}}"#)).unwrap();
        Self { root, source, scene }
    }

    fn assert_source_unchanged(&self) {
        for (name, bytes) in [("graph.json", self.scene.as_str()), ("graph-edits.json", KEYS), ("contacts.json", CONTACTS), ("dialogue.json", DIALOGUE)] {
            assert_file(&self.source, name, bytes.as_bytes());
        }
        assert!(!self.source.join("editor-history.bin").exists());
    }
}

impl Drop for ProjectFixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}

fn assert_file(path: &Path, name: &str, expected: &[u8]) {
    assert_eq!(fs::read(path.join(name)).unwrap(), expected, "{name}");
}

fn pixel(frame: &[u8], x: usize, y: usize) -> &[u8] {
    fixture::pixel(frame, x, y)
}

const FOREGROUND: &str = "courier--foreground";

fn linked_scene(draw_parent: &str) -> Graph {
    let scene = scene();
    let (nodes, _) = scene.rsplit_once("]}").unwrap();
    Graph::parse(format!(r#"{nodes},
        {{"id":"front-courier","parent":"{draw_parent}","order":1,"visual_link":"courier"}},
        {{"id":"front-courier--hip","parent":"front-courier","order":0,"visual_link":"courier--hip"}},
        {{"id":"front-courier--torso","parent":"front-courier--hip","order":0,"visual_link":"courier--torso"}},
        {{"id":"{FOREGROUND}","parent":"front-courier--torso","order":0,"paint_role":"cloth",
          "shape":{{"geometry":{{"kind":"rect","origin":[0,0],"size":[3,3]}},"fill":[0,120,0,255]}}}},
        {{"id":"cycle-link","parent":"courier_copy","order":2,"visual_link":"cycle-source"}},
        {{"id":"cycle-source","parent":"cycle-link","order":0}}]}}"#).as_bytes()).unwrap()
}

fn assert_foreground_targets_courier(draw_parent: &str) {
    let graph = linked_scene(draw_parent);
    let mut ws = Workspace::new(&graph).unwrap();
    fixture::select(&mut ws, FOREGROUND);
    assert_eq!(ws.selected_id(), Some(FOREGROUND));
    let target = ws.style_target();
    assert_eq!(target, Ok("courier"));
    assert!(ws.set_character_style(target.unwrap(), Some(MINIMAL)).unwrap());
    assert_eq!(ws.current_graph().effective_style(FOREGROUND), Some(MINIMAL));
    assert_eq!(ws.character_style("courier_copy"), None);
    assert_eq!(ws.current_graph().effective_style("courier_copy--coat"), Some(CARTOON));
    assert!(ws.undo().unwrap());
    assert_eq!(ws.character_style("courier"), Some(ANIME));
    assert_eq!(ws.current_graph().effective_style(FOREGROUND), Some(ANIME));
    assert!(!ws.undo().unwrap());
}

#[test]
fn detached_foreground_paint_targets_its_source_character() {
    assert_foreground_targets_courier("stage");
}

#[test]
fn linked_paint_under_another_character_targets_its_source_not_its_draw_parent() {
    assert_foreground_targets_courier("courier_copy");
}

#[test]
fn linked_paint_cannot_edit_a_hidden_or_locked_source_root() {
    let graph = linked_scene("courier_copy");
    let mut ws = Workspace::new(&graph).unwrap();
    let root = fixture::row(&ws, "courier");
    for locked in [false, true] {
        let toggle = |ws: &mut Workspace<'_>| {
            if locked { ws.toggle_lock(root) } else { ws.toggle_hidden(root) }
        };
        toggle(&mut ws);
        fixture::select(&mut ws, FOREGROUND);
        assert_eq!(ws.selected_id(), Some(FOREGROUND));
        let error = Err("Character instance 'courier' is hidden or locked.".into());
        assert_eq!(ws.style_target(), error);
        assert_eq!(ws.set_character_style("courier", Some(MINIMAL)), error.map(|_| true));
        assert_eq!(ws.character_style("courier"), Some(ANIME));
        assert_eq!(ws.character_style("courier_copy"), None);
        assert_eq!(ws.committed_graph().adjustment_bytes(), None);
        assert_eq!(ws.history_availability(), (false, false));
        toggle(&mut ws);
    }
}

#[test]
fn mixed_visual_link_and_parent_cycle_is_not_a_character() {
    let graph = linked_scene("stage");
    let mut ws = Workspace::new(&graph).unwrap();
    fixture::select(&mut ws, "cycle-link");
    assert_eq!(ws.style_target(), Err("Select a character or one of its layers.".into()));
    assert_eq!(ws.character_style("courier_copy"), None);
    assert_eq!(ws.history_availability(), (false, false));
}

#[test]
fn style_preview_compares_to_authored_paint_and_only_changes_the_target_character() {
    let graph = Graph::parse(scene().as_bytes()).unwrap();
    let mut ws = Workspace::new(&graph).unwrap();
    ws.seek_frame(1);
    let authored = fixture::pixels(&mut ws);
    fixture::select(&mut ws, "mouth-F");
    assert_eq!(ws.style_target(), Ok("courier"));
    fixture::select(&mut ws, "courier--stray");
    assert_eq!(ws.style_target(), Err("Select a character or one of its layers.".into()));
    assert_eq!(ws.character_style("courier"), Some(ANIME));
    assert_eq!(ws.character_style("courier_copy"), None);
    assert!(ws.set_character_style("courier", Some(MINIMAL)).unwrap());
    let edited = fixture::pixels(&mut ws);
    assert_ne!(pixel(&edited, 15, 27), pixel(&authored, 15, 27));
    assert_eq!(pixel(&edited, 46, 27), pixel(&authored, 46, 27));
    assert_eq!(ws.current_graph().effective_style("courier--coat"), Some(MINIMAL));
    assert_eq!(ws.current_graph().effective_style("courier_copy--coat"), Some(CARTOON));
    ws.toggle_comparison().unwrap();
    assert_eq!(ws.preview.frame(), 1);
    assert_eq!(ws.character_style("courier"), Some(ANIME));
    assert_eq!(fixture::pixels(&mut ws), authored);
    assert_eq!(ws.set_character_style("courier", None), Err("Switch to Edited to make adjustments.".into()));
    ws.toggle_comparison().unwrap();
    assert_eq!(fixture::pixels(&mut ws), edited);
    assert!(ws.set_character_style("courier", None).unwrap());
    assert_eq!(ws.character_style("courier"), None);
    assert_eq!(ws.current_graph().effective_style("courier--coat"), Some(CARTOON));
    let inherited = fixture::pixels(&mut ws);
    assert_ne!(pixel(&inherited, 15, 27), pixel(&edited, 15, 27));
    assert!(ws.undo().unwrap());
    assert_eq!(fixture::pixels(&mut ws), edited);
    assert!(ws.redo().unwrap());
    assert_eq!(fixture::pixels(&mut ws), inherited);
}

#[test]
fn style_errors_and_noops_preserve_paint_and_both_history_stacks() {
    let graph = Graph::parse(scene().as_bytes()).unwrap();
    let mut ws = Workspace::new(&graph).unwrap();
    assert!(ws.set_character_style("courier", Some(MINIMAL)).unwrap());
    assert!(ws.set_character_style("courier", None).unwrap());
    assert!(ws.undo().unwrap());
    let painted = fixture::pixels(&mut ws);
    let bytes = ws.committed_graph().adjustment_bytes().unwrap().to_vec();
    assert!(!ws.set_character_style("courier", Some(MINIMAL)).unwrap());
    assert!(!ws.set_character_style("courier_copy", None).unwrap());
    for id in ["", "Courier", "courier--coat", "courier--stray", "courier_extra", "stage"] {
        assert_eq!(ws.set_character_style(id, Some(ANIME)), Err("Choose a character instance ID.".into()));
    }
    let stage = fixture::row(&ws, "stage");
    ws.toggle_lock(stage);
    assert_eq!(ws.set_character_style("courier", None), Err("Character instance 'courier' is hidden or locked.".into()));
    ws.toggle_lock(stage);
    ws.toggle_hidden(stage);
    assert_eq!(ws.set_character_style("courier", None), Err("Character instance 'courier' is hidden or locked.".into()));
    ws.toggle_hidden(stage);
    ws.transport(Transport::Toggle, Duration::ZERO);
    assert_eq!(ws.set_character_style("courier", None), Err("Pause playback to edit.".into()));
    ws.transport(Transport::Toggle, Duration::ZERO);
    fixture::select(&mut ws, "courier");
    let view = Zoom::default().transform(ws.canvas(), (320., 240.));
    let Point(x, y) = ws.handle_pivot().unwrap().unwrap();
    let [left, top, _, _] = view.image;
    assert!(ws.begin_drag(view, (left + x * view.scale, top + y * view.scale)).unwrap());
    assert_eq!(ws.set_character_style("courier", None), Err("Finish or cancel the drag before editing a character.".into()));
    assert!(ws.dragging());
    assert!(ws.cancel_drag());
    assert_eq!(ws.committed_graph().adjustment_bytes(), Some(bytes.as_slice()));
    assert_eq!(fixture::pixels(&mut ws), painted);
    assert_eq!(ws.history_availability(), (true, true));
    assert!(ws.redo().unwrap());
    assert_eq!(ws.character_style("courier"), None);
    assert!(!ws.redo().unwrap());
    assert!(ws.undo().unwrap());
    assert!(ws.undo().unwrap());
    assert_eq!(ws.character_style("courier"), Some(ANIME));
    assert!(!ws.undo().unwrap());
}

#[test]
fn save_reopen_and_silent_export_keep_committed_style_keys_contacts_and_dialogue() {
    let fixture = ProjectFixture::new();
    let source = OpenedProject::open(&fixture.source).unwrap();
    let mut ws = source.workspace().unwrap();
    ws.seek_frame(1);
    fixture::select(&mut ws, "courier");
    let keys = ws.manual_keys(Property::X).to_vec();
    assert_eq!(keys.len(), 1);
    assert_eq!(ws.local_values().unwrap()[0], 19.);
    assert!(ws.edit_contacts(contacts::Edit::Offset { id: "grip", offset: [0., 1.] }).unwrap());
    fixture::select(&mut ws, "courier--near_arm");
    let wrist = |ws: &Workspace<'_>| ws.selected_target_pose().unwrap().unwrap().solved;
    let bound_wrist = wrist(&ws);
    let shoulder = ws.current_graph().sample(0.25).unwrap().into_iter()
        .find(|node| node.node.id() == "courier--near_shoulder").unwrap().world_transform;
    let [x, y] = bound_wrist;
    let Point(x, y) = shoulder.map_point(Point(x, y));
    // The door is at (25, 30), with a centered grip and a +1 px Y contact correction.
    assert!((x - 25.).hypot(y - 31.) < 1e-8, "wrist at ({x}, {y})");
    assert!(ws.set_character_style("courier", None).unwrap());
    assert!(ws.set_character_style("courier", Some(MINIMAL)).unwrap());
    // Re-baking dialogue after styling must retain the style sidecar snapshot.
    assert!(ws.edit_dialogue("line", dialogue::Edit::Change { id: "beat", viseme: dialogue::Viseme::F }).unwrap());
    let mouth = |ws: &Workspace<'_>| {
        ws.current_graph().sample(0.25).unwrap().into_iter()
            .find(|node| node.node.id() == "mouth-F").unwrap().world_opacity
    };
    assert_eq!(mouth(&ws), 1.);
    assert_eq!(wrist(&ws), bound_wrist);
    assert_eq!(ws.character_style("courier"), Some(MINIMAL));
    assert!(ws.undo().unwrap());
    assert_eq!(ws.character_style("courier"), None);
    assert_eq!(mouth(&ws), 1.);
    let expected: Vec<_> = (0..8).flat_map(|frame| {
        ws.seek_frame(frame);
        fixture::pixels(&mut ws)
    }).collect();
    ws.toggle_comparison().unwrap();
    ws.seek_frame(1);
    assert_eq!(ws.character_style("courier"), Some(ANIME));
    assert_ne!(fixture::pixels(&mut ws), expected[fixture::WIDTH * fixture::HEIGHT * 4..2 * fixture::WIDTH * fixture::HEIGHT * 4]);
    let copy = source.save_copy(&ws).unwrap();
    assert_file(&copy, "graph.json", fixture.scene.as_bytes());
    let mut job = source.start_silent_export(&ws).unwrap();
    // Changes made after the export starts must not alter the captured snapshot.
    ws.toggle_comparison().unwrap();
    assert!(ws.redo().unwrap());
    assert_eq!(ws.character_style("courier"), Some(MINIMAL));
    let start = Instant::now();
    let media = loop {
        if let Some(result) = job.poll() { break result.unwrap(); }
        assert!(start.elapsed() < Duration::from_secs(20), "silent export timed out");
        thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(job.progress(), (8, 8));
    assert!(media.join("graph.mp4").metadata().unwrap().len() > 0);
    assert!(!media.join("mix.wav").exists());
    let rgba = command(Command::new("ffmpeg").current_dir(&media)
        .args(["-nostdin", "-v", "error", "-start_number", "0", "-i", "frames/%03d.png", "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1"]));
    let premultiplied: Vec<_> = rgba.chunks_exact(4).flat_map(|p| {
        let premul = |i: usize| ((u16::from(p[i]) * u16::from(p[3]) + 127) / 255) as u8;
        [premul(0), premul(1), premul(2), p[3]]
    }).collect();
    assert_eq!(premultiplied, expected);

    let reopened = OpenedProject::open(&copy).unwrap();
    let mut ws = reopened.workspace().unwrap();
    ws.seek_frame(1);
    assert_eq!(ws.character_style("courier"), None);
    assert_eq!(ws.current_graph().effective_style("courier--coat"), Some(CARTOON));
    let frame_bytes = fixture::WIDTH * fixture::HEIGHT * 4;
    assert!(fixture::pixels(&mut ws) == expected[frame_bytes..2 * frame_bytes]);
    assert_eq!(mouth(&ws), 1.);
    assert_eq!(ws.dialogue().unwrap().select("line", "beat").unwrap().mark.viseme, dialogue::Viseme::F);
    fixture::select(&mut ws, "courier--near_arm");
    assert_eq!(wrist(&ws), bound_wrist);
    assert_eq!(ws.contacts().unwrap().select("grip").unwrap().contact.offset, [0., 1.]);
    fixture::select(&mut ws, "courier");
    assert_eq!(ws.manual_keys(Property::X), keys);
    assert_eq!(ws.local_values().unwrap()[0], 19.);
    assert_eq!(reopened.graph().warnings().collect::<Vec<_>>(), ["graph edit targets missing node 'missing'"]);
    assert_eq!(ws.history_availability(), (true, true));
    assert!(ws.undo().unwrap());
    assert_eq!(ws.character_style("courier"), Some(ANIME));
    assert!(ws.redo().unwrap());
    assert_eq!(ws.character_style("courier"), None);
    assert!(ws.redo().unwrap());
    assert_eq!(ws.character_style("courier"), Some(MINIMAL));
    // Ordinary inspector key edits still work and don't replace the style entry.
    assert!(ws.edit_value(Property::X, "20").unwrap());
    assert_eq!(ws.local_values().unwrap()[0], 20.);
    assert_eq!(ws.character_style("courier"), Some(MINIMAL));
    fixture.assert_source_unchanged();
}

// A single short scene exercises edits that the door and turn shots keep separate.
#[test]
fn linked_sleeve_survives_wrist_turn_and_dialogue_edits_in_original_view() {
    use trazempo_pose::graph::{Direction, Facing, Support, Turn};

    let mut fixture = ProjectFixture::new();
    let (nodes, _) = fixture.scene.rsplit_once("]}").unwrap();
    fixture.scene = format!(r#"{nodes},
        {{"id":"sleeve","parent":"courier--near_elbow","order":0,"paint_role":"cloth",
         "shape":{{"geometry":{{"kind":"rect","origin":[-1,-1],"size":[5,2]}},"fill":[20,90,160,255]}}}},
        {{"id":"front-sleeve","parent":"courier--near_elbow","order":1,"visual_link":"sleeve"}}]}}"#);
    fs::write(fixture.source.join("graph.json"), &fixture.scene).unwrap();
    let source = OpenedProject::open(&fixture.source).unwrap();
    let mut ws = source.workspace().unwrap();
    ws.seek_frame(4);
    fixture::select(&mut ws, "courier--near_arm");
    assert!(ws.edit_value(Property::X, "7").unwrap());
    let keys = ws.manual_keys(Property::X).to_vec();
    assert_eq!(keys.len(), 1);
    let facing = Facing {
        initial: Direction::Right,
        turns: vec![Turn { start: 1.25, duration: 0.5, support: Support::Near }],
    };
    assert!(ws.set_character_facing("courier", Some(facing.clone())).unwrap());
    assert!(ws.edit_dialogue("line", dialogue::Edit::Change {
        id: "beat", viseme: dialogue::Viseme::F,
    }).unwrap());
    fixture::select(&mut ws, "front-sleeve");
    assert_eq!(ws.style_target().unwrap(), "courier");
    assert!(ws.set_character_style("courier", Some(MINIMAL)).unwrap());
    assert!(ws.undo().unwrap());
    assert_eq!(ws.character_style("courier"), Some(ANIME));
    assert!(ws.redo().unwrap());
    let expected = (0..8).map(|frame| {
        ws.seek_frame(frame);
        fixture::pixels(&mut ws)
    }).collect::<Vec<_>>();
    ws.toggle_comparison().unwrap();
    assert_ne!(fixture::pixels(&mut ws), expected[7]);
    let copy = source.save_copy(&ws).unwrap();
    let mut job = source.start_silent_export(&ws).unwrap();
    let start = Instant::now();
    let media = loop {
        if let Some(result) = job.poll() { break result.unwrap(); }
        assert!(start.elapsed() < Duration::from_secs(20), "silent export timed out");
        thread::sleep(Duration::from_millis(5));
    };
    let rgba = command(Command::new("ffmpeg").current_dir(&media)
        .args(["-nostdin", "-v", "error", "-start_number", "0", "-i", "frames/%03d.png",
               "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1"]));
    let reopened = OpenedProject::open(&copy).unwrap();
    let mut restored = reopened.workspace().unwrap();
    assert_eq!(restored.character_facing("courier"), Some(facing));
    assert_eq!(restored.character_style("courier"), Some(MINIMAL));
    assert_eq!(restored.current_graph().node("front-sleeve").unwrap().visual_link(), Some("sleeve"));
    assert_eq!(restored.dialogue().unwrap().select("line", "beat").unwrap().mark.viseme, dialogue::Viseme::F);
    assert_eq!(restored.contacts().unwrap().select("grip").unwrap().contact.offset, [0., 0.]);
    restored.seek_frame(4);
    fixture::select(&mut restored, "courier--near_arm");
    assert_eq!(restored.manual_keys(Property::X), keys);
    assert_eq!(restored.local_values().unwrap()[0], 7.);
    let size = fixture::WIDTH * fixture::HEIGHT * 4;
    assert_eq!(rgba.len(), size * expected.len());
    for (i, (png, frame)) in rgba.chunks_exact(size).zip(expected).enumerate() {
        restored.seek_frame(i as u32);
        assert!(fixture::pixels(&mut restored) == frame, "reopened frame {i}");
        let premul = png.chunks_exact(4).flat_map(|p| {
            let channel = |j: usize| ((u16::from(p[j]) * u16::from(p[3]) + 127) / 255) as u8;
            [channel(0), channel(1), channel(2), p[3]]
        });
        assert!(premul.eq(frame), "exported frame {i}");
    }
    fixture.assert_source_unchanged();
}
