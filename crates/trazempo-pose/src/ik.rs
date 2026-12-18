//! Stateless two-link inverse kinematics for Y-down coordinates.

/// Which side of the directed shoulder-to-target ray the elbow bends toward.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ElbowSide {
    /// A clockwise turn on screen: down from a rightward ray.
    Clockwise,
    /// A counterclockwise turn on screen: up from a rightward ray.
    Counterclockwise,
}

/// Joint positions in the same coordinate space as the inputs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TwoLinkPose {
    pub shoulder: [f64; 2],
    pub elbow: [f64; 2],
    pub wrist: [f64; 2],
}

/// Why a two-link pose could not be solved.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IkError {
    /// At least one shoulder or target coordinate is not finite.
    NonFinitePoint,
    /// At least one segment length is not positive and finite.
    InvalidLength,
    /// The reach, distance, or resulting pose cannot be represented reliably.
    Unrepresentable,
}

/// Resolves a shoulder, elbow and wrist from one sample, without history or stretch.
///
/// `lengths` is `[shoulder_to_elbow, elbow_to_wrist]`. A reachable target becomes
/// the wrist exactly. Otherwise the wrist stays on the target ray at the nearest
/// reach radius: the absolute difference or the sum of the two lengths. At
/// either radius the links are collinear and the elbow side has no effect.
///
/// A coincident target uses the positive X ray. With equal lengths the wrist
/// stays at the shoulder and the elbow points perpendicular to that ray, toward
/// the selected side.
///
/// # Errors
///
/// Points must be finite and lengths strictly positive and finite. A non-finite
/// reach sum, target displacement or distance is unrepresentable. So is an
/// output whose coordinates lose the selected bend or cannot preserve each
/// segment length and the clamped wrist offset to within `1e-9` relative error.
pub fn solve_two_link(
    shoulder: [f64; 2],
    target: [f64; 2],
    lengths: [f64; 2],
    side: ElbowSide,
) -> Result<TwoLinkPose, IkError> {
    solve_with_joint_limits(shoulder, target, lengths, side, None)
}

// Limits and graph link lengths have already been validated by the loader.
pub(crate) fn solve_with_joint_limits(
    shoulder: [f64; 2],
    target: [f64; 2],
    lengths: [f64; 2],
    side: ElbowSide,
    limits: Option<[f64; 2]>,
) -> Result<TwoLinkPose, IkError> {
    if !shoulder.into_iter().chain(target).all(f64::is_finite) {
        return Err(IkError::NonFinitePoint);
    }
    let [upper, lower] = lengths;
    if !lengths.into_iter().all(|len| len.is_finite() && len > 0.) {
        return Err(IkError::InvalidLength);
    }

    let outer = upper + lower;
    let [dx, dy] = offset(target, shoulder);
    let distance = dx.hypot(dy);
    if !outer.is_finite() || !distance.is_finite() {
        return Err(IkError::Unrepresentable);
    }

    // Normalize independently of the distance, which loses precision for subnormals.
    let scale = dx.abs().max(dy.abs());
    let [ux, uy] = if scale == 0. {
        [1., 0.]
    } else {
        let (x, y) = (dx / scale, dy / scale);
        let norm = x.hypot(y);
        [x / norm, y / norm]
    };
    let sign = match side {
        ElbowSide::Clockwise => 1.,
        ElbowSide::Counterclockwise => -1.,
    };

    // Test the triangle inequality in this order so a small link (or a small
    // distance) is not swallowed by comparing two rounded reach radii.
    let mut sides = [upper, lower, distance];
    sides.sort_unstable_by(f64::total_cmp);
    let [short, middle, long] = sides;
    let difference = long - middle;
    let gap = short - difference;
    let limited = limits.and_then(|limits| angular_clamp(lengths, distance, limits));
    let (along, height, clamped_radius) = if let Some(limit) = &limited {
        (limit.along, limit.height, Some(limit.radius))
    } else if distance == 0. && upper == lower {
        (0., upper, None)
    } else if gap > 0. {
        (
            projection(upper, lower, distance),
            altitude(upper, distance, sides, difference, gap),
            None,
        )
    } else {
        let (along, radius) = if distance >= upper.max(lower) {
            (upper, outer)
        } else {
            let along = if upper > lower { upper } else { -upper };
            (along, (upper - lower).abs())
        };
        (along, 0., (gap < 0.).then_some(radius))
    };

    let across = height * sign;
    let elbow = [
        shoulder[0] + ux.mul_add(along, -uy * across),
        shoulder[1] + uy.mul_add(along, ux * across),
    ];
    let wrist = if let Some(radius) = clamped_radius {
        let expected = [ux * radius, uy * radius];
        let mut wrist = [shoulder[0] + expected[0], shoulder[1] + expected[1]];
        if let Some(limit) = &limited {
            if wrist == target {
                // The nearest radius rounded back onto an out-of-range target.
                // Step one coordinate toward the allowed interval; the checks
                // below still bound both the wrist offset and segment lengths.
                let axis = usize::from(uy.abs() > ux.abs());
                let positive = ([ux, uy][axis] > 0.) == limit.minimum;
                wrist[axis] = if positive {
                    wrist[axis].next_up()
                } else {
                    wrist[axis].next_down()
                };
            }
        }
        let [ex, ey] = offset(offset(wrist, shoulder), expected);
        // A nearly folded limited pose can have a subpixel (even rounded away)
        // wrist offset; the absolute accuracy is tied to the link geometry.
        let scale = if limited.is_some() {
            radius.max(upper).max(lower)
        } else {
            radius
        };
        if !within_tolerance(ex.hypot(ey), scale) {
            return Err(IkError::Unrepresentable);
        }
        wrist
    } else {
        target
    };

    let [ex, ey] = offset(elbow, shoulder);
    let [wx, wy] = offset(wrist, elbow);
    let bend = ux * ey - uy * ex;
    let needs_bend = limited.is_some() || gap > 0. || (distance == 0. && upper == lower);
    if !within_tolerance(ex.hypot(ey) - upper, upper)
        || !within_tolerance(wx.hypot(wy) - lower, lower)
        || (needs_bend && (bend * sign <= 0. || !bend.is_finite()))
    {
        return Err(IkError::Unrepresentable);
    }
    Ok(TwoLinkPose {
        shoulder,
        elbow,
        wrist,
    })
}

