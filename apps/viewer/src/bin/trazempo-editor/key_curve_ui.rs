//! Outgoing curve preset menu and cubic Bézier fields for a selected manual key.
use super::{Command, *};
use key_controls::{Popup, field, key_button};
use trazempo_pose::timeline::Curve;

const BEZIER: [f64; 4] = [0.25, 0.1, 0.25, 1.];
const CURVES: [(&str, Curve); 6] = [
    ("Linear", Curve::Linear),
    ("Hold", Curve::Hold),
    ("Ease In", Curve::EaseIn),
    ("Ease Out", Curve::EaseOut),
    ("Ease In-Out", Curve::EaseInOut),
    ("Cubic Bézier", Curve::Bezier(BEZIER)),
];

pub(super) struct CurveEditor {
    menu: Popup,
    apply: Retained<NSControl>,
    fields: [(Retained<NSTextField>, Retained<NSTextField>); 4],
}

impl CurveEditor {
    pub fn new(root: &EditorView, view: &EditorView) -> Self {
        label(view, "Outgoing", [10., 76., 65., 17.], 11., MUTED);
        let menu = Popup::new(
            root,
            view,
            "Outgoing curve",
            Command::Curve as isize,
            [77., 70., 171., 26.],
        );
        menu.items(CURVES.map(|entry| entry.0));
        let apply = key_button(
            root,
            view,
            "Apply Curve",
            "Apply the outgoing curve to the manual key",
            Command::Apply as isize,
            [253., 70., 113., 26.],
        );
        let fields = std::array::from_fn(|i| {
            let x = 10. + i as f64 * 89.;
            let name = ["x1", "y1", "x2", "y2"][i];
            let range = if i % 2 == 0 {
                "time, 0 to 1"
            } else {
                "value, −10 to 10"
            };
            let label = label(view, name, [x, 100., 18., 17.], 11., MUTED);
            let field = field(
                root,
                view,
                &format!("Bézier {name} ({range})"),
                "",
                Command::Apply as isize,
                [x + 20., 96., 64., 22.],
            );
            (field, label)
        });
        Self {
            menu,
            apply,
            fields,
        }
    }

    pub fn show_value(&self, curve: Curve) {
        let (index, xy) = match curve {
            Curve::Bezier(xy) => (CURVES.len() - 1, xy),
            _ => (
                CURVES.iter().position(|entry| entry.1 == curve).unwrap(),
                BEZIER,
            ),
        };
        self.menu.select(index);
        for ((field, _), value) in self.fields.iter().zip(xy) {
            field.setStringValue(&NSString::from_str(&value.to_string()));
        }
    }

    pub fn has_field_editor(&self) -> bool {
        self.fields
            .iter()
            .any(|(field, _)| field.currentEditor().is_some())
    }

    pub fn sync(&self, selected: bool, active: bool) {
        self.menu.0.setEnabled(active);
        self.apply.setEnabled(active);
        let show = selected && self.is_bezier();
        for (field, label) in &self.fields {
            field.setHidden(!show);
            label.setHidden(!show);
            field.setEnabled(active && show);
        }
    }

    pub fn is_bezier(&self) -> bool {
        self.menu.index() == CURVES.len() - 1
    }

    pub fn value(&self) -> RenderResult<Curve> {
        let mut curve = CURVES[self.menu.index()].1;
        if let Curve::Bezier(ref mut controls) = curve {
            for (value, (field, _)) in controls.iter_mut().zip(&self.fields) {
                *value = field
                    .stringValue()
                    .to_string()
                    .trim()
                    .parse()
                    .map_err(|_| "Enter all four Bézier controls: x1, y1, x2, y2.")?;
            }
        }
        Ok(curve)
    }
}
