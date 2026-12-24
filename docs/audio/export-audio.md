# Export video and audio from Trazempo

Click **Export** in the native editor to write a new sibling folder (`<project>-export`, then `-export-2`, and so on). Each export includes the numbered PNGs in `frames/` and `graph.mp4` (H.264). Export uses the committed session edits, not a drag still in progress. It does not change the original project or replace an existing delivery.

- **Include Audio in Export** is checked by default. If the project has audio, `graph.mp4` includes an AAC track and the folder also contains `mix.wav` (48 kHz stereo PCM16). Both use the same committed mix as preview, independent of the playback device. The mix starts at sample zero and is padded with silence or trimmed to the exported frame grid. A 206-frame take at 24 fps exports 206 pictures and 412,000 stereo sample frames.
- Uncheck **Include Audio in Export** for a video-only MP4 and PNGs, with no AAC track or WAV. Projects opened without audio export the same video-only outputs by default, provided no audio sidecar was added while the project was open.
- An audio export fails if the sidecar or prepared audio is invalid or no longer matches the opened project. Restore missing or damaged media, or reopen after making changes on disk. To deliver video only despite an audio problem, explicitly uncheck the option.

Export uses local FFmpeg with PNG, H.264 (`libx264`), and AAC encoding support. No network is needed. The folder is published only when all requested outputs succeed; a failed or canceled export before publication leaves no partial delivery.
