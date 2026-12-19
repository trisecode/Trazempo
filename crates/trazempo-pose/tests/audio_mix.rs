use std::{ops::Range, sync::Arc};
use trazempo_pose::audio_mix::{Clip, Frame, MixError, MixStats, Mixer, SAMPLE_RATE, Track};

fn placed(samples: Arc<[Frame]>, source: Range<usize>, start: u64) -> Clip {
    Clip {
        samples,
        source,
        start,
        fade_in: 0,
        fade_out: 0,
    }
}

fn clip(samples: &[Frame], start: u64) -> Clip {
    placed(Arc::from(samples), 0..samples.len(), start)
}

fn track(clips: Vec<Clip>) -> Track {
    Track {
        clips,
        ..Track::default()
    }
}

fn render<const N: usize>(mixer: &Mixer, start: u64) -> [Frame; N] {
    let mut out = [[-1; 2]; N];
    mixer.render_block(start, &mut out).unwrap();
    out
}

fn assert_stats(mixer: &Mixer, peak: f64, gain: f64) {
    assert_eq!(mixer.stats(), MixStats { peak, gain });
}

#[test]
fn absolute_seek_matches_linear_render_with_shared_trimmed_overlaps() {
    assert_eq!(SAMPLE_RATE, 48_000);
    let samples = Arc::from([[90, 99], [100, -10], [200, -20], [300, -30], [800, 880]]);
    let mixer = Mixer::new(vec![track(vec![
        placed(Arc::clone(&samples), 2..4, 4),
        placed(samples, 1..4, 2),
        clip(&[[7, 9]], 8),
    ])])
    .unwrap();
    let expected = [
        [0, 0],
        [0, 0],
        [100, -10],
        [200, -20],
        [500, -50],
        [300, -30],
        [0, 0],
        [0, 0],
        [7, 9],
        [0, 0],
    ];
    assert_eq!(mixer.duration_frames(), 9);
    assert_stats(&mixer, 500.0, 1.0);
    let linear = render(&mixer, 0);
    assert_eq!(linear, expected);
    for range in [8..10, 3..7, 0..3, 4..5, 7..8, 3..7] {
        let mut block = vec![[-1; 2]; range.len()];
        mixer.render_block(range.start as u64, &mut block).unwrap();
        assert_eq!(block, linear[range]);
    }
}

#[test]
fn fades_are_relative_to_the_trim_and_linear_at_both_edges() {
    let mut faded = placed(Arc::from([[11, 22]; 8]), 1..7, 2);
    faded.fade_in = 2;
    faded.fade_out = 3;
    let mut adjacent = clip(&[[60, -60]; 4], 8);
    adjacent.fade_in = 1;
    adjacent.fade_out = 3;
    let mixer = Mixer::new(vec![track(vec![faded, adjacent])]).unwrap();
    assert_eq!(
        render(&mixer, 2),
        [
            [0, 0],
            [6, 11],
            [11, 22],
            [7, 15],
            [4, 7],
            [0, 0],
            [0, 0],
            [40, -40],
            [20, -20],
            [0, 0],
            [0, 0]
        ]
    );
}

#[test]
fn applies_gain_mute_and_global_solo_before_measuring_the_peak() {
    let voice = Track {
        gain: 2.0,
        ..track(vec![clip(&[[300, -600]], 0)])
    };
    let music = Track {
        gain: 0.5,
        ..track(vec![clip(&[[1000, 500]], 0)])
    };
    let ambience = track(vec![clip(&[[20, 40]], 0)]);
    let muted = Track {
        gain: 4.0,
        mute: true,
        ..track(vec![clip(&[[32767, 32767]], 0)])
    };
    let solo = |track| Track {
        solo: true,
        ..track
    };
    let cases = [
        (
            vec![
                voice.clone(),
                music.clone(),
                ambience.clone(),
                muted.clone(),
            ],
            [1120, -910],
        ),
        (
            vec![
                solo(voice.clone()),
                solo(music),
                ambience.clone(),
                solo(muted.clone()),
            ],
            [1100, -950],
        ),
        (vec![voice, ambience.clone(), solo(muted)], [0, 0]),
        (
            vec![Track {
                gain: 0.0,
                ..ambience
            }],
            [0, 0],
        ),
    ];
    for (tracks, expected) in cases {
        let mixer = Mixer::new(tracks).unwrap();
        assert_eq!(render(&mixer, 0), [expected]);
        assert_stats(&mixer, f64::from(expected[0]), 1.0);
    }
}

