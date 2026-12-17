//! The SVG demo's Scout, translated into shared paths in its original coordinates.

use ::vello::kurbo::{BezPath, Circle, Ellipse, RoundedRect, Shape, Stroke, StrokeOpts, stroke};

pub type Rgb = [u8; 3];

pub const BACKGROUND: Rgb = [14, 24, 41];
pub const LIGHT: Rgb = [237, 246, 243];
pub const STEEL: Rgb = [145, 182, 193];
const INK: Rgb = [12, 23, 39];
const METAL: Rgb = [116, 150, 172];
const JOINT: Rgb = [51, 86, 107];
const FRAME: Rgb = [54, 81, 107];
const MINT: Rgb = [143, 245, 226];
const GOLD: Rgb = [255, 203, 135];

#[derive(Clone, Copy)]
pub enum Paint {
    Solid(Rgb),
    Chassis(f64, f64),
}

/// Joint paths are local to their pivot; unbound paths are in panel space.
pub struct Layer {
    pub path: BezPath,
    pub paint: Paint,
    pub link: Option<usize>,
}

#[derive(Default)]
struct Drawing {
    layers: Vec<Layer>,
    link: Option<usize>,
}

impl Drawing {
    fn fill(&mut self, shape: impl Shape, paint: Paint) {
        self.layers.push(Layer {
            path: shape.into_path(0.05),
            paint,
            link: self.link,
        });
    }

    fn outline(&mut self, shape: impl Shape, width: f64, color: Rgb) {
        let path = stroke(
            shape.path_elements(0.05),
            &Stroke::new(width)
                .with_caps(::vello::kurbo::Cap::Round)
                .with_join(::vello::kurbo::Join::Round),
            &StrokeOpts::default(),
            0.05,
        );
        self.fill(path, Paint::Solid(color));
    }

    fn rect(&mut self, bounds: [f64; 4], radius: f64, paint: Paint, rim: Option<Rgb>) {
        let [x, y, w, h] = bounds;
        let shape = RoundedRect::new(x, y, x + w, y + h, radius);
        self.fill(shape, paint);
        if let Some(color) = rim {
            self.outline(shape, 2.0, color);
        }
    }

    fn dot(&mut self, x: f64, y: f64, radius: f64, paint: Paint, rim: Option<Rgb>) {
        let shape = Circle::new((x, y), radius);
        self.fill(shape, paint);
        if let Some(color) = rim {
            self.outline(shape, 2.0, color);
        }
    }

    fn line(&mut self, svg: &str, width: f64, color: Rgb) {
        self.outline(path(svg), width, color);
    }
}

fn path(svg: &str) -> BezPath {
    BezPath::from_svg(svg).expect("valid built-in Scout geometry")
}

pub fn scout() -> Vec<Layer> {
    use Paint::{Chassis, Solid};

    let mut d = Drawing::default();
    d.rect(
        [10., 10., 300., 300.],
        20.,
        Solid([25, 42, 64]),
        Some(FRAME),
    );
    d.rect([25., 24., 28., 27.], 7., Solid([16, 32, 51]), None);
    d.line("M31 34h16m-8 0v11", 2.4, MINT);
    // Compact, font-independent TRAZEMPO wordmark.
    d.line(
        "M62 31h10m-5 0v12 M77 43V31h8v6h-8m4 0 5 6 M91 43l4-12h2l4 12m-8-4h6 \
         M107 31h8l-8 12h8 M130 31h-8v12h8m-8-6h6 M136 43V31l5 7 5-7v12 \
         M152 43V31h8v7h-8 M167 31h8v12h-8z",
        1.8,
        LIGHT,
    );
    d.dot(286., 37., 3., Solid(MINT), None);
    d.line("M25 61h270 M25 268h270", 1., FRAME);
    d.line(
        "M28 289h13l5-6 5 11 5-5h16 M242 289h8m6 0h8m6 0h8m6 0h8",
        2.,
        MINT,
    );

    d.fill(Ellipse::new((149., 246.), (77., 9.), 0.), Solid(INK));
    d.line("M128 202v24m43-24v24", 13., METAL);
    d.line("M125 171q-29 5-28 29", 12., METAL);
    d.line("M146 88V73l10-8m-7 77v16", 6., METAL);
    d.dot(156., 65., 5., Solid(GOLD), None);
    for [x, y, w, h, radius] in [
        [109., 221., 31., 20., 8.],
        [157., 221., 31., 20., 8.],
        [117., 149., 77., 60., 15.],
        [109., 88., 80., 56., 17.],
    ] {
        d.rect([x, y, w, h], radius, Chassis(y, y + h), Some(INK));
    }
    d.dot(96., 202., 9., Chassis(193., 211.), Some(INK));
    d.rect([119., 99., 60., 32.], 11., Solid([16, 39, 57]), None);
    d.line("M136 111v5m26-5v5m-18 4q5 5 10 0", 3., MINT);
    d.rect([131., 164., 48., 25.], 7., Solid([36, 65, 86]), None);
    d.line("M140 177h7l4-6 5 12 4-6h10", 2., GOLD);
    d.line("M132 198h21m7 0h4", 2., [88, 125, 146]);

    d.link = Some(0);
    d.rect([-9., -45., 18., 48.], 8., Chassis(-45., 3.), Some(INK));
    d.line("M0-34v15", 4., GOLD);
    d.dot(0., 0., 11., Solid(JOINT), Some(INK));
    d.dot(0., 0., 4., Solid(GOLD), None);

    d.link = Some(1);
    d.rect([-8., -35., 16., 38.], 7., Chassis(-35., 3.), Some(INK));
    d.line("M0-26v10", 3., GOLD);
    d.dot(0., 0., 8., Solid(JOINT), Some(INK));
    d.dot(0., 0., 3., Solid(GOLD), None);

    d.link = Some(2);
    let hand = path(
        "M-6-2l-7-9q-2-4 2-5l4 3v-8a3 3 0 0 1 6 0v-4a3 3 0 0 1 6 0v3a3 3 0 0 1 6 0v10q0 7-5 10z",
    );
    d.outline(hand.clone(), 2., INK);
    d.fill(hand, Chassis(-28., 0.));
    d.dot(0., 0., 5., Solid(JOINT), Some(INK));
    d.dot(0., 0., 2., Solid(GOLD), None);
    d.layers
}
