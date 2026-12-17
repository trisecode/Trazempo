use super::{AdjustmentProperty, Graph, GraphError};
use crate::timeline::{Curve, Key};

impl Graph {
    /// Insert a linear manual key at a normalized time that is not already keyed.
    pub fn with_inserted_adjustment_key(
        &self,
        id: &str,
        property: AdjustmentProperty,
        time: f64,
        delta: f64,
    ) -> Result<Self, GraphError> {
        self.edit_adjustment_key(id, property, KeyEdit::Insert(time, delta))
    }

    /// Move a manual key without changing its delta or outgoing curve.
    /// An occupied destination rejects the move; moving to itself is a no-op.
    pub fn with_moved_adjustment_key(
        &self,
        id: &str,
        property: AdjustmentProperty,
        from: f64,
        to: f64,
    ) -> Result<Self, GraphError> {
        self.edit_adjustment_key(id, property, KeyEdit::Move(from, to))
    }

    /// Delete an exact manual key, omitting the track if it becomes empty.
    pub fn with_deleted_adjustment_key(
        &self,
        id: &str,
        property: AdjustmentProperty,
        time: f64,
    ) -> Result<Self, GraphError> {
        self.edit_adjustment_key(id, property, KeyEdit::Delete(time))
    }

    /// Set the outgoing curve (including any Bézier controls) of an exact manual key.
    pub fn with_adjustment_curve(
        &self,
        id: &str,
        property: AdjustmentProperty,
        time: f64,
        curve: Curve,
    ) -> Result<Self, GraphError> {
        self.edit_adjustment_key(id, property, KeyEdit::SetCurve(time, curve))
    }
}

pub(super) enum KeyEdit {
    Upsert(f64, f64),
    Insert(f64, f64),
    Move(f64, f64),
    Delete(f64),
    SetCurve(f64, Curve),
}

pub(super) enum Change {
    Unchanged,
    Delta(usize),
    Delete(usize),
    Track,
}

impl KeyEdit {
    pub(super) fn apply(self, keys: &mut Vec<Key<f64>>) -> Result<Change, GraphError> {
        match self {
            Self::Upsert(time, delta) => match key_slot(keys, time) {
                Ok(index) => {
                    keys[index].1 = delta;
                    return Ok(Change::Delta(index));
                }
                Err(index) => keys.insert(index, Key(time, delta, Curve::Linear)),
            },
            Self::Insert(time, delta) => {
                let index = vacant_slot(keys, time)?;
                keys.insert(index, Key(time, delta, Curve::Linear));
            }
            Self::Move(from, to) => {
                let index = existing_slot(keys, from)?;
                if from == to {
                    return Ok(Change::Unchanged);
                }
                let Key(_, delta, curve) = keys.remove(index);
                let index = vacant_slot(keys, to)?;
                keys.insert(index, Key(to, delta, curve));
            }
            Self::Delete(time) => {
                let index = existing_slot(keys, time)?;
                keys.remove(index);
                return Ok(Change::Delete(index));
            }
            Self::SetCurve(time, curve) => {
                let index = existing_slot(keys, time)?;
                keys[index].2 = curve;
            }
        }
        Ok(Change::Track)
    }
}

// Ok is an exact match, Err the insertion point. Channel validation rejects
// non-finite or out-of-range times before the candidate can be persisted.
fn key_slot(keys: &[Key<f64>], time: f64) -> Result<usize, usize> {
    let index = keys.partition_point(|key| key.0 < time);
    if keys.get(index).is_some_and(|key| key.0 == time) {
        Ok(index)
    } else {
        Err(index)
    }
}

fn vacant_slot(keys: &[Key<f64>], time: f64) -> Result<usize, GraphError> {
    match key_slot(keys, time) {
        Ok(_) => Err(GraphError::Invalid(format!(
            "manual adjustment key already exists at normalized time {time}"
        ))),
        Err(index) => Ok(index),
    }
}

fn existing_slot(keys: &[Key<f64>], time: f64) -> Result<usize, GraphError> {
    key_slot(keys, time).map_err(|_| {
        GraphError::Invalid(format!(
            "no manual adjustment key at normalized time {time}"
        ))
    })
}
