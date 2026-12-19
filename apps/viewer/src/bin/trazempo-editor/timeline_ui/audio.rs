//! Native timeline footer. One placement per row keeps overlaps independently selectable.
use super::*;
use crate::workspace::timeline::{AUDIO_HANDLE_WIDTH, AudioLanes};
use objc2_app_kit::NSRectFillList;
use std::ptr::NonNull;
use trazempo_pose::audio_project::{AudioDocument, AudioEdit, ClipStart, PlacementId, WaveformPeak};

const HEADER: f64 = 31.;
const ROW: f64 = 22.;
const ROWS: usize = 3;
const WAVE: u32 = 0x365448;
pub const HEIGHT: f64 = HEADER + ROW * (ROWS + 1) as f64 + 4.;

#[derive(Clone, Copy)]
pub(in crate::desktop) enum Action {
    Undo,
    Redo,
    Page(bool),
    Drag { row: usize, from: f64, to: f64 },
    Event { row: usize, x: f64 },
    Dialogue(dialogue::Command),
}

impl Action {
    pub(in crate::desktop) fn from_sender(sender: &NSControl) -> Option<Self> {
        Some(match sender.tag() {
            0 => Self::Undo,
            1 => Self::Redo,
            2 => Self::Page(false),
            3 => Self::Page(true),
            _ => Self::Dialogue(dialogue::Command::from_sender(sender)?),
        })
    }
}

pub(in crate::desktop) enum Pointer {
    Miss,
    Consumed,
    Commit(Action),
}

#[derive(Clone, Copy)]
struct Drag {
    row: usize,
    from: f64,
}

pub(super) struct AudioUi {
    document: RefCell<AudioDocument>,
    first: Cell<usize>,
    selected: Cell<Option<usize>>,
    drag: Cell<Option<Drag>>,
    waves: RefCell<[Waveform; ROWS]>,
    labels: [Retained<NSTextField>; ROWS],
    note: Retained<NSTextField>,
    paging: [Retained<NSControl>; 2],
    dialogue: Option<dialogue::DialogueUi>,
}

impl AudioUi {
    pub fn new(root: &EditorView, view: &TimelineView, ws: &Workspace) -> Option<Self> {
        let document = ws.audio_document()?;
        AudioLanes::new(Some(document))?;
        let top = top();
        label(view, "AUDIO", [16., top + 8., 55., 17.], 11., MINT);
        label(view, "Events", [16., top + HEADER + 2., 65., 18.], 11., GOLD);
        let controls = [
            ("Undo Audio", "Undo the last audio edit", 84., 100.),
            ("Redo Audio", "Redo the last undone audio edit", 186., 100.),
            ("Prev Rows", "Show previous audio placements", 298., 93.),
            ("Next Rows", "Show next audio placements", 393., 93.),
        ].map(|(title, name, x, w)| {
            let btn = button(root, title, name, sel!(audioTimelineCommand:));
            btn.setFrame(rect([x, top + 2., w, 26.]));
            view.addSubview(&btn);
            btn
        });
        for (tag, control) in controls.iter().enumerate() {
            control.setTag(tag as isize);
        }
        let [_, _, prev, next] = controls;
        let ui = Self {
            document: RefCell::new(document.clone()),
            first: Cell::new(0),
            selected: Cell::new(None),
            drag: Cell::new(None),
            waves: RefCell::new(std::array::from_fn(|_| Waveform::default())),
            labels: std::array::from_fn(|row| label(view, "", [16., row_y(row) + 2., 66., 18.], 11., MUTED)),
            note: label(view, "", [494., top + 7., 331., 19.], 11., TEXT),
            paging: [prev, next],
            dialogue: ws.dialogue().map(|_| dialogue::DialogueUi::new(root, view, top + HEIGHT - 4.)),
        };
        ui.reload_page();
        ui.sync_dialogue(ws, ws.ruler(0.));
        ui.selection_note();
        Some(ui)
    }

    pub fn height(&self) -> f64 {
        HEIGHT + self.dialogue.as_ref().map_or(0., |_| dialogue::HEIGHT)
    }

    pub fn sync(&self, ws: &Workspace, ruler: Ruler) {
        if let Some(document) = ws.audio_document() {
            self.document.replace(document.clone());
            self.reload_page();
            self.sync_dialogue(ws, ruler);
        }
    }

    fn sync_dialogue(&self, ws: &Workspace, ruler: Ruler) {
        if let Some(dialogue) = &self.dialogue {
            dialogue.sync(ws, ruler, self.document.borrow().placements().skip(self.first.get()).take(ROWS));
        }
    }

