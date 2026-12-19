# v0.10 Spanish dialogue references

Speech-only baseline for T1 / S1. Each clip uses the first two complete sentences: **“La carrera empieza. Cada pisada marca el ritmo.”** The first eight words in each local ASR JSON identify the passage; commas and lowercase in some ASR files are normalized to the two sentence boundaries. The cuts and closure marks come from the recordings, not from ASR timecodes or a dialogue aligner.

## Fixture API

Import `VOICE_FIXTURES` from `examples.dialogue_voices` at the repository root. It is an immutable tuple of three `VoiceFixture` records; importing it does not read or write media. `character_id`, `clip_id` and `asset_id` identify the cast profile, reference clip and existing recording respectively. `source_wav` and `source_asr` are repository-relative paths. (`asset_id` is the full WAV stem, e.g. `narracion_prueba_narrador`.)

All coordinates are **48,000 sample frames per second**, not stereo sample values or 24 fps video frames. Use `transcript`, `[source_start, source_end)`, and `pauses` for the actual clip; `following_pause` keeps the full source interval for audit. `source_start` is zero in all three clips, so source and clip-local offsets coincide. Each closure is keyed by `(clip_id, word)`; `phones` labels the sound(s), `sample` is the hand-selected target inside the half-open `[start, end)` window. The window records the estimated closure span, not error bars on the target.

| Character ID | Clip ID | Recording suffix | Between sentences: ms (sample frames) | Full following pause: ms (sample frames) | Exclusive clip end: ms (sample frames) |
| --- | --- | --- | --- | --- | --- |
| Pip / `short` | `v010-short-race` | `narrador` | 1190–1460 (57120–70080) | 3120–3420 (149760–164160) | 3270 (156960) |
| Vela / `tall` | `v010-tall-race` | `mujer` | 1220–1548 (58560–74304) | 3090–3390 (148320–162720) | 3240 (155520) |
| Oro / `broad` | `v010-broad-race` | `varon_grave` | 1620–1775 (77760–85200) | 3850–3950 (184800–189600) | 3900 (187200) |

The clip ends halfway through the quiet following interval, after the `ritmo` decay and before the next phrase (`Zapatillas…`). In cast order, full between-sentence / following-pause RMS was −84.6/−86.4, −73.6/−74.8 and −67.0/−67.5 dBFS. The 10 ms windows centered at the cuts were −87, −72 and −68 dBFS.

## Hand-mark review

FFmpeg decoded the original stereo PCM without resampling (both channels match). I inspected left-channel waveform min/max and 10 ms RMS, plus a 512-sample Hann-window spectrogram summarized as band energy. The table shows each closure window in ms, then **target ms (sample frame)**, then 10 ms RMS in dBFS centered on the target.

| Word / closure | Pip (`short`) | Vela (`tall`) | Oro (`broad`) |
| --- | --- | --- | --- |
| `empieza` /mp/ | 655–780; **685 (32880)**; −19 | 640–745; **665 (31920)**; −12 | 765–960; **810 (38880)**; −19 |
| `pisada` /p/ | 1690–1760; **1725 (82800)**; −53 | 1760–1820; **1790 (85920)**; −54 | 2045–2145; **2095 (100560)**; −47 |
| `marca` /m/ | 2185–2285; **2235 (107280)**; −23 | 2210–2300; **2255 (108240)**; −19 | 2570–2670; **2620 (125760)**; −22 |
| `ritmo` /m/ | 2910–2960; **2935 (140880)**; −32 | 2880–2970; **2925 (140400)**; −23 | 3500–3585; **3545 (170160)**; −25 |

- **`empieza`:** one /mp/ window. The target is in the low-frequency nasal murmur; the quieter /p/ portion before release is −52 at 760 ms, −79 at 730 ms and −58 dBFS at 935 ms, respectively. The audio does not establish a separate lip reopening between /m/ and /p/.
- **`pisada`:** attenuation between the preceding vowel and the release; target RMS is 32, 40 and 32 dB below the respective earlier vowel-side measurements at 1670, 1740 and 2025 ms.
- **`marca`:** voiced closures are not necessarily RMS dips. In Pip, for example, the 1.03–2.34 kHz band falls about 29 dB from 2170 to 2230 ms while broadband RMS changes by about 1 dB.
- **`ritmo`:** mark the resumed low-frequency murmur before /o/, not the quieter preceding /t/ region. For Pip and Vela, the 2890 and 2860 ms windows of that preceding region measure −61 and −62 dBFS.

These are **acoustic estimates**, not physiological lip-contact measurements or a measured lip-sync result. The speech fixture does not author the 1080p24 close-ups or alter the [v0.9 reference](audio-v09.md). The WAVs and ASR files stay local and read-only; no derived audio is needed to use the fixture.

Run the fixture tests without media or FFmpeg:

```sh
umask 077; python3 -B -m unittest discover -s examples -p test_dialogue_voices.py
```

To spot-check a 10 ms window on the local recordings, this reads Pip’s `pisada` target ±240 sample frames and prints mono RMS with no output file:

```sh
ffmpeg -hide_banner -nostdin -i audios/narracion/narracion_prueba_narrador.wav \
  -af 'atrim=start_sample=82560:end_sample=83040,pan=mono|c0=c0,astats=reset=0' \
  -f null -
```
