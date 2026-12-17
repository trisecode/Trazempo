#[path = "../examples/editor-playback/metrics.rs"]
mod metrics;

use metrics::{Stats, summarize};

#[test]
fn counts_mounted_zero_without_fabricating_a_playback_update() {
    assert_eq!(
        summarize(4, true, &[(1, 42, 6), (3, 126, 4)]),
        Ok(Stats {
            covered: 3,
            missing: vec![2],
            first_update_ns: Some(42),
            first_advance_ns: Some(42),
            p95_cost_ns: Some(6),
        })
    );
}

#[test]
fn warm_zero_and_first_advance_are_distinct() {
    assert_eq!(
        summarize(4, false, &[(0, 7, 5), (2, 84, 4)]),
        Ok(Stats {
            covered: 2,
            missing: vec![1, 3],
            first_update_ns: Some(7),
            first_advance_ns: Some(84),
            p95_cost_ns: Some(5),
        })
    );
    assert_eq!(
        summarize(4, false, &[(2, 84, 4)]).unwrap().missing,
        [0, 1, 3]
    );
}

#[test]
fn uses_nearest_rank_and_allows_no_updates() {
    let updates: Vec<_> = (0..20).map(|i| (i, u128::from(i), u128::from(i))).collect();
    assert_eq!(
        summarize(20, false, &updates).unwrap().p95_cost_ns,
        Some(18)
    );
    assert_eq!(
        summarize(1, true, &[]),
        Ok(Stats {
            covered: 1,
            missing: vec![],
            first_update_ns: None,
            first_advance_ns: None,
            p95_cost_ns: None,
        })
    );
}

#[test]
fn rejects_invalid_frames_and_nonmonotonic_updates() {
    assert!(summarize(0, false, &[]).is_err());
    assert!(summarize(2, true, &[(0, 1, 1)]).is_err());
    assert!(summarize(2, false, &[(2, 1, 1)]).is_err());
    assert!(summarize(2, false, &[(1, 1, 1), (1, 2, 1)]).is_err());
    assert!(summarize(2, false, &[(1, 1, 1), (0, 2, 1)]).is_err());
    assert!(summarize(2, false, &[(0, 2, 1), (1, 1, 1)]).is_err());
}