    pub fn update_dialogue_mode(&self, ws: &Workspace, ruler: Ruler) -> bool {
        self.dialogue.as_ref().is_some_and(|dialogue| dialogue.update_mode(ws, ruler))
    }

    fn reload_page(&self) {
        let document = self.document.borrow();
        let lanes = AudioLanes::new(Some(&document)).expect("mounted audio placements");
        let first = self.first.get();
        self.paging[0].setEnabled(first > 0);
        self.paging[1].setEnabled(first + ROWS < lanes.placements().count());
        let mut placements = lanes.placements().skip(first);
        for (row, (label, wave)) in self.labels.iter().zip(self.waves.borrow_mut().iter_mut()).enumerate() {
            if let Some(clip) = placements.next() {
                let (id, suffix) = match clip.id {
                    PlacementId::Clip(id) => (id, ""),
                    PlacementId::Binding(id) => (id, " · bound"),
                };
                label.setStringValue(&NSString::from_str(id));
                label.setToolTip(Some(&NSString::from_str(&format!("{} / {id}{suffix}", clip.track_id))));
                wave.replace_peaks(lanes.waveform(first + row));
            } else {
                label.setStringValue(ns_string!(""));
                label.setToolTip(None);
                wave.replace_peaks(Vec::new());
            }
        }
    }

    pub fn feedback(&self, message: &str) {
        let text = NSString::from_str(message);
        self.note.setStringValue(&text);
        self.note.setToolTip(Some(&text));
    }

    fn selection_note(&self) {
        let document = self.document.borrow();
        let selected = self.selected.get().and_then(|row| document.placements().nth(row));
        match selected.map(|clip| clip.id) {
            None => self.feedback("Select a clip. Drag its body or edges."),
            Some(PlacementId::Clip(id)) => self.feedback(&format!("{id} · drag to frame snap or click an event")),
            Some(PlacementId::Binding(id)) => self.feedback(&format!("{id} · event-bound; drag edges to trim")),
        }
    }

    pub fn cancel(&self, ruler: Ruler) -> bool {
        let dialogue = self.dialogue.as_ref().is_some_and(|d| d.cancel(ruler));
        if self.drag.take().is_some() {
            self.selection_note();
            true
        } else {
            dialogue
        }
    }

    pub fn pointer(&self, ruler: Ruler, kind: NSEventType, x: f64, y: f64) -> Pointer {
        if kind == NSEventType::LeftMouseDown { self.cancel(ruler); }
        if let Some(dialogue) = &self.dialogue {
            let slot = ((y - row_y(0)) / ROW).floor();
            let row = (0. ..ROWS as f64).contains(&slot).then(|| {
                let slot = slot as usize;
                (slot, y - row_y(slot))
            });
            if let Some(pointer) = dialogue.pointer(ruler, kind, row, x) {
                return pointer;
            }
        }
        if kind != NSEventType::LeftMouseDown {
            if kind == NSEventType::LeftMouseDragged {
                let Some(drag) = self.drag.get() else { return Pointer::Miss };
                self.drag_note(ruler, drag, x);
                return Pointer::Consumed;
            }
            return self.drag.take().map_or(Pointer::Miss, |drag| {
                Pointer::Commit(Action::Drag { row: drag.row, from: drag.from, to: x })
            });
        }
        if !(ruler.x(0.)..=ruler.x(1.)).contains(&x) {
            return Pointer::Miss;
        }
        let document = self.document.borrow();
        let lanes = AudioLanes::new(Some(&document)).expect("mounted audio placements");
        if (top() + HEADER..row_y(0)).contains(&y) {
            if let Some(marker) = lanes.marker_at(ruler, x) {
                if let Some(row) = self.selected.get().filter(|row| lanes.snap_event(ruler, *row, x).is_some()) {
                    return Pointer::Commit(Action::Event { row, x });
                }
                self.feedback(&format!("{} / {} · select a clip to snap", marker.motion_id, marker.event_id));
            }
            return Pointer::Consumed;
        }
        if !(row_y(0)..row_y(ROWS)).contains(&y) {
            return Pointer::Miss;
        }
        let row = self.first.get() + ((y - row_y(0)) / ROW) as usize;
        self.selected.set(None);
        if lanes.clip_bounds(ruler, row).is_some_and(|(left, right)| (left..=right).contains(&x)) {
            self.selected.set(Some(row));
            self.drag.set(Some(Drag { row, from: x }));
        }
        self.selection_note();
        Pointer::Consumed
    }

