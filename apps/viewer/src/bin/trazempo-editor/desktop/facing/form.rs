//! Translate one inspector action into a proposed effective facing value.
use trazempo_pose::graph::{Direction, Facing, Support, Turn};

pub enum Edit<'a> {
    Initial(Direction),
    SaveTurn {
        index: Option<usize>,
        start: &'a str,
        duration: &'a str,
        support: Support,
    },
    RemoveTurn(usize),
}

pub fn editable_actor<'a>(
    original: bool,
    playing: bool,
    dragging: bool,
    selected: impl FnOnce() -> Option<&'a str>,
) -> Result<&'a str, &'static str> {
    if original {
        return Err("Switch to Edited to change facing.");
    }
    if playing {
        return Err("Pause playback to change facing.");
    }
    if dragging {
        return Err("Finish or cancel the drag before changing facing.");
    }
    selected().ok_or("Select a profile character or one of its layers.")
}

pub fn apply(
    current: Option<&Facing>,
    edit: Edit<'_>,
    set: impl FnOnce(Option<Facing>) -> Result<bool, String>,
) -> Result<bool, String> {
    let implicit = Facing {
        initial: Direction::Right,
        turns: vec![],
    };
    let current = current.unwrap_or(&implicit);
    let mut updated = current.clone();
    let missing = "That turn is no longer available.";
    match edit {
        Edit::Initial(direction) => updated.initial = direction,
        Edit::SaveTurn {
            index,
            start,
            duration,
            support,
        } => {
            let turn = Turn {
                start: seconds("Start", start)?,
                duration: seconds("Duration", duration)?,
                support,
            };
            if let Some(index) = index {
                *updated.turns.get_mut(index).ok_or(missing)? = turn;
            } else {
                updated.turns.push(turn);
            }
            // Selection identifies the old turn; allow it to move across its neighbors.
            // The workspace validates scene bounds, overlap, and the turn limit.
            updated.turns.sort_by(|a, b| a.start.total_cmp(&b.start));
        }
        Edit::RemoveTurn(index) => {
            if index >= updated.turns.len() {
                return Err(missing.into());
            }
            updated.turns.remove(index);
        }
    }
    if updated == *current {
        return Ok(false);
    }
    set((updated != implicit).then_some(updated))
}

fn seconds(field: &str, text: &str) -> Result<f64, String> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
        .ok_or_else(|| format!("{field} must be a finite number of seconds."))
}