struct AngularClamp {
    along: f64,
    height: f64,
    radius: f64,
    minimum: bool,
}

fn angular_clamp(
    [upper, lower]: [f64; 2],
    distance: f64,
    [min, max]: [f64; 2],
) -> Option<AngularClamp> {
    let sum = upper + lower;
    let diff = upper - lower;
    let chord = 2. * (upper * lower).sqrt();
    for (angle, minimum) in [(min, true), (max, false)] {
        if (minimum && angle == 0.) || (!minimum && angle == 180.) {
            continue;
        }
        // Half angles avoid subtracting nearly equal squares near a full fold.
        // Near straight, use the complement so a tiny altitude survives even
        // when the clamped radius rounds to the natural reach boundary.
        let (sin, cos) = match angle {
            60. => (0.5, 0.5 * 3_f64.sqrt()),
            90. => {
                let half = std::f64::consts::FRAC_1_SQRT_2;
                (half, half)
            }
            120. => (0.5 * 3_f64.sqrt(), 0.5),
            _ if angle < 90. => (0.5 * angle).to_radians().sin_cos(),
            _ => {
                let (cos, sin) = (0.5 * (180. - angle)).to_radians().sin_cos();
                (sin, cos)
            }
        };
        let radius = match angle {
            // Use the exact cosine coefficients before taking the square root;
            // rounding the half-angle chord can shift an exact target by an ULP.
            60. => {
                // Recover the low bits of a² + b² - ab before rounding the radius.
                // A rounded square alone can reject a uniformly scaled exact pose.
                let (a, b) = (upper.max(lower), upper.min(lower));
                let aa = a * a;
                let bb = b * b;
                let ab = a * b;
                let sum_sq = aa + bb;
                let square = sum_sq - ab;
                let error = ((aa - sum_sq) + bb)
                    + ((sum_sq - square) - ab)
                    + a.mul_add(a, -aa)
                    + b.mul_add(b, -bb)
                    - a.mul_add(b, -ab);
                let root = square.sqrt();
                if root > 0. && root.is_finite() {
                    root + ((-root).mul_add(root, square) + error) / (2. * root)
                } else {
                    root
                }
            }
            90. => upper.hypot(lower),
            120. => (upper * upper + lower * lower + upper * lower).sqrt(),
            _ if angle < 90. => diff.hypot(chord * sin),
            _ => {
                let approx = (diff * cos).hypot(sum * sin);
                let shortfall = chord * cos;
                sum - shortfall * (shortfall / (sum + approx))
            }
        };
        let outside = if minimum {
            distance < radius || distance <= diff.abs()
        } else {
            distance > radius || distance >= sum
        };
        if outside {
            // Project directly from the limit angle, not from a rounded wrist
            // radius that might appear collinear (or acquire the wrong ray).
            let (along, height) = if radius == 0. {
                (0., upper)
            } else {
                let radial = sum * sin / radius;
                (
                    upper * ((diff * cos / radius) * cos + radial * sin),
                    (upper * (2. * lower / sum)) * radial * cos,
                )
            };
            return Some(AngularClamp {
                along,
                height,
                radius,
                minimum,
            });
        }
    }
    None
}

// Law of cosines, factored so the squared terms neither overflow nor erase
// a small upper link. Pair the comparable lengths before taking a difference.
fn projection(upper: f64, lower: f64, distance: f64) -> f64 {
    if upper <= lower.min(distance) {
        (distance - lower).mul_add(
            0.5 + 0.5 * (lower / distance),
            upper * (0.5 * (upper / distance)),
        )
    } else {
        ((upper - lower) / distance).mul_add(0.5 * upper + 0.5 * lower, 0.5 * distance)
    }
}

// Twice the triangle area divided by the wrist distance. Kahan's rearrangement
// of Heron's formula retains the height near collinearity; the factors are
// scaled before multiplication so we never have to represent the area itself.
fn altitude(
    upper: f64,
    distance: f64,
    [short, middle, long]: [f64; 3],
    difference: f64,
    gap: f64,
) -> f64 {
    let scale = upper.max(distance);
    let shape = 0.5
        * (long / scale + middle / scale + short / scale).sqrt()
        * (long / scale + (middle - short) / scale).sqrt();
    let other_gap = short + difference;
    if distance >= 0.5 * upper {
        (gap.sqrt() * other_gap.sqrt()) * (shape * (scale / distance))
    } else {
        // Here the distance is the shortest side, so both ratios are bounded.
        (shape * (gap / distance).sqrt() * (other_gap / distance).sqrt()) * scale
    }
}

fn offset(end: [f64; 2], start: [f64; 2]) -> [f64; 2] {
    [end[0] - start[0], end[1] - start[1]]
}

fn within_tolerance(error: f64, scale: f64) -> bool {
    error.abs() / scale <= 1e-9
}
