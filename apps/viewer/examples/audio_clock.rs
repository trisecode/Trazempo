//! Explicitly audible, three-minute macOS media-clock probe. Pass `--play`.

#[cfg(target_os = "macos")]
fn play() -> Result<(), Box<dyn std::error::Error>> {
    use objc2::rc::autoreleasepool;
    use objc2_foundation::{NSDate, NSRunLoop};
    use std::{
        sync::Arc,
        thread,
        time::{Duration, Instant},
    };
    use trazempo_pose::audio_mix::{Clip, Frame, Mixer, SAMPLE_RATE, Track};
    use trazempo_viewer::audio_transport::{AudioTransport, State};

    let rate = u64::from(SAMPLE_RATE);
    let duration = 180 * rate;
    let markers = [0, 90 * rate, duration - rate / 4];
    let click: Arc<[Frame]> = (0..480)
        .map(|i| {
            let amplitude = (480 - i) * 6;
            let sample = if i % 48 < 24 { amplitude } else { -amplitude };
            [sample; 2]
        })
        .collect();
    let mixer = Mixer::new(vec![Track {
        clips: markers
            .map(|start| Clip {
                samples: Arc::clone(&click),
                source: 0..click.len(),
                start,
                fade_in: 0,
                fade_out: 0,
            })
            .into(),
        ..Track::default()
    }])?;
    let mut transport = AudioTransport::new(&mixer, duration)?;
    let run_loop = NSRunLoop::currentRunLoop();
    let started = Instant::now();
    transport.resume()?;
    let mut next = 0;
    let mut first_delta = 0.0;
    loop {
        let deadline = Instant::now() + Duration::from_millis(5);
        autoreleasepool(|_| run_loop.runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.005)));
        // With no input sources, the run loop may return immediately.
        thread::sleep(deadline.saturating_duration_since(Instant::now()));
        let pos = transport.position();
        let wall = started.elapsed().as_secs_f64();
        match pos.state {
            State::Completed if next == markers.len() => {
                println!("completed frame={} wall_s={wall:.6}", pos.frame);
                return Ok(());
            }
            State::Completed => {
                return Err("playback ended before all clock markers were sampled".into());
            }
            State::Paused | State::Failed => return Err("audio stopped before EOF".into()),
            State::Playing => {}
        }
        if wall > 195.0 {
            return Err("timed out waiting for the device clock or completion".into());
        }
        while let Some(&marker) = markers.get(next).filter(|&&frame| pos.frame > frame) {
            let delta = (wall - pos.frame as f64 / f64::from(SAMPLE_RATE)) * 1000.0;
            if next == 0 {
                first_delta = delta;
            }
            println!(
                "marker_frame={marker} sampled_frame={} wall_s={wall:.6} wall_minus_media_ms={delta:.3} change_from_first_ms={:.3}",
                pos.frame,
                delta - first_delta
            );
            next += 1;
        }
    }
}

#[cfg(target_os = "macos")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().skip(1).eq(["--play".to_owned()]) {
        play()
    } else {
        Err("audio_clock requires --play (audible three-minute test)".into())
    }
}

#[cfg(not(target_os = "macos"))]
fn main() -> Result<(), &'static str> {
    Err("audio_clock requires macOS")
}
