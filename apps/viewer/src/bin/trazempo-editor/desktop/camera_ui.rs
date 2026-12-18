//! Screen-space guides on a passive AppKit view, separate from the scene bitmap.
use super::*;

define_class!(
    #[unsafe(super(NSView))]
    #[name = "TrazempoCameraGuides"]
    #[thread_kind = MainThreadOnly]
    #[ivars = Cell<Option<[Rect; 8]>>]
    pub(super) struct Guides;

    impl Guides {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool { true }

        #[unsafe(method_id(hitTest:))]
        fn hit_test(&self, _: NSPoint) -> Option<Retained<NSView>> { None }

        #[unsafe(method(drawRect:))]
        fn draw(&self, _: NSRect) {
            if let Some(rules) = self.ivars().get() {
                for (i, rule) in rules.into_iter().enumerate() {
                    fill(if i < 4 { TEXT } else { MUTED }, rule);
                }
            }
        }
    }
);

impl Guides {
    pub(super) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Cell::new(None));
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: rect([0.; 4])] };
        view.setHidden(true);
        view
    }

    pub(super) fn arrange(&self, width: f64, height: f64, view: &ViewTransform) {
        self.setFrame(rect([0., 0., width, height]));
        self.ivars().set(view.framing_guides());
        self.setNeedsDisplay(true);
    }
}
