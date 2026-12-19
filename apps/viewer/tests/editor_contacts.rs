#![cfg(target_os = "macos")]

#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use std::{fs, path::PathBuf, process::Command, time::Duration};
use trazempo_pose::graph::Graph;
use trazempo_viewer::contacts::{Contact, ContactState, Contacts, Edit, Hand};
use workspace::{Workspace, contacts as lane, project::OpenedProject};

const SCENE: &str = r#"{"version":3,"canvas":{"width":4,"height":4},"duration":1,"fps":24,"nodes":[]}"#;

const CONTACTS: &str = r#"{"version":1,"contacts":[
    {"id":"close","prop_id":"box","grip":"handle","actor_id":"pip","hand":"near","t0":0.25,"t1":0.5,"offset":[3,4],"reach_margin":90},
    {"id":"far","prop_id":"box","grip":"left_handle","actor_id":"vela","hand":"far","t0":0.5,"t1":0.75,"offset":[0,0],"reach_margin":5}]}"#;

const PROPOSAL: &str = r#"{"version":1,"contacts":[
    {"id":"close","prop_id":"box","grip":"handle","actor_id":"pip","hand":"near","t0":0.125,"t1":0.375,"offset":[9,0],"reach_margin":90},
    {"id":"far","prop_id":"box","grip":"left_handle","actor_id":"vela","hand":"far","t0":0.5,"t1":0.8125,"offset":[0,0],"reach_margin":5},
    {"id":"extra","prop_id":"box","grip":"rim","actor_id":"oro","hand":"near","t0":0.875,"t1":1,"offset":[0,0],"reach_margin":10}]}"#;

const CHANGED: &str = "contacts.json changed since open; reopen the project";

struct Fixture {
    root: PathBuf,
    source: PathBuf,
}

impl Fixture {
    fn new(contacts: Option<&str>) -> Self {
        let root = PathBuf::from(
            String::from_utf8(run(Command::new("/usr/bin/mktemp").arg("-d"))).unwrap().trim(),
        )
        .canonicalize()
        .unwrap();
        let source = root.join("scene");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("graph.json"), SCENE).unwrap();
        if let Some(contacts) = contacts {
            fs::write(source.join("contacts.json"), contacts).unwrap();
        }
        Self { root, source }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}

