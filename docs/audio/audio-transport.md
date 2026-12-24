# macOS preview audio transport

`trazempo_viewer::audio_transport::AudioTransport::new(&mixer, timeline_frames)`
prepares a fixed 48 kHz stereo mix. Pass the desired timeline length in sample
frames: the mixer fills gaps and a longer tail with silence, or the transport
cuts a longer mix at that boundary. Rebuild after mix/timeline edits. Creation
renders synchronously to an in-memory PCM16 WAV without starting playback. A
three-minute mix takes about 33 MiB of PCM, temporarily copied into `NSData`.
Classic RIFF size limits apply; no new dependency or external program is used.

- Use `resume()` to start or unpause, `pause()` to freeze at the device cursor,
  `seek(frame)` to reposition in either direction, and `restart()` to replay
  from zero. Seeking before the end while playing resumes from the new cursor;
  seeking while paused or completed leaves playback paused. Seeking to or past
  the end completes without playing. At completion, `resume()` is a no-op.
  If pause finds output stopped but no terminal callback has arrived, the cursor
  stays paused and `resume()` only polls. An explicit seek or restart can discard
  the pending session; a missing callback is not treated as completion.
- `position()` returns the current state and sample frame. A real completion
  or an explicit seek to end reports `Completed` at the exclusive end. A
  native decode/playback failure callback reports `Failed` at the last observed
  frame. Start errors are returned by the control that tried to start playback.
- Keep the transport on the macOS UI/run-loop thread and poll `position()`;
  completion uses the AVAudioPlayer delegate. Each new session follows a
  synchronous stop and has its own delegate, so queued old callbacks cannot
  complete the new session. Drop stops playback. No output is made for a
  zero-length timeline. Projects without preview audio should keep their
  existing silent clock by not creating the transport at all.

## Timing and opt-in device probe

The playing cursor is AVAudioPlayer's `currentTime` in the media timeline,
rounded to 48 kHz frames. It does not advance from UI ticks or wall time. This
frame unit is not a promise of sample-accurate device seeking or audible onset:
output buffering, routing, hardware latency, run-loop scheduling, and visible
presentation all affect observations. A stopped device without a terminal
callback freezes the cursor; device loss/recovery is not implemented here.
At 24 fps there are 2,000 audio frames per picture; the caller owns video
presentation and end-of-timeline handling.

On a Mac with working audio output, this **audible** probe plays three clicks in
three minutes and logs media-versus-monotonic-wall offsets at their scheduled
positions. Run it explicitly; it is not part of automated tests:

```sh
cargo run --locked --offline --manifest-path apps/viewer/Cargo.toml --example audio_clock -- --play
```

The first offset includes startup time; the change from that offset estimates
clock drift, subject to polling and device reports. This probe does not measure
speaker output or display presentation, so it cannot establish the one-frame
A/V sync target by itself. The [editor](editor-audio.md) uses this transport for audio projects and retains the silent clock otherwise.