    fn drag_note(&self, ruler: Ruler, drag: Drag, x: f64) {
        let document = self.document.borrow();
        let lanes = AudioLanes::new(Some(&document)).expect("mounted audio placements");
        match lanes.drag(ruler, drag.row, drag.from, x) {
            Some(AudioEdit::Move { start: ClipStart::Frame { frame, .. }, .. }) => {
                self.feedback(&format!("Release to move to frame {frame}. Esc cancels."));
            }
            Some(AudioEdit::Trim { source, .. }) => {
                self.feedback(&format!("Source {}–{} samples. Esc cancels.", source.start, source.end));
            }
            _ => self.selection_note(),
        }
    }

    pub fn apply(&self, ruler: Ruler, action: Action, ws: &mut Workspace) -> RenderResult<bool> {
        self.cancel(ruler);
        match action {
            Action::Dialogue(command) => {
                let Some(dialogue) = &self.dialogue else { return Ok(false) };
                let result = dialogue.apply(ruler, command, ws);
                self.sync_dialogue(ws, ruler);
                match result {
                    Ok(changed) if matches!(command, dialogue::Command::Regenerate) => {
                        dialogue.feedback(if changed { "Proposal applied; corrections kept." } else { "Proposal matches generated marks." });
                    }
                    Ok(false) if matches!(command, dialogue::Command::Undo | dialogue::Command::Redo) => {
                        dialogue.feedback("No dialogue edit in that direction.");
                    }
                    Err(error) => { dialogue.feedback(&error.to_string()); return Ok(false); }
                    _ => {}
                }
                result
            }
            Action::Undo | Action::Redo => {
                let undo = matches!(action, Action::Undo);
                let changed = if undo { ws.undo_audio() } else { ws.redo_audio() };
                self.feedback(match (undo, changed) {
                    (true, true) => "Audio edit undone.",
                    (false, true) => "Audio edit redone.",
                    (true, false) => "No audio edit to undo.",
                    (false, false) => "No audio edit to redo.",
                });
                Ok(changed)
            }
            Action::Page(next) => {
                let count = self.document.borrow().placements().count();
                let first = self.first.get();
                if next && first + ROWS < count || !next && first >= ROWS {
                    self.first.set(if next { first + ROWS } else { first - ROWS });
                    self.selected.set(None);
                    self.reload_page();
                    self.sync_dialogue(ws, ruler);
                    self.selection_note();
                }
                Ok(false)
            }
            action => {
                let document = self.document.borrow();
                let lanes = AudioLanes::new(Some(&document)).expect("mounted audio placements");
                let edit = match action {
                    Action::Drag { row, from, to } => lanes.drag(ruler, row, from, to),
                    Action::Event { row, x } => lanes.snap_event(ruler, row, x),
                    _ => unreachable!(),
                };
                let changed = match edit {
                    Some(edit) => ws.edit_audio(edit)?,
                    None => false,
                };
                if !changed {
                    self.selection_note();
                } else if let Action::Event { x, .. } = action {
                    let marker = lanes.marker_at(ruler, x).expect("snap target");
                    self.feedback(&format!("Clip snapped to {} / {}.", marker.motion_id, marker.event_id));
                } else {
                    self.feedback("Audio edit applied.");
                }
                Ok(changed)
            }
        }
    }

