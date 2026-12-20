//! Scrollable ordered shot blocks. The ruler above them seeks in exact global frames.
use super::{SELECT_SHOT, SequenceView, native::*};
use objc2::{MainThreadOnly, class, msg_send, rc::Retained};
use objc2_app_kit::{NSControl, NSTextField, NSView};
use objc2_foundation::{NSRect, NSString};
use trazempo_pose::sequence::{Sequence, TransitionKind};

struct Block {
    button: Retained<NSControl>,
    detail: Retained<NSTextField>,
}

pub(super) struct Timeline {
    pub(super) scroll: Retained<NSView>,
    body: Retained<NSView>,
    blocks: Vec<Block>,
}

impl Timeline {
    pub(super) fn new(root: &SequenceView, count: usize) -> Self {
        let body = NSView::initWithFrame(NSView::alloc(root.mtm()), NSRect::ZERO);
        let scroll: Retained<NSView> = unsafe { msg_send![class!(NSScrollView), new] };
        unsafe {
            let _: () = msg_send![&scroll, setDrawsBackground: false];
            let _: () = msg_send![&scroll, setHasHorizontalScroller: true];
            let _: () = msg_send![&scroll, setAutohidesScrollers: true];
            let _: () = msg_send![&scroll, setDocumentView: &*body];
        }
        root.addSubview(&scroll);
        let blocks = (0..count)
            .map(|index| Block {
                button: button(root, &body, "", "Select shot", SELECT_SHOT + index as isize),
                detail: label(&body, "", 11., MUTED),
            })
            .collect();
        Self {
            scroll,
            body,
            blocks,
        }
    }

    pub(super) fn sync(&self, sequence: &Sequence, selected: usize, reveal: bool) {
        let clock = sequence.clock();
        let mut x = 0.;
        for (index, (block, shot)) in self.blocks.iter().zip(sequence.shots()).enumerate() {
            let selected = index == selected;
            let start = clock.shot_start(index).expect("validated timeline shot");
            let end = start + u64::from(shot.out_frame() - shot.in_frame()) - 1;
            let transition = shot.transition().map_or_else(String::new, |transition| {
                let kind = match transition.kind {
                    TransitionKind::Dissolve => "Dissolve",
                    TransitionKind::FadeBlack => "Fade to Black",
                };
                format!(" · {kind} {}f", transition.frames)
            });
            let name = format!("{} · {}", index + 1, shot.id());
            let detail = format!("{start}–{end}{transition}");
            let title = NSString::from_str(&if selected {
                format!("✓ {name}")
            } else {
                name.clone()
            });
            let help = NSString::from_str(&format!(
                "{name}, global frames {detail}{}",
                if selected { ", selected" } else { "" }
            ));
            let width = (name.len().max(detail.len()) as f64 * 8. + 34.).max(148.);
            unsafe {
                let _: () = msg_send![&block.button, setTitle: &*title];
                let _: () = msg_send![&block.button, setAccessibilityLabel: &*help];
            }
            block.button.setToolTip(Some(&help));
            block.button.setFrame(rect(x, 31., width, 32.));
            text(&block.detail, &detail);
            block.detail.setFrame(rect(x + 9., 14., width - 16., 17.));
            block
                .detail
                .setTextColor(Some(&color(if selected { MINT } else { MUTED })));
            x += width + 4.;
        }
        self.body.setFrameSize(rect(0., 0., x, 66.).size);
        if reveal && let Some(block) = self.blocks.get(selected) {
            self.body.scrollRectToVisible(block.button.frame());
        }
    }
}
