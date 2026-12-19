# v0.10 offline Spanish dialogue proposals

T5 / S5 proposes a source score, not a corrected performance. No model,
network access, external decoder, ASR timestamps, or hand-marked closures are
required. Use an isolated voice clip, not a mixed soundtrack.

```python
from trazempo.alignment import align_spanish
from trazempo.dialogue import DialogueBinding

# pcm: nonempty 48 kHz interleaved little-endian stereo PCM16 bytes (not a WAV header).
proposal = align_spanish(transcript, pcm, source_start=clip_source_start, pauses=known_pauses)
binding = DialogueBinding(character_id, clip_id, transcript, proposal.marks)
```

`source_start` defaults to zero; duration comes from `len(pcm) // 4`. Optional
`pauses` are ordered, disjoint `[start, end)` ranges on the **source** clock.
`marks` are deterministic T4 `VisemeMark` instances, including rest in detected
or declared silence. `words` preserves each occurrence in transcript order;
each word carries its source bounds and the corresponding viseme holds
(`mark` and exclusive `end_sample`). `uncertain` lists source ranges and
reasons to review. With no or too little speech, all words remain unmatched
(`None` bounds), and the clip gets only rest and an uncertainty interval.
Numbers must be transcribed as spoken words.

The text supplies Spanish grapheme-based mouth shapes. A monotone fit uses
approximate phone durations, 10 ms signal windows, pause boundaries, relative
energy, and broad spectral cues such as nasal low-frequency dominance. It
removes quiet runs of at least 20 ms at edges and 120 ms internally so short
stop closures are not automatically treated as pauses. No vowel is chosen by
amplitude. This is a heuristic for short utterances, not acoustic phoneme
recognition: dialect, connected speech, approximants, stress, noise, and rate
can move or erase cues. Uncertainty flags are not calibrated confidence and do
not flag every timing error. IDs are reproducible for the same input, not a
contract for retaining manual edits after regeneration.

## Independent fixture evaluation

From the repository root (restrict `PYTHONPATH` so `examples/wave.py` does not
shadow the standard library):

```sh
umask 077; source target/v08/env.sh; PYTHONPATH=sdk/python python3 -B -m examples.dialogue_alignment
```

The example reads the three local `audios/narracion` WAV slices from
`examples/dialogue_voices.py`. `propose(fixture)` is reusable by T6 and does not
consult the closures. `evaluate()` computes all proposals first, then scores
the midpoint of the unique MBP hold in each reference word. It reports missing
or ambiguous matches explicitly and exits nonzero if any cannot be scored.
Errors are signed (`proposal − reference`) in fractional 24 fps frames.

| Profile | empieza | pisada | marca | ritmo | Uncertain intervals |
| --- | ---: | ---: | ---: | ---: | ---: |
| Pip | +1.320 | +0.360 | −0.360 | +0.120 | 7 |
| Vela | +1.440 | +0.312 | +0.312 | −0.168 | 5 |
| Oro | +2.040 | +0.240 | +0.480 | +0.000 | 4 |

Untuned result: **12/12 compared; 9/12 within one frame; max absolute error
2.040 frames**. `empieza` is late on all three voices. The midpoint of a
combined /mp/ hold is not necessarily the same acoustic event as the manual
nasal-murmur estimate. These are independent acoustic estimates, not measured
lip contact; the shared transcript is not a general accuracy benchmark. No
prediction was corrected with the references.
