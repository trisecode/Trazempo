# Export WAV mix

The editor's standalone WAV writer takes the same prepared mixer used for
preview and writes interleaved 48 kHz stereo PCM16 (little-endian, left then
right). It starts at sample frame zero and uses the number of rendered picture
frames, not the last clip's end. It cuts any tail beyond the picture or pads a
short mix with silence.

The WAV contains `picture_frames × 48,000 / fps` stereo sample frames, rounded to
the nearest integer with ties to even. For example, a 206-frame take at 24 fps
contains exactly 412,000 sample frames. A duration that rounds to zero produces
a header with an empty data chunk. Zero fps and durations beyond the RIFF size
limit are rejected before creating a file.

Call the writer with an unused path in the export's private staging directory.
It does not replace existing files, directories, or symlinks. A failed write
cleans up the partial WAV it created; publication of the complete delivery
belongs to the caller.

This module does not yet change the editor's export command or UI. MP4/AAC
muxing and choosing whether to export audio are separate integration work.
