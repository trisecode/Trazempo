//! Playback coverage uses distinct completed native content updates, not display FPS.

#[derive(Debug, PartialEq, Eq)]
pub struct Stats {
    pub covered: u32,
    pub missing: Vec<u32>,
    pub first_update_ns: Option<u128>,
    pub first_advance_ns: Option<u128>,
    pub p95_cost_ns: Option<u128>,
}

pub fn summarize(
    frames: u32,
    initial_zero: bool,
    updates: &[(u32, u128, u128)],
) -> Result<Stats, &'static str> {
    if frames == 0 {
        return Err("empty frame grid");
    }
    let mut next = u32::from(initial_zero);
    let mut previous_ns = 0;
    let mut missing = Vec::new();
    let mut costs = Vec::with_capacity(updates.len());
    for &(frame, at, cost) in updates {
        if frame < next || frame >= frames || at < previous_ns {
            return Err("native update is outside the grid or not in playback order");
        }
        missing.extend(next..frame);
        next = frame + 1;
        previous_ns = at;
        costs.push(cost);
    }
    missing.extend(next..frames);
    costs.sort_unstable();
    let rank = costs.len() - costs.len() / 20;
    Ok(Stats {
        covered: frames - missing.len() as u32,
        missing,
        first_update_ns: updates.first().map(|entry| entry.1),
        first_advance_ns: updates
            .iter()
            .find(|entry| entry.0 > 0)
            .map(|entry| entry.1),
        p95_cost_ns: rank.checked_sub(1).map(|i| costs[i]),
    })
}
