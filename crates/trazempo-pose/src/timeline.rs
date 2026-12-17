//! Stateless channels in normalized time. The left key owns each segment.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "persistence",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
pub enum Curve {
    Linear,
    Hold,
    EaseIn,
    EaseOut,
    EaseInOut,
    /// [x1, y1, x2, y2] with monotonic time and optional value overshoot.
    Bezier([f64; 4]),
}

impl Curve {
    fn weight(self, t: f64) -> f64 {
        match self {
            Self::Linear => t,
            Self::Hold => 0.,
            Self::EaseIn => t * t,
            Self::EaseOut => t * (2. - t),
            Self::EaseInOut => t * t * (3. - 2. * t),
            Self::Bezier([x1, y1, x2, y2]) => {
                if t == 0. || t == 1. {
                    return t;
                }
                let cubic = |u: f64, a: f64, b: f64| {
                    let v = 1. - u;
                    3. * v * u * (v * a + u * b) + u * u * u
                };
                // Bisection stays defined even at a horizontal time tangent.
                let (mut lo, mut hi) = (0., 1.);
                for _ in 0..52 {
                    let mid = (lo + hi) * 0.5;
                    let x = cubic(mid, x1, x2);
                    if x == t {
                        return cubic(mid, y1, y2);
                    }
                    if x < t {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                cubic((lo + hi) * 0.5, y1, y2)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "persistence", derive(serde::Serialize, serde::Deserialize))]
pub struct Key<T>(pub f64, pub T, pub Curve);

pub trait Value: Copy {
    fn finite(self) -> bool;
    fn mix(self, other: Self, t: f64) -> Self;
}
impl Value for f64 {
    fn finite(self) -> bool {
        self.is_finite()
    }
    fn mix(self, other: Self, t: f64) -> Self {
        self * (1. - t) + other * t
    }
}
impl<const N: usize> Value for [f64; N] {
    fn finite(self) -> bool {
        self.into_iter().all(f64::is_finite)
    }
    fn mix(self, other: Self, t: f64) -> Self {
        std::array::from_fn(|i| self[i].mix(other[i], t))
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "persistence", derive(serde::Serialize), serde(transparent))]
pub struct Channel<T>(Vec<Key<T>>);

#[cfg(feature = "persistence")]
impl<'de> serde::Deserialize<'de> for Channel<f64> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let keys = Vec::<Key<f64>>::deserialize(d)?;
        Self::new(keys).map_err(serde::de::Error::custom)
    }
}
impl<T> Channel<T> {
    pub fn keys(&self) -> &[Key<T>] {
        &self.0
    }
}
impl<T: Value> Channel<T> {
    pub fn new(keys: Vec<Key<T>>) -> Result<Self, &'static str> {
        if keys.is_empty()
            || keys
                .iter()
                .any(|k| !(0.0..=1.0).contains(&k.0) || !k.1.finite())
            || keys.windows(2).any(|w| w[0].0 >= w[1].0)
        {
            return Err("expected finite keys with strictly increasing times in [0, 1]");
        }
        for key in &keys {
            if let Curve::Bezier([x1, y1, x2, y2]) = key.2 {
                if !(0.0..=1.0).contains(&x1)
                    || !(0.0..=1.0).contains(&x2)
                    || !y1.is_finite()
                    || !y2.is_finite()
                {
                    return Err("expected finite Bezier controls with time handles in [0, 1]");
                }
            }
        }
        Ok(Self(keys))
    }
    /// Hold the nearest endpoint outside the keyed interval.
    pub fn sample(&self, progress: f64) -> T {
        let next = self.0.partition_point(|k| k.0 <= progress);
        if next == 0 {
            return self.0[0].1;
        }
        let Key(start, from, curve) = self.0[next - 1];
        let Some(&Key(end, to, _)) = self.0.get(next) else {
            return from;
        };
        from.mix(to, curve.weight((progress - start) / (end - start)))
    }
}