#[test]
fn applies_one_attenuation_even_in_blocks_before_the_peak() {
    const PEAK_AT: usize = 2050;
    let mixer = Mixer::new(vec![
        track(vec![clip(&[[1000, -500]; PEAK_AT + 1], 0)]),
        track(vec![clip(&[[20_000, -15_000]], PEAK_AT as u64)]),
        track(vec![clip(&[[19_000, -24_500]], PEAK_AT as u64)]),
    ])
    .unwrap();
    assert_stats(&mixer, 40_000.0, 32767.0 / 40_000.0);
    assert_eq!(render(&mixer, 0), [[819, -410]]);
    let linear = render::<{ PEAK_AT + 2 }>(&mixer, 0);
    assert_eq!(linear[..PEAK_AT], [[819, -410]; PEAK_AT]);
    assert_eq!(linear[PEAK_AT..], [[32767, -32767], [0, 0]]);
    assert_eq!(
        render::<3>(&mixer, PEAK_AT as u64 - 1),
        linear[PEAK_AT - 1..]
    );
}

#[test]
fn respects_both_signed_pcm_limits_without_unnecessary_attenuation() {
    for (input, gain, expected, peak, attenuation) in [
        ([32767, -32768], 1.0, [32767, -32768], 32768.0, 1.0),
        (
            [-20_000, 5000],
            2.0,
            [-32768, 8192],
            40_000.0,
            32768.0 / 40_000.0,
        ),
    ] {
        let mixer = Mixer::new(vec![Track {
            gain,
            ..track(vec![clip(&[input], 0)])
        }])
        .unwrap();
        assert_eq!(render(&mixer, 0), [expected]);
        assert_stats(&mixer, peak, attenuation);
    }
}

#[test]
fn rejects_invalid_inputs_including_inaudible_clips() {
    for gain in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.01, 4.01] {
        let row = Track {
            gain,
            ..Track::default()
        };
        assert_eq!(Mixer::new(vec![row]).err(), Some(MixError::Gain));
    }
    let check = |clip, error| {
        let row = Track {
            mute: true,
            ..track(vec![clip])
        };
        assert_eq!(Mixer::new(vec![row]).err(), Some(error));
    };
    for source in [0..0, Range { start: 2, end: 1 }, 0..3] {
        check(
            placed(Arc::from([[1, 2]; 2]), source, 0),
            MixError::SourceRange,
        );
    }
    let base = clip(&[[1, 2]; 2], 0);
    for (fade_in, fade_out) in [(1, 2), (0, usize::MAX), (usize::MAX, 1)] {
        check(
            Clip {
                fade_in,
                fade_out,
                ..base.clone()
            },
            MixError::Fades,
        );
    }
    check(
        Clip {
            start: u64::MAX - 1,
            ..base
        },
        MixError::TimelineOverflow,
    );
}

#[test]
fn handles_empty_and_sparse_timelines_without_wrapping_ranges() {
    let empty = Mixer::new(vec![]).unwrap();
    assert_eq!(empty.duration_frames(), 0);
    assert_stats(&empty, 0.0, 1.0);
    assert_eq!(render(&empty, 0), [[0, 0]; 2]);

    let sparse = Mixer::new(vec![track(vec![
        clip(&[[3, -4]], 0),
        clip(&[[5, -6]], u64::MAX - 1),
    ])])
    .unwrap();
    assert_eq!(sparse.duration_frames(), u64::MAX);
    assert_stats(&sparse, 6.0, 1.0);
    let mut out = render(&sparse, u64::MAX - 2);
    assert_eq!(out, [[0, 0], [5, -6]]);
    assert_eq!(
        sparse.render_block(u64::MAX - 1, &mut out),
        Err(MixError::TimelineOverflow)
    );
    assert_eq!(out, [[0, 0], [5, -6]]);
    sparse.render_block(u64::MAX, &mut []).unwrap();
}
