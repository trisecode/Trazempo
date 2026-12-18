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
    let (along, height, clamped_radius) = if distance == 0. && upper == lower {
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
        let wrist = [shoulder[0] + expected[0], shoulder[1] + expected[1]];
        let [ex, ey] = offset(offset(wrist, shoulder), expected);
        if !within_tolerance(ex.hypot(ey), radius) {
            return Err(IkError::Unrepresentable);
        }
        wrist
    } else {
        target
    };

    let [ex, ey] = offset(elbow, shoulder);
    let [wx, wy] = offset(wrist, elbow);
    let bend = ux * ey - uy * ex;
    let needs_bend = gap > 0. || (distance == 0. && upper == lower);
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