    pub fn paint(&self, view: &TimelineView, ruler: Ruler, dirty: NSRect) {
        let left = ruler.x(0.);
        let right = ruler.x(1.);
        fill(EDGE, [0., top(), right + 40., 1.]);
        fill(EDGE, [left, row_y(0) - 1., right - left, 1.]);
        let document = self.document.borrow();
        let lanes = AudioLanes::new(Some(&document)).expect("mounted audio placements");
        for marker in lanes.markers() {
            let x = ruler.audio_x(marker.start);
            if x <= right {
                fill(GOLD, [x - 2., top() + HEADER + 4., 5., 5.]);
                fill(GOLD, [x, top() + HEADER + 9., 1., ROW - 9.]);
            }
        }
        let first = self.first.get();
        for (slot, wave) in self.waves.borrow_mut().iter_mut().enumerate() {
            let y = row_y(slot);
            fill(EDGE, [left, y + ROW - 1., right - left, 1.]);
            let row = first + slot;
            let Some((x, end)) = lanes.clip_bounds(ruler, row) else { continue };
            // The bounding dirty rectangle can include undamaged space between
            // old and new playheads; let AppKit reject wholly unaffected clips.
            let margin = self.dialogue.as_ref().map_or(0., |_| dialogue::MARK_REACH);
            if !view.needsToDrawRect(rect([x - margin, y, end - x + 2. * margin, ROW])) {
                continue;
            }
            let selected = self.selected.get() == Some(row);
            let ink = if selected { TEXT } else { MINT };
            fill(WAVE, [x, y + 2., end - x, ROW - 4.]);
            if let Some(p) = lanes.placements().nth(row) {
                let full_end = ruler.audio_x(p.start + (p.source.end - p.source.start)).max(end);
                wave.paint(WaveGeometry { x, end, full_end, y }, ink, dirty);
            }
            if selected {
                color(ink).setFill();
                objc2_app_kit::NSFrameRectWithWidth(rect([x, y + 2., end - x, ROW - 4.]), 1.);
                for handle in [x + AUDIO_HANDLE_WIDTH - 2., end - AUDIO_HANDLE_WIDTH + 1.] {
                    fill(ink, [handle, y + 7., 1., ROW - 14.]);
                }
            }
            if let Some(dialogue) = &self.dialogue {
                dialogue.paint(ruler, slot, y, dirty);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct WaveGeometry {
    x: f64,
    end: f64,
    full_end: f64,
    y: f64,
}

#[derive(Default)]
struct Waveform {
    peaks: Vec<WaveformPeak>,
    geometry: Option<WaveGeometry>,
    columns: Vec<NSRect>,
}

impl Waveform {
    fn replace_peaks(&mut self, peaks: Vec<WaveformPeak>) {
        self.peaks = peaks;
        self.geometry = None;
        self.columns.clear();
    }

    fn columns_for(&mut self, geometry: WaveGeometry) -> &mut [NSRect] {
        if self.geometry != Some(geometry) {
            self.rebuild(geometry);
        }
        &mut self.columns
    }

    fn paint(&mut self, geometry: WaveGeometry, ink: u32, dirty: NSRect) {
        let columns = self.columns_for(geometry);
        // Keep a column of margin for fractional drawing coordinates; AppKit
        // still clips the submitted geometry to its actual damaged regions.
        let left = dirty.origin.x - geometry.x;
        let right = left + dirty.size.width;
        let from = (left.floor() as usize).saturating_sub(1).min(columns.len());
        let to = (right.ceil() as usize).saturating_add(1).min(columns.len());
        let columns = &mut columns[from..to];
        if !columns.is_empty() {
            color(ink).setFill();
            let count = columns.len() as isize;
            // SAFETY: AppKit reads these initialized, contiguous rectangles during this draw.
            unsafe { NSRectFillList(NonNull::from(columns).cast(), count) };
        }
    }

    fn rebuild(&mut self, geometry: WaveGeometry) {
        let WaveGeometry { x, end, full_end, y } = geometry;
        self.geometry = Some(geometry);
        self.columns.clear();
        let buckets_per_point = self.peaks.len() as f64 / (full_end - x);
        let scale = f64::from(i16::MAX) / (ROW * 0.35);
        for col in 0..(end - x).ceil() as usize {
            let first = (col as f64 * buckets_per_point).floor() as usize;
            let last = (((col + 1) as f64 * buckets_per_point).ceil() as usize).min(self.peaks.len());
            if first >= last {
                break;
            }
            let (low, high) = self.peaks[first..last].iter().fold(
                (i16::MAX, i16::MIN),
                |(low, high), peak| (low.min(peak.min[0]).min(peak.min[1]), high.max(peak.max[0]).max(peak.max[1])),
            );
            let high = f64::from(high) / scale;
            let low = f64::from(low) / scale;
            let point = x + col as f64;
            self.columns.push(rect([point, y + ROW / 2. - high, (end - point).min(1.), (high - low).max(1.)]));
        }
    }
}

fn top() -> f64 {
    lane_y(PROPERTIES.len()) + 4.
}

fn row_y(slot: usize) -> f64 {
    top() + HEADER + ROW * (slot + 1) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_waveform_cache_rebuilds_after_new_peaks_and_geometry() {
        let mut waveform = Waveform::default();
        let span = WaveGeometry { x: 10., end: 12., full_end: 12., y: 100. };
        let low = WaveformPeak { min: [0; 2], max: [0; 2] };
        let loud = WaveformPeak { min: [-20_000; 2], max: [20_000; 2] };
        waveform.replace_peaks(vec![low]);
        assert_eq!(waveform.columns_for(span).len(), 2);
        assert_eq!(waveform.columns_for(span)[0].size.height, 1.0);
        waveform.replace_peaks(vec![loud]);
        assert!(waveform.columns_for(span)[0].size.height > 1.0);
        let resized = WaveGeometry { x: 20., end: 24., full_end: 24., ..span };
        assert_eq!(waveform.columns_for(resized).len(), 4);
        assert_eq!(waveform.columns_for(resized)[0].origin.x, 20.0);
        waveform.replace_peaks(Vec::new());
        assert!(waveform.columns_for(resized).is_empty());
    }
}
