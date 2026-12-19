# Audio preview in Trazempo Editor (macOS)

Open the project with the usual `trazempo-editor PROJECT`. Projects without
`audio.json` keep the editor's existing silent preview and controls. When
`audio.json` is present, the editor validates the prepared project media and
uses the shared 48 kHz stereo mix. The graph defines the preview length: short
mixes are padded with silence and long mixes are cut at the preview boundary.
If audio validation or preparation fails, a launch warning explains why the
preview is silent. Graph editing and Save Copy still work, and preview does
not modify the original files.

- **Play / Pause** follows the output device's media cursor. Resuming continues
  from the paused sample, not from the start of the displayed picture.
- **Drag the ruler** to jump to a picture and stay paused. **Back 1** and
  **Next 1** pause and move one picture. A jump discards the previous output
  session (including a pending completion); it does not play the skipped sound.
- At completion the last picture stays visible. Play starts a fresh pass at
  zero. A playback failure leaves the cursor paused and shows an error; Play
  can retry. Hiding or minimizing the editor pauses playback.

The editor samples the audio transport before choosing a picture. If the UI
falls behind, it shows the current picture rather than replaying missed ones.
Wakeups only request another device sample; wall time does not advance the
picture. At 24 fps each picture spans 2,000 samples. Device buffering and
visible presentation still need measurement in the three-minute A/V fixture;
this behavior alone does not establish the one-frame objective.

For a future opt-in probe, pair `shown.0` with a fresh
`workspace.preview.sample_audio_position()` after `Input::refresh` succeeds
(and after the window update if measuring submission rather than raster
completion). This returns the media sample and state without changing the
rendered frame. A submitted frame is not proof of on-screen presentation or
speaker onset.
