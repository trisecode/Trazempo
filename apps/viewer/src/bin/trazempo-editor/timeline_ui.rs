//! Native transport and a lightweight ruler with fixed per-property lanes.
use super::*;
use crate::workspace::{
    properties::{PROPERTIES, property_name},
    timeline::Ruler,
};
use std::cell::RefCell;

const GOLD: u32 = 0xffcc84;
const RULER_Y: f64 = 76.;
const LANE_Y: f64 = 80.;
const LANE_HEIGHT: f64 = 20.;

pub(super) struct Timeline {
    ruler: Cell<Ruler>,
    last: u32,
    fps: u32,
    marks: Vec<(u32, Retained<NSTextField>)>,
    play: Retained<NSControl>,
    counter: Retained<NSTextField>,
    hint: Retained<NSTextField>,
    properties: [Retained<NSTextField>; PROPERTIES.len()],
    status: Cell<(u32, bool)>,
    selected: Cell<Option<usize>>,
    // Each source occupies its own subrow, including keys at the same time.
    keys: RefCell<Vec<(usize, f64, bool)>>,
}

define_class!(
    #[unsafe(super(NSView))]
    #[name = "TrazempoTimelineView"]
    #[thread_kind = MainThreadOnly]
    #[ivars = OnceCell<Timeline>]
    pub(super) struct TimelineView;

    impl TimelineView {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool { true }

        #[unsafe(method(drawRect:))]
        fn draw(&self, _: NSRect) { self.paint(); }
    }
);

impl TimelineView {
    pub fn new(root: &EditorView, ws: &Workspace, fps: u32) -> Retained<Self> {
        let view: Retained<Self> = unsafe {
            msg_send![super(Self::alloc(root.mtm()).set_ivars(OnceCell::new())), initWithFrame: rect([0.; 4])]
        };
        label(&view, "TIMELINE", [16., 13., 80., 19.], 11., MINT);
        let mut play = None;
        for (tag, (title, name)) in [
            ("Back 1", "Previous frame"),
            ("Play", "Play or pause"),
            ("Next 1", "Next frame"),
        ]
        .into_iter()
        .enumerate()
        {
            let control = button(root, title, name, sel!(changeTransport:));
            control.setTag(tag as isize);
            control.setFrame(rect([100. + tag as f64 * 80., 8., 78., 28.]));
            view.addSubview(&control);
            if tag == 1 {
                play = Some(control);
            }
        }
        let last = ws.preview.frame_count() - 1;
        let counter = label(&view, "", [355., 13., 203., 19.], 12., TEXT);
        set_counter(&counter, 0, last, fps);
        label(
            &view,
            "■ Generated (upper)",
            [563., 13., 128., 19.],
            11.,
            MINT,
        );
        label(
            &view,
            "▬ Adjustments (lower)",
            [695., 13., 139., 19.],
            11.,
            GOLD,
        );
        let hint = label(
            &view,
            "Select a layer to see its property tracks.",
            [16., 90., 415., 20.],
            12.,
            MUTED,
        );
        let properties = std::array::from_fn(|i| {
            let field = label(
                &view,
                property_name(PROPERTIES[i]),
                [16., lane_y(i) + 1., 68., 18.],
                11.,
                MUTED,
            );
            field.setHidden(true);
            field
        });
        let marks = (0..last)
            .step_by(last.div_ceil(6).max(1) as usize)
            .chain([last])
            .map(|frame| (frame, label(&view, &frame.to_string(), [0.; 4], 11., MUTED)))
            .collect();
        let _ = view.ivars().set(Timeline {
            ruler: Cell::new(ws.ruler(0.)),
            last,
            fps,
            marks,
            play: play.unwrap(),
            counter,
            hint,
            properties,
            status: Cell::new((0, false)),
            selected: Cell::new(None),
            keys: RefCell::new(Vec::new()),
        });
        root.addSubview(&view);
        view
    }