fn run(cmd: &mut Command) -> Vec<u8> {
    let output = cmd.output().unwrap();
    assert!(
        output.status.success() && output.stderr.is_empty(),
        "{cmd:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

fn contact(id: &str, t0: f64, t1: f64) -> Contact {
    Contact {
        id: id.into(),
        prop_id: "box".into(),
        grip: "handle".into(),
        actor_id: "pip".into(),
        hand: Hand::Near,
        t0,
        t1,
        offset: [0., 0.],
        reach_margin: 0.,
    }
}

fn row(overrides: &str) -> String {
    format!(r#"{{"version":1,"contacts":[{overrides}]}}"#)
}

fn base_row() -> String {
    r#"{"id":"close","prop_id":"box","grip":"handle","actor_id":"pip","hand":"near","t0":0.25,"t1":0.5,"offset":[3,4],"reach_margin":90}"#.into()
}

fn dense(count: usize) -> String {
    let rows = (0..count)
        .map(|i| {
            format!(
                r#"{{"id":"c{i}","prop_id":"box","grip":"handle","actor_id":"pip","hand":"near","t0":{},"t1":{},"offset":[0,0],"reach_margin":1}}"#,
                i as f64 / 512.,
                (i + 1) as f64 / 512.
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    row(&rows)
}

#[test]
fn contacts_sidecar_parses_and_rejects_out_of_bounds_documents() {
    let document = Contacts::from_json(CONTACTS.as_bytes(), 1.).unwrap();
    assert_eq!(document.duration(), 1.);
    let rows = document.effective();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].contact.id, "close");
    assert_eq!(rows[0].contact.prop_id, "box");
    assert_eq!(rows[0].contact.grip, "handle");
    assert_eq!(rows[0].contact.actor_id, "pip");
    assert_eq!(rows[0].contact.hand, Hand::Near);
    assert_eq!(rows[0].contact.t0, 0.25);
    assert_eq!(rows[0].contact.t1, 0.5);
    assert_eq!(rows[0].contact.offset, [3., 4.]);
    assert_eq!(rows[0].contact.reach_margin, 90.);
    assert_eq!(rows[1].contact.hand, Hand::Far);
    assert!(rows.iter().all(|row| !row.manual));

    // Canonical serialization roundtrips byte for byte, including overrides.
    assert_eq!(
        Contacts::from_json(document.to_json().as_bytes(), 1.).unwrap().to_json(),
        document.to_json()
    );
    let mut edited = Contacts::from_json(CONTACTS.as_bytes(), 1.).unwrap();
    assert!(edited.apply(Edit::Offset { id: "close", offset: [1., 1.] }).unwrap());
    assert!(edited.effective()[0].manual);
    assert_eq!(
        Contacts::from_json(edited.to_json().as_bytes(), 1.).unwrap().to_json(),
        edited.to_json()
    );
    let manual_row = format!(r#"{},"manual":true}}"#, base_row().trim_end_matches('}'));
    assert!(Contacts::from_json(row(&manual_row).as_bytes(), 1.).unwrap().effective()[0].manual);

    let reject = |text: &str, error: &str| {
        let failure = Contacts::from_json(text.as_bytes(), 1.).err().map(|e| e.to_string());
        assert_eq!(failure.as_deref(), Some(error), "{text}");
    };
    reject(&row(&base_row()).replace("\"version\":1", "\"version\":2"), "unsupported contacts version");
    reject(&row(&base_row().replace("\"t1\":0.5", "\"t1\":1.25")), "contact time outside scene duration");
    reject(&row(&base_row().replace("\"t0\":0.25", "\"t0\":-0.25")), "contact time outside scene duration");
    reject(&row(&base_row().replace("\"t1\":0.5", "\"t1\":0.25")), "contact interval must be nonempty");
    reject(&row(&base_row().replace("\"t0\":0.25", "\"t0\":0.6")), "contact interval must be nonempty");
    reject(&row(&base_row().replace("\"hand\":\"near\"", "\"hand\":\"left\"")), "unknown contacts hand");
    reject(&row(&base_row().replace("\"id\":\"close\"", "\"id\":\"\"")), "invalid contact ID");
    reject(&row(&base_row().replace("\"id\":\"close\"", &format!("\"id\":\"{}\"", "a".repeat(65)))), "invalid contact ID");
    reject(&row(&base_row().replace("\"grip\":\"handle\"", "\"grip\":\"\"")), "invalid contact ID");
    reject(&row(&base_row().replace("\"t0\":0.25", "\"t0\":1e999")), "contact time must be finite");
    reject(&row(&base_row().replace("\"offset\":[3,4]", "\"offset\":[1e999,0]")), "contact offset must be finite");
    reject(&row(&base_row().replace("\"reach_margin\":90", "\"reach_margin\":-1")), "contact reach margin must be nonnegative");
    reject(&dense(257).as_str(), "contacts document exceeds 256 contacts");
    reject(&row(&format!("{}}}", base_row())), "invalid contacts JSON");
    reject(&row(&base_row().replace("\"grip\":", "\"grasp\":")), "invalid contacts JSON");
    reject(&row(&format!("{},", base_row())), "invalid contacts JSON");
    reject(&row(r#"[{"id":"close"}]"#), "invalid contacts JSON");
    reject("{\"version\":1,\"contacts\":[],\"extra\":1}", "invalid contacts JSON");
    assert_eq!(Contacts::from_json(dense(256).as_bytes(), 1.).unwrap().effective().len(), 256);
}

#[test]
fn drag_moves_and_edges_trim_with_frame_snapping_and_continuity() {
    let graph = Graph::parse(SCENE.as_bytes()).unwrap();
    let ws = Workspace::new(&graph).unwrap();
    let ruler = ws.ruler(1084.);
    let fps = 24.;
    let close = ContactState { contact: contact("close", 0.25, 0.5), manual: false };
    let far = ContactState { contact: contact("far", 0.5, 0.75), manual: false };
    let rows = vec![close.clone(), far.clone()];

    // Bars map the interval onto the ruler and hit tests find zones.
    assert_eq!(lane::bar(ruler, &close.contact), (ruler.time_x(0.25), ruler.time_x(0.5)));
    let mid = (ruler.time_x(0.25) + ruler.time_x(0.5)) / 2.;
    assert_eq!(lane::hit(ruler, &rows, mid), Some((0, lane::Zone::Body)));
    assert_eq!(lane::hit(ruler, &rows, ruler.time_x(0.25) + 1.), Some((0, lane::Zone::Start)));
    assert_eq!(lane::hit(ruler, &rows, ruler.time_x(0.5) - 1.), Some((0, lane::Zone::End)));
    assert_eq!(lane::hit(ruler, &rows, ruler.time_x(0.75) + 1.), None);
    assert_eq!(lane::hit(ruler, &rows, ruler.time_x(0.6)), Some((1, lane::Zone::Body)));

    // A body drag moves both ends together, preserving the span in whole frames.
    let (t0, t1) = lane::move_target(ruler, &close.contact, 24.).unwrap();
    assert_eq!((t0 * fps, t1 * fps), (7., 13.));
    assert_eq!(((t1 - t0) * fps).round(), 6.);
    let (t0, t1) = lane::move_target(ruler, &close.contact, -400.).unwrap();
    assert_eq!((t0, t1), (0., 6. / fps));
    let (t0, t1) = lane::move_target(ruler, &close.contact, 500.).unwrap();
    assert_eq!((t0, t1), (18. / fps, 1.));
    assert!(lane::move_target(ruler, &close.contact, 1.).is_none());

    // Edge drags trim one end, never inverting or leaving the scene.
    let (t0, t1) = lane::trim_target(ruler, &close.contact, lane::Zone::Start, ruler.frame_x(2));
    assert_eq!((t0 * fps, t1 * fps), (2., 12.));
    let (t0, t1) = lane::trim_target(ruler, &close.contact, lane::Zone::End, ruler.frame_x(20));
    assert_eq!((t0 * fps, t1 * fps), (6., 20.));
    let (t0, t1) = lane::trim_target(ruler, &close.contact, lane::Zone::Start, ruler.frame_x(15));
    assert_eq!((t0 * fps, t1 * fps), (11., 12.));
    let (t0, t1) = lane::trim_target(ruler, &far.contact, lane::Zone::End, ruler.x(1.));
    assert_eq!((t0 * fps, t1 * fps), (12., 23.));
    let (t0, t1) = lane::trim_target(ruler, &close.contact, lane::Zone::End, ruler.frame_x(1));
    assert_eq!((t0 * fps, t1 * fps), (6., 7.));

    // Clicks select and seek inside the interval.
    assert_eq!(lane::seek_frame(ruler, &close.contact, ruler.frame_x(9)), 9);
    assert_eq!(lane::seek_frame(ruler, &close.contact, ruler.time_x(0.25) - 5.), 6);
    assert_eq!(lane::seek_frame(ruler, &close.contact, ruler.time_x(0.5) + 5.), 11);
    let moved = ContactState { contact: Contact { t0: 18. / fps, t1: 1., ..contact("close", 0., 0.) }, manual: false };
    assert_eq!(lane::seek_frame(ruler, &moved.contact, ruler.x(1.)), 23);
}

#[test]
fn offset_warnings_flag_only_offsets_beyond_the_reach_margin() {
    let mut close = contact("close", 0.25, 0.5);
    close.reach_margin = 5.;
    close.offset = [3., 4.];
    assert!(!close.exceeds_reach());
    close.offset = [3., 4.0001];
    assert!(close.exceeds_reach());
    close.offset = [-3., -4.0001];
    assert!(close.exceeds_reach());
    close.offset = [0., 0.];
    assert!(!close.exceeds_reach());
}

#[test]
fn contact_edits_undo_and_redo_in_a_session_scoped_stack() {
    let fixture = Fixture::new(Some(CONTACTS));
    let opened = OpenedProject::open(&fixture.source).unwrap();
    let mut ws = opened.workspace().unwrap();
    let original = ws.contacts().unwrap().to_json();
    assert!(ws.duration() == 1.);

    assert!(ws.edit_contacts(Edit::Offset { id: "close", offset: [1., 2.] }).unwrap());
    let shifted = ws.contacts().unwrap().to_json();
    assert!(ws.edit_contacts(Edit::Time { id: "far", t0: 0.5, t1: 0.625 }).unwrap());
    let trimmed = ws.contacts().unwrap().to_json();
    assert_ne!(&*shifted, original.as_str());
    assert_ne!(&*trimmed, shifted.as_str());

    assert!(ws.undo_contacts());
    assert_eq!(ws.contacts().unwrap().to_json(), shifted);
    assert!(ws.undo_contacts());
    assert_eq!(ws.contacts().unwrap().to_json(), original);
    assert!(!ws.undo_contacts());
    assert_eq!(ws.contacts().unwrap().to_json(), original);
    assert!(ws.redo_contacts());
    assert_eq!(ws.contacts().unwrap().to_json(), shifted);
    assert!(ws.redo_contacts());
    assert_eq!(ws.contacts().unwrap().to_json(), trimmed);

    // Rejected edits leave the document and both stacks intact.
    let before = ws.contacts().unwrap().to_json();
    assert!(ws.edit_contacts(Edit::Time { id: "far", t0: 0.75, t1: 0.5 }).is_err());
    assert!(ws.edit_contacts(Edit::Offset { id: "ghost", offset: [0., 0.] }).is_err());
    assert_eq!(ws.contacts().unwrap().to_json(), before);
    // Rejected edits left the stacks intact and usable in both directions.
    assert!(ws.undo_contacts());
    assert_eq!(ws.contacts().unwrap().to_json(), shifted);
    assert!(ws.redo_contacts());
    assert_eq!(ws.contacts().unwrap().to_json(), before);

    // The contacts stack never touches the graph adjustment history.
    assert_eq!(ws.history_availability(), (false, false));
    ws.preview.toggle(Duration::ZERO);
    assert!(ws.edit_contacts(Edit::Offset { id: "close", offset: [9., 9.] }).is_err());
    ws.preview.toggle(Duration::ZERO);
    assert_eq!(ws.contacts().unwrap().to_json(), before);

    // History is session-only: a saved copy reopens without undo or redo.
    let copy = opened.save_copy(&ws).unwrap();
    let reopened = OpenedProject::open(&copy).unwrap();
    let mut saved = reopened.workspace().unwrap();
    assert_eq!(saved.contacts().unwrap().to_json(), trimmed);
    assert!(!saved.undo_contacts());
    assert!(!saved.redo_contacts());
}

#[test]
fn regenerate_replaces_generated_contacts_and_keeps_manual_ones() {
    let fixture = Fixture::new(Some(CONTACTS));
    let opened = OpenedProject::open(&fixture.source).unwrap();
    let mut ws = opened.workspace().unwrap();
    assert!(ws.edit_contacts(Edit::Offset { id: "close", offset: [7., 1.] }).unwrap());
    let corrected = ws.contacts().unwrap().to_json();

    let proposal = Contacts::from_json(PROPOSAL.as_bytes(), 1.).unwrap();
    let generated = proposal.effective().iter().map(|row| row.contact.clone()).collect();
    assert!(ws.edit_contacts(Edit::Regenerate(generated)).unwrap());
    let rows = ws.contacts().unwrap().effective();
    assert_eq!(rows.iter().map(|row| row.contact.id.as_str()).collect::<Vec<_>>(), ["close", "far", "extra"]);
    assert!(rows[0].manual);
    assert_eq!(rows[0].contact.offset, [7., 1.]);
    assert_eq!(rows[0].contact.t0, 0.25);
    assert_eq!(rows[1].contact.t1, 0.8125);
    assert!(!rows[1].manual && !rows[2].manual);
    let regenerated = ws.contacts().unwrap().to_json();
    assert_ne!(regenerated, corrected);

    // Undo/redo covers regeneration like any other contacts edit.
    assert!(ws.undo_contacts());
    assert_eq!(ws.contacts().unwrap().to_json(), corrected);
    assert!(ws.redo_contacts());
    assert_eq!(ws.contacts().unwrap().to_json(), regenerated);

    // The same proposal is a no-op and never enters history.
    let proposal = Contacts::from_json(PROPOSAL.as_bytes(), 1.).unwrap();
    let generated = proposal.effective().iter().map(|row| row.contact.clone()).collect();
    assert!(!ws.edit_contacts(Edit::Regenerate(generated)).unwrap());
    assert_eq!(ws.contacts().unwrap().to_json(), regenerated);
    assert!(ws.undo_contacts());
    assert_eq!(ws.contacts().unwrap().to_json(), corrected);
    assert!(ws.redo_contacts());
    assert_eq!(ws.contacts().unwrap().to_json(), regenerated);

    // Out-of-bounds proposals are rejected without touching the document.
    let dense = Contacts::from_json(dense(257).as_bytes(), 1.);
    assert!(dense.is_err());
    let document = ws.contacts().unwrap().to_json();
    assert!(ws.edit_contacts(Edit::Regenerate(vec![contact("", 0., 0.5)])).is_err());
    assert_eq!(ws.contacts().unwrap().to_json(), document);
}

#[test]
fn save_copy_preserves_contacts_and_overrides_byte_for_byte() {
    let fixture = Fixture::new(Some(CONTACTS));
    let opened = OpenedProject::open(&fixture.source).unwrap();
    let mut ws = opened.workspace().unwrap();
    assert!(ws.edit_contacts(Edit::Offset { id: "close", offset: [120., -4.] }).unwrap());
    assert!(ws.edit_contacts(Edit::Time { id: "far", t0: 0.5416666666666666, t1: 0.75 }).unwrap());
    let session = ws.contacts().unwrap().to_json();

    let copy = opened.save_copy(&ws).unwrap();
    assert_eq!(fs::read(copy.join("contacts.json")).unwrap(), session.as_bytes());
    assert_eq!(fs::read(copy.join("graph.json")).unwrap(), SCENE.as_bytes());
    let reopened = OpenedProject::open(&copy).unwrap();
    let reopened = reopened.workspace().unwrap();
    assert_eq!(reopened.contacts().unwrap().to_json(), session);
    assert!(reopened.contacts().unwrap().effective()[0].manual);
    assert_eq!(fs::read(fixture.source.join("contacts.json")).unwrap(), CONTACTS.as_bytes());
    assert_eq!(fs::read(fixture.source.join("graph.json")).unwrap(), SCENE.as_bytes());
    assert_eq!(fs::read_dir(&fixture.root).unwrap().count(), 2);
}

#[test]
fn a_stale_contacts_sidecar_rejects_save_without_publishing() {
    let fixture = Fixture::new(Some(CONTACTS));
    let opened = OpenedProject::open(&fixture.source).unwrap();
    let ws = opened.workspace().unwrap();

    let path = fixture.source.join("contacts.json");
    let modified = fs::metadata(&path).unwrap().modified().unwrap();
    fs::File::open(&path).unwrap().set_modified(modified + Duration::from_secs(2)).unwrap();
    // Like dialogue scores, a recognized sidecar is compared by content: a
    // metadata-only touch must not strand the session (v0.10 precedent).
    let copy = opened.save_copy(&ws).unwrap();
    assert_eq!(fs::read(copy.join("contacts.json")).unwrap(),
               ws.contacts().unwrap().to_json().into_bytes());
    assert_eq!(fs::read(&path).unwrap(), CONTACTS.as_bytes());
    assert_eq!(fs::read_dir(&fixture.root).unwrap().count(), 2);

    fs::write(&path, "DRAFT").unwrap();
    assert_eq!(opened.save_copy(&ws).unwrap_err().to_string(), CHANGED);
    assert_eq!(fs::read(&path).unwrap(), b"DRAFT");
    assert_eq!(fs::read_dir(&fixture.root).unwrap().count(), 2);

    // An unparsable sidecar cannot even open.
    fs::write(&path, "{\"version\":1,\"contacts\":[{\"id\":\"broken\"}]}").unwrap();
    let failure = OpenedProject::open(&fixture.source)
        .and_then(|project| project.workspace().map(|_| ()))
        .err()
        .unwrap()
        .to_string();
    assert!(failure.ends_with("invalid contacts.json: invalid contacts JSON"), "{failure}");
    assert_eq!(fs::read_dir(&fixture.root).unwrap().count(), 2);
}

#[test]
fn legacy_projects_without_a_sidecar_stay_unchanged() {
    let fixture = Fixture::new(None);
    let opened = OpenedProject::open(&fixture.source).unwrap();
    let mut ws = opened.workspace().unwrap();
    assert!(ws.contacts().is_none());
    assert!(!ws.edit_contacts(Edit::Offset { id: "close", offset: [0., 0.] }).unwrap());
    assert!(!ws.undo_contacts() && !ws.redo_contacts());

    let copy = opened.save_copy(&ws).unwrap();
    assert!(!copy.join("contacts.json").exists());
    let reopened = OpenedProject::open(&copy).unwrap();
    let reopened = reopened.workspace().unwrap();
    assert!(reopened.contacts().is_none());
    assert_eq!(fs::read(fixture.source.join("graph.json")).unwrap(), SCENE.as_bytes());
    assert_eq!(fs::read_dir(&fixture.root).unwrap().count(), 2);

    // A sidecar that appears after open blocks Save Copy like dialogue.
    fs::write(fixture.source.join("contacts.json"), CONTACTS).unwrap();
    assert_eq!(opened.save_copy(&ws).unwrap_err().to_string(), CHANGED);
    assert_eq!(fs::read(fixture.source.join("contacts.json")).unwrap(), CONTACTS.as_bytes());
    assert_eq!(fs::read_dir(&fixture.root).unwrap().count(), 2);
}

#[test]
fn byte_identical_sidecar_keeps_pending_edits_savable() {
    for replace in [false, true] {
        let fixture = Fixture::new(Some(CONTACTS));
        let opened = OpenedProject::open(&fixture.source).unwrap();
        let mut ws = opened.workspace().unwrap();
        assert!(ws.edit_contacts(Edit::Offset { id: "close", offset: [4., 0.] }).unwrap());
        let expected = ws.contacts().unwrap().to_json();
        let path = fixture.source.join("contacts.json");
        if replace {
            let other = fixture.source.join("replacement");
            fs::write(&other, CONTACTS).unwrap();
            fs::rename(other, &path).unwrap();
        } else {
            let file = fs::File::open(&path).unwrap();
            let modified = file.metadata().unwrap().modified().unwrap();
            file.set_modified(modified + std::time::Duration::from_secs(2)).unwrap();
        }
        let copy = opened.save_copy(&ws).unwrap();
        let reopened = OpenedProject::open(&copy).unwrap();
        assert_eq!(reopened.workspace().unwrap().contacts().unwrap().to_json(), expected);
        assert_eq!(fs::read(&path).unwrap(), CONTACTS.as_bytes());

        // Different content, even at the same length, is still a conflict.
        let altered = CONTACTS.replace("\"close\"", "\"closX\"");
        assert_eq!(altered.len(), CONTACTS.len());
        fs::write(&path, &altered).unwrap();
        assert_eq!(opened.save_copy(&ws).unwrap_err().to_string(), CHANGED);
        assert_eq!(fs::read(&path).unwrap(), altered.as_bytes());
    }
}
