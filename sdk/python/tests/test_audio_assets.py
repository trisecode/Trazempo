from dataclasses import asdict, replace
import hashlib
import json
from pathlib import Path
import struct
import subprocess
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from trazempo.audio_assets import AudioAsset, AudioAssetError, AudioAssetStatus
from trazempo.audio_assets import check_audio_assets, prepare_audio_asset, relink_audio_asset


def synthesize(path, amplitude=2000, frames=8000):
    pcm = struct.pack(f"<{frames}h", *(
        amplitude if i % 40 < 20 else -amplitude for i in range(frames)))
    path.write_bytes(struct.pack("<4sI4s4sIHHIIHH4sI", b"RIFF", len(pcm) + 36, b"WAVE",
                                 b"fmt ", 16, 1, 1, 16000, 32000, 2, 16, b"data", len(pcm)) + pcm)


class AudioAssetTests(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.original = self.root / "original click.WAV"
        synthesize(self.original)
        self.bundle = self.root / "new audio"

    def prepare(self):
        return prepare_audio_asset(self.original, self.bundle, asset_id="step--1")

    def assert_canonical(self, path):
        probe = subprocess.run([
            "ffprobe", "-v", "error", "-protocol_whitelist", "file", "-f", "wav", "-i", path,
            "-show_entries", "stream=codec_name,sample_rate,channels,duration_ts", "-of", "json",
        ], capture_output=True)
        self.assertEqual((probe.returncode, probe.stderr), (0, b""))
        self.assertEqual(json.loads(probe.stdout)["streams"], [{
            "codec_name": "pcm_s16le", "sample_rate": "48000", "channels": 2, "duration_ts": 24000,
        }])

    def test_wave_becomes_portable_canonical_pcm_without_editing_original(self):
        original = self.original.read_bytes()
        asset = self.prepare()
        data = (self.bundle / asset.prepared_path).read_bytes()
        digest = hashlib.sha256(data).hexdigest()
        self.assertEqual(json.loads(json.dumps(asdict(asset))), {
            "id": "step--1", "prepared_sha256": digest, "sample_frames": 24000,
            "source_path": str(self.original), "source_sha256": hashlib.sha256(original).hexdigest(),
        })
        self.assertEqual(asset.prepared_path, f"audio-assets/{digest}.wav")
        self.assert_canonical(self.bundle / asset.prepared_path)
        samples = struct.unpack("<48000h", data[44:])
        self.assertEqual(samples[::2], samples[1::2])
        self.assertTrue(any(samples))
        self.assertEqual(len(data), 44 + 24000 * 4)
        self.assertEqual(list(self.bundle.rglob("*.wav")), [self.bundle / asset.prepared_path])
        self.assertEqual(list(self.bundle.iterdir()), [self.bundle / "audio-assets"])
        self.assertEqual(self.original.read_bytes(), original)
        repeated = self.root / "separate bundle"
        duplicate = prepare_audio_asset(self.original, repeated, asset_id="duplicate")
        self.assertEqual(duplicate.prepared_path, asset.prepared_path)
        self.assertEqual((repeated / duplicate.prepared_path).read_bytes(), data)
        self.assertEqual(check_audio_assets(repeated, [asset]), {asset.id: AudioAssetStatus("ready")})

    def test_real_mp3_decodes_without_copying_tags_or_altering_source(self):
        mp3 = self.root / "synthetic.mp3"
        result = subprocess.run([
            "ffmpeg", "-nostdin", "-v", "error", "-protocol_whitelist", "file", "-f", "wav",
            "-i", self.original, "-metadata", "title=fixture tag", "-f", "mp3", mp3,
        ], capture_output=True)
        self.assertEqual((result.returncode, result.stdout, result.stderr), (0, b"", b""))
        probe = subprocess.run([
            "ffprobe", "-v", "error", "-protocol_whitelist", "file", "-f", "mp3", "-i", mp3,
            "-show_entries", "stream=codec_name", "-of", "csv=p=0",
        ], capture_output=True)
        self.assertEqual((probe.returncode, probe.stdout, probe.stderr), (0, b"mp3\n", b""))
        before = mp3.read_bytes()
        asset = prepare_audio_asset(mp3, self.bundle, asset_id="effect")
        prepared = self.bundle / asset.prepared_path
        self.assertEqual(asset.sample_frames, 24000)
        self.assertNotIn(b"fixture tag", prepared.read_bytes())
        self.assert_canonical(prepared)
        self.assertTrue(any(prepared.read_bytes()[44:]))
        self.assertEqual(mp3.read_bytes(), before)
        self.assertEqual(check_audio_assets(self.bundle, [asset], check_sources=True),
                         {asset.id: AudioAssetStatus("ready", "ready")})

    def test_decode_does_not_write_a_source_copy_to_destination_scratch(self):
        original = self.original.read_bytes()
        run = subprocess.run

        def decode(*args, **kwargs):
            staged_files = [path for path in self.root.rglob("*") if path.is_file() and path != self.original]
            self.assertNotIn(original, [path.read_bytes() for path in staged_files])
            return run(*args, **kwargs)

        with patch("trazempo.audio_assets.subprocess.run", side_effect=decode):
            asset = self.prepare()
        self.assertEqual(asset.sample_frames, 24000)
        self.assertEqual(self.original.read_bytes(), original)

    def test_aligned_wav_truncation_rejects_riff_and_data_overruns(self):
        original = self.original.read_bytes()
        truncated = self.root / "aligned.wav"
        cut = original[:44 + 8192]
        for index, data in enumerate((cut, cut[:4] + struct.pack("<I", len(cut) - 8) + cut[8:])):
            with self.subTest(riff_size=data[4:8]):
                target = self.root / f"incomplete-{index}"
                truncated.write_bytes(data)
                with self.assertRaisesRegex(AudioAssetError, "truncated WAV"):
                    prepare_audio_asset(truncated, target, asset_id="step")
                self.assertFalse(target.exists())
                self.assertEqual(truncated.read_bytes(), data)
                self.assertEqual(self.original.read_bytes(), original)

    def test_xing_and_info_reject_complete_frame_truncation_on_import_and_relink(self):
        asset = self.prepare()
        prior = self.bundle / asset.prepared_path
        before = prior.read_bytes()
        for marker, args in ((b"Info", ["-b:a", "64k"]), (b"Xing", ["-q:a", "4"])):
            with self.subTest(marker=marker):
                mp3 = self.root / (marker.decode() + ".mp3")
                subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-protocol_whitelist", "file", "-f",
                                "wav", "-i", self.original, *args, "-f", "mp3", mp3], check=True)
                packets = subprocess.check_output(["ffprobe", "-v", "error", "-protocol_whitelist", "file",
                                                   "-f", "mp3", "-i", mp3, "-show_packets", "-of", "json"])
                encoded = mp3.read_bytes()
                intact = prepare_audio_asset(mp3, self.root / f"intact-{mp3.stem}", asset_id="step")
                self.assertEqual(intact.sample_frames, 24000)
                flags_at = encoded.index(marker) + len(marker)
                cut = encoded[:int(json.loads(packets)["packets"][-1]["pos"])]
                if marker == b"Xing":  # Exercise the frame count with no declared byte count.
                    flags, = struct.unpack_from(">I", cut, flags_at)
                    self.assertEqual(flags & 3, 3)
                    cut = cut[:flags_at] + struct.pack(">I", flags & ~2) + cut[flags_at + 4:]
                mp3.write_bytes(cut)
                for relink in (False, True):
                    with self.subTest(relink=relink):
                        target = self.root / f"incomplete-{mp3.stem}-{relink}"
                        with self.assertRaisesRegex(AudioAssetError, "truncated MP3"):
                            if relink:
                                relink_audio_asset(asset, target, source=mp3)
                            else:
                                prepare_audio_asset(mp3, target, asset_id="step")
                        self.assertFalse(target.exists())
                        self.assertEqual(prior.read_bytes(), before)
                        self.assertEqual(mp3.read_bytes(), cut)

    def test_data_outside_riff_never_reaches_a_project(self):
        raw = self.original.read_bytes()
        for length in (4, 28):
            self.assert_damaged(f"outside-{length}.wav", raw[:4] + struct.pack("<I", length) + raw[8:])

    def assert_damaged(self, name, data, message=None):
        path = self.root / name
        path.write_bytes(data)
        prior = prepare_audio_asset(self.original, self.root / (name + '-prior'), asset_id='step')
        for relink in (False, True):
            with self.subTest(name=name, relink=relink):
                target = self.root / f'{name}-{relink}'
                before = {p: p.read_bytes() if p.is_file() else None for p in self.root.rglob('*')}
                with self.assertRaises(AudioAssetError) as error:
                    if relink:
                        relink_audio_asset(prior, target, source=path)
                    else:
                        prepare_audio_asset(path, target, asset_id='step')
                if message is not None:
                    self.assertEqual(str(error.exception), message)
                self.assertFalse(target.exists())
                self.assertEqual(before, {p: p.read_bytes() if p.is_file() else None for p in self.root.rglob('*')})

    def test_id3_padding_preserves_gapless_pcm_and_cannot_hide_a_missing_final_packet(self):
        for tag, args in ((b'Info', ['-b:a', '64k']), (b'Xing', ['-q:a', '4'])):
            name = tag.decode()
            mp3 = self.root / f'{name}.mp3'
            result = subprocess.run(['ffmpeg', '-nostdin', '-v', 'error', '-protocol_whitelist', 'file',
                                     '-i', self.original, *args, '-metadata', 'title=fixture', mp3],
                                    capture_output=True)
            self.assertEqual((result.returncode, result.stdout, result.stderr), (0, b'', b''))
            raw = mp3.read_bytes()
            self.assertEqual(raw[:3], b'ID3')
            first = raw.index(tag) - 13  # MPEG-2 mono: header + 9 bytes of side info.
            self.assertEqual(raw[first], 255)
            packets = subprocess.check_output(['ffprobe', '-v', 'error', '-protocol_whitelist', 'file',
                                               '-show_packets', '-of', 'json', mp3])
            last_packet = int(json.loads(packets)['packets'][-1]['pos'])
            flags_at = first + 13 + len(tag)
            flags, = struct.unpack_from('>I', raw, flags_at)
            self.assertEqual(flags & 3, 3)
            reference = self.root / f'{name}-reference'
            original = prepare_audio_asset(mp3, reference, asset_id='step')
            pcm = (reference / original.prepared_path).read_bytes()
            self.assertEqual(original.sample_frames, 24000)
            if tag == b'Info':
                message = 'FFmpeg could not decode MP3: invalid or ambiguous first frame'
                self.assert_damaged('untagged-padding.mp3', b'\0' + raw[first:], message)
                self.assert_damaged('prefix-junk.mp3', b'\0\x01' + raw, message)
                self.assert_damaged('interstitial-junk.mp3', raw[:first] + b'\0\x01' + raw[first:], message)

            for before, after in ((1, 0), (16, 0), (0, 1), (0, 16), (1, 16), (16, 1)):
                label = f'{name}-{before}-{after}'
                prefix = bytes(before) + raw[:first] + bytes(after)
                intact = prefix + raw[first:]
                padded = self.root / f'{label}.mp3'
                padded.write_bytes(intact)
                for relink in (False, True):
                    with self.subTest(marker=name, before=before, after=after, relink=relink):
                        target = self.root / f'{label}-{relink}'
                        asset = (relink_audio_asset(original, target, source=padded) if relink else
                                 prepare_audio_asset(padded, target, asset_id=original.id))
                        self.assertEqual(asset, replace(original, source_path=str(padded),
                                                        source_sha256=hashlib.sha256(intact).hexdigest()))
                        prepared = target / asset.prepared_path
                        self.assertEqual(prepared.read_bytes(), pcm)
                        self.assertEqual([p for p in target.rglob('*') if p.is_file()], [prepared])
                        self.assertEqual(check_audio_assets(target, [asset], check_sources=True),
                                         {asset.id: AudioAssetStatus('ready', 'ready')})
                        self.assertEqual(padded.read_bytes(), intact)
                        self.assertEqual(mp3.read_bytes(), raw)
                        self.assertEqual((reference / original.prepared_path).read_bytes(), pcm)

                cut = raw[first:last_packet]
                self.assert_damaged(f'{label}-short-bytes.mp3', prefix + cut,
                                    'truncated MP3: Xing/Info byte count exceeds input')
                relative_flags = flags_at - first
                frame_count_only = (cut[:relative_flags] + struct.pack('>I', flags & ~2)
                                    + cut[relative_flags + 4:])
                self.assert_damaged(f'{label}-short-frames.mp3', prefix + frame_count_only,
                                    'truncated MP3: Xing/Info frame count exceeds input')

    def test_seekable_import_and_relink_without_ffmpeg_fd_protocol(self):
        mp3 = self.root / 'legacy.mp3'
        subprocess.run(['ffmpeg', '-v', 'error', '-i', self.original, mp3], check=True)
        run = subprocess.run

        def file_only(command, **kwargs):
            if 'fd:' in command:
                return subprocess.CompletedProcess(command, 1, b'', b'Protocol not found')
            return run(command, **kwargs)

        with patch('trazempo.audio_assets.subprocess.run', side_effect=file_only):
            for source in (self.original, mp3):
                with self.subTest(source=source.name):
                    data = source.read_bytes()
                    asset = prepare_audio_asset(source, self.root / source.stem, asset_id='step')
                    linked = relink_audio_asset(asset, self.root / (source.stem + '-linked'))
                    self.assertEqual(linked, asset)
                    self.assertEqual(linked.sample_frames, 24000)
                    self.assertEqual(source.read_bytes(), data)

    def test_missing_corrupt_and_relinked_media_leave_previous_bundles_alone(self):
        asset = self.prepare()
        prepared = self.bundle / asset.prepared_path
        before = prepared.read_bytes()
        original = self.original.read_bytes()
        self.original.unlink()
        self.assertEqual(check_audio_assets(self.bundle, [asset], check_sources=True),
                         {asset.id: AudioAssetStatus("ready", "missing")})
        self.assertEqual(check_audio_assets(self.bundle, [asset]), {asset.id: AudioAssetStatus("ready")})
        repaired = self.root / "repaired"
        with self.assertRaises(FileNotFoundError):
            relink_audio_asset(asset, repaired)
        self.assertFalse(repaired.exists())
        self.assertEqual(prepared.read_bytes(), before)
        prepared.unlink()
        self.assertEqual(check_audio_assets(self.bundle, [asset], check_sources=True),
                         {asset.id: AudioAssetStatus("missing", "missing")})
        corrupted = before[:-1] + bytes((before[-1] ^ 255,))
        prepared.write_bytes(corrupted)
        self.original.write_bytes(b"broken original")
        self.assertEqual(check_audio_assets(self.bundle, [asset], check_sources=True),
                         {asset.id: AudioAssetStatus("corrupt", "corrupt")})
        with self.assertRaisesRegex(AudioAssetError, "original audio has changed; pass an explicit replacement"):
            relink_audio_asset(asset, repaired)
        self.assertFalse(repaired.exists())
        self.assertEqual(self.original.read_bytes(), b"broken original")
        self.original.write_bytes(original)
        self.assertEqual(relink_audio_asset(asset, repaired), asset)
        self.assertEqual((repaired / asset.prepared_path).read_bytes(), before)
        self.assertEqual(prepared.read_bytes(), corrupted)

        replacement = self.root / "replacement.wav"
        synthesize(replacement, amplitude=4200, frames=4000)
        replacement_bytes = replacement.read_bytes()
        relinked = self.root / "relinked"
        self.original.unlink()
        new = relink_audio_asset(asset, relinked, source=replacement)
        self.assertEqual((new.id, new.sample_frames, new.source_path), (asset.id, 12000, str(replacement)))
        self.assertNotEqual(new.prepared_path, asset.prepared_path)
        self.assertEqual(check_audio_assets(relinked, [new], check_sources=True),
                         {asset.id: AudioAssetStatus("ready", "ready")})
        self.assertEqual((repaired / asset.prepared_path).read_bytes(), before)
        self.assertEqual(prepared.read_bytes(), corrupted)
        self.assertFalse(self.original.exists())
        self.assertEqual(replacement.read_bytes(), replacement_bytes)

    def test_invalid_inputs_never_publish_or_replace_anything(self):
        asset = self.prepare()
        before = (self.bundle / asset.prepared_path).read_bytes()
        invalid = self.root / "invalid.wav"
        invalid.write_bytes(b"#EXTM3U\nfile:///does-not-exist.wav\n")
        truncated = self.root / "truncated.wav"
        truncated.write_bytes(self.original.read_bytes()[:-100])
        empty = self.root / "empty.wav"
        synthesize(empty, frames=0)
        wrong = self.root / "wave disguised.mp3"
        wrong.write_bytes(self.original.read_bytes())
        untouched = self.root / "untouched"
        for source, error, msg in [
            ("https://example.invalid/a.wav", ValueError, "audio source must be a local WAV or MP3 path"),
            ("file:///tmp/a.wav", ValueError, "audio source must be a local WAV or MP3 path"),
            ("../a.wav", ValueError, "audio source must be a local WAV or MP3 path"),
            (self.root / "a.flac", ValueError, "audio source must be a local WAV or MP3 path"),
            (self.root / "missing.wav", FileNotFoundError, "missing.wav"),
            (invalid, AudioAssetError, "FFmpeg could not decode WAV"),
            (truncated, AudioAssetError, "truncated WAV"),
            (empty, AudioAssetError, "invalid prepared WAV"),
            (wrong, AudioAssetError, "FFmpeg could not decode MP3"),
        ]:
            with self.subTest(source=source):
                listed = set(self.root.iterdir())
                with self.assertRaisesRegex(error, msg):
                    relink_audio_asset(asset, untouched, source=source)
                self.assertEqual(set(self.root.iterdir()), listed)
                self.assertEqual((self.bundle / asset.prepared_path).read_bytes(), before)
        with self.assertRaises(FileExistsError):
            prepare_audio_asset(self.original, self.bundle, asset_id="same")
        self.assertEqual((self.bundle / asset.prepared_path).read_bytes(), before)

    def test_record_validation_and_checks_reject_traversal_bad_lengths_and_symlinks(self):
        for bad_id in ("../step", "", "é", "x" * 65, "step/2"):
            with self.subTest(bad_id=bad_id), self.assertRaisesRegex(ValueError, "invalid audio asset id"):
                prepare_audio_asset(self.original, self.bundle, asset_id=bad_id)
        self.assertFalse(self.bundle.exists())
        asset = self.prepare()
        for updates in ({"prepared_sha256": "../a"}, {"source_sha256": "x" * 64},
                        {"sample_frames": True}, {"sample_frames": 0}, {"sample_frames": 1073741815},
                        {"source_path": "relative.wav"}):
            with self.subTest(updates=updates), self.assertRaises(ValueError):
                AudioAsset(**dict(asdict(asset), **updates))
        with self.assertRaisesRegex(ValueError, "duplicate audio asset id 'step--1'"):
            check_audio_assets(self.bundle, [asset, asset])
        self.assertEqual(check_audio_assets(self.bundle, [replace(asset, sample_frames=asset.sample_frames + 1)]),
                         {asset.id: AudioAssetStatus("corrupt")})
        prepared = self.bundle / asset.prepared_path
        outside = self.root / "outside.wav"
        prepared.rename(outside)
        prepared.symlink_to(outside)
        self.assertEqual(check_audio_assets(self.bundle, [asset]), {asset.id: AudioAssetStatus("corrupt")})
        linked = self.root / "linked bundle"
        linked.mkdir()
        (linked / "audio-assets").symlink_to(prepared.parent, target_is_directory=True)
        self.assertEqual(check_audio_assets(linked, [asset]), {asset.id: AudioAssetStatus("corrupt")})

    def test_legacy_project_needs_no_audio_files_or_manifest(self):
        legacy = self.root / "legacy"
        legacy.mkdir()
        graph = legacy / "graph.json"
        graph.write_bytes(b'{"version":3,"canvas":{"width":10,"height":10},"duration":1,"fps":24,"nodes":[]}\n')
        before = graph.read_bytes()
        self.assertEqual(check_audio_assets(legacy), {})
        self.assertEqual(check_audio_assets(legacy, None, check_sources=True), {})
        self.assertEqual(list(legacy.iterdir()), [graph])
        self.assertEqual(graph.read_bytes(), before)