    pub fn arrange(&self, frame: Rect) {
        let ui = self.ivars().get().unwrap();
        self.setFrame(rect(frame));
        let mut ruler = ui.ruler.get();
        ruler.resize(frame[2]);
        ui.ruler.set(ruler);
        for (frame, label) in &ui.marks {
            label.setFrame(rect([ruler.frame_x(*frame) - 6., 42., 48., 17.]));
        }
        self.setNeedsDisplay(true);
    }

    pub fn ruler_hit(&self, y: f64) -> bool {
        (39. ..LANE_Y).contains(&(y - self.frame().origin.y))
    }

    pub fn update(&self, frame: u32, playing: bool) {
        let ui = self.ivars().get().unwrap();
        let (previous, was_playing) = ui.status.replace((frame, playing));
        if previous != frame {
            set_counter(&ui.counter, frame, ui.last, ui.fps);
            self.setNeedsDisplay(true);
        }
        if was_playing != playing {
            let title = if playing {
                ns_string!("Pause")
            } else {
                ns_string!("Play")
            };
            unsafe {
                let _: () = msg_send![&ui.play, setTitle: title];
            }
        }
    }

    pub fn sync_lanes(&self, ws: &Workspace) {
        let ui = self.ivars().get().unwrap();
        let selected = ws.selected_row();
        if ui.selected.replace(selected).is_none() && selected.is_none() {
            return;
        }
        ui.hint.setHidden(selected.is_some());
        for field in &ui.properties {
            field.setHidden(selected.is_none());
        }
        let mut keys = ui.keys.borrow_mut();
        keys.clear();
        if let Some(lanes) = ws.lanes() {
            for (i, lane) in lanes.iter().enumerate() {
                keys.extend(lane.generated.iter().map(|key| (i, key.0, false)));
                keys.extend(lane.adjusted.iter().map(|key| (i, key.0, true)));
            }
        }
        self.setNeedsDisplay(true);
    }

    fn paint(&self) {
        let Some(ui) = self.ivars().get() else { return };
        let ruler = ui.ruler.get();
        let (left, width) = (ruler.x(0.), ruler.x(1.) - ruler.x(0.));
        fill(EDGE, [left, RULER_Y, width, 1.]);
        for frame in (0..=ui.last).step_by(ui.last.div_ceil(96).max(1) as usize) {
            fill(EDGE, [ruler.frame_x(frame), RULER_Y - 5., 1., 5.]);
        }
        for (frame, _) in &ui.marks {
            fill(MUTED, [ruler.frame_x(*frame), RULER_Y - 13., 1., 13.]);
        }
        if ui.selected.get().is_some() {
            for i in 0..PROPERTIES.len() {
                fill(EDGE, [left, lane_y(i) + LANE_HEIGHT - 1., width, 1.]);
            }
        }
        let x = ruler.frame_x(ui.status.get().0);
        let bottom = if ui.selected.get().is_some() {
            lane_y(PROPERTIES.len())
        } else {
            LANE_Y
        };
        fill(TEXT, [x, RULER_Y - 16., 1., bottom - RULER_Y + 16.]);
        fill(TEXT, [x - 3., RULER_Y - 16., 7., 4.]);
        for &(i, time, adjusted) in ui.keys.borrow().iter() {
            let (y, w, h, rgb) = if adjusted {
                (12., 8., 4., GOLD)
            } else {
                (3., 6., 6., MINT)
            };
            fill(rgb, [ruler.x(time) - w * 0.5, lane_y(i) + y, w, h]);
        }
    }
}

fn lane_y(i: usize) -> f64 {
    LANE_Y + i as f64 * LANE_HEIGHT
}

fn set_counter(label: &NSTextField, frame: u32, last: u32, fps: u32) {
    let value = NSString::from_str(&format!("Frame {frame} / {last}   ·   {fps} fps"));
    label.setStringValue(&value);
    label.setToolTip(None);
}
