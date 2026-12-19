"""Behavioral contracts for the v0.11 T9 showcase builder and delivery."""

import json
import tempfile
import unittest
from hashlib import sha256
from pathlib import Path

if __package__:
    from . import objects_showcase as module
    from .cartoon import rgba
    from .cast_v07 import FPS, HEIGHT, WIDTH
else:
    import objects_showcase as module
    from cartoon import rgba
    from cast_v07 import FPS, HEIGHT, WIDTH


def _empty_timeline():
    """The production mix structure with no clips: enough for the helpers."""
    timeline = module.AudioTimeline()
    for kind in ('ambience', 'music', 'effects', 'voice'):
        timeline.add_track(kind, kind)
        timeline.set_track_mix(kind, gain=module._GAINS[kind])
    return timeline


def _build():
    return module.build_showcase(module.Dialogue(), _empty_timeline())


def _tracks_of(scene):
    return module._seconds_tracks(scene)


def _mini_scene():
    scene = module.SceneGraph(WIDTH, HEIGHT, duration=2.0, fps=FPS)
    scene.shape('crate', module.rect((0, 0), (10, 10), fill=rgba('ffffff')))
    return scene


class BuildDeterminism(unittest.TestCase):
    def test_two_builds_are_identical(self):
        scene_a, edits_a, report_a, _ = _build()
        scene_b, edits_b, report_b, _ = _build()
        self.assertEqual(json.dumps(scene_a.snapshot(), sort_keys=True),
                         json.dumps(scene_b.snapshot(), sort_keys=True))
        self.assertEqual(edits_a, edits_b)
        self.assertEqual(report_a, report_b)

    def test_weight_scene_is_deterministic(self):
        heavy_a = json.dumps(module.build_weight_scene('heavy').snapshot(), sort_keys=True)
        heavy_b = json.dumps(module.build_weight_scene('heavy').snapshot(), sort_keys=True)
        self.assertEqual(heavy_a, heavy_b)
        self.assertNotEqual(heavy_a,
                            json.dumps(module.build_weight_scene('light').snapshot(),
                                       sort_keys=True))

    def test_every_motion_track_starts_at_zero(self):
        """The splice holds the pre-window pose with a t=0 key on new tracks."""
        scene, _, _, _ = _build()
        for node in scene.snapshot()['nodes']:
            for channel, keys in node.get('motion', {}).items():
                with self.subTest(node=node['id'], channel=channel):
                    self.assertTrue(isinstance(keys, list) and keys,
                                    f"{node['id']}.{channel}: empty track")
                    self.assertEqual(keys[0][0], 0.0,
                                     f"{node['id']}.{channel}: no hold key at t=0")

    def test_helper_windows_are_increasing_and_inside_the_take(self):
        times = [t for group in (module._W_TIMES, module._D_TIMES,
                                 module._H_TIMES, module._P_TIMES, module._S_TIMES)
                 for t in group.values()]
        self.assertEqual(times, sorted(times))
        self.assertLessEqual(max(times), module.DURATION)


class SpliceBoundary(unittest.TestCase):
    def _window(self, scene, keys, t0=0.5, channel='x', node='crate'):
        return module._Splice(scene).window(t0, lambda: scene.set_keyframes(node, channel, keys))

    def test_matching_boundary_key_merges_without_gap(self):
        scene = _mini_scene()
        scene.set_keyframes('crate', 'x', [(0.0, 5.0, 'hold'), (0.5, 5.0, 'hold')])
        self._window(scene, [(0.5, 5.0, 'hold'), (1.0, 9.0, 'linear')])
        keys = [k for node in scene.snapshot()['nodes'] if node['id'] == 'crate'
                for k in node['motion']['x']]
        self.assertEqual([(round(t * 2.0, 6), v) for t, v, _ in keys],
                         [(0.0, 5.0), (0.5, 5.0), (1.0, 9.0)])

    def test_value_jump_at_the_window_start_is_refused(self):
        scene = _mini_scene()
        scene.set_keyframes('crate', 'x', [(0.0, 5.0, 'hold'), (0.5, 5.0, 'hold')])
        with self.assertRaisesRegex(ValueError, 'boundary gap'):
            self._window(scene, [(0.5, 7.0, 'linear'), (1.0, 9.0, 'linear')])

    def test_mid_scene_track_gets_a_t0_hold_key(self):
        scene = _mini_scene()
        self._window(scene, [(0.5, 3.0, 'hold'), (1.5, 3.0, 'hold')], channel='y')
        keys = [k for node in scene.snapshot()['nodes'] if node['id'] == 'crate'
                for k in node['motion']['y']]
        self.assertEqual([(round(t * 2.0, 6), v) for t, v, _ in keys],
                         [(0.0, 3.0), (0.5, 3.0), (1.5, 3.0)])

    def test_hand_rotation_jumps_are_exempt(self):
        scene = _mini_scene()
        scene.shape('left_hand', module.rect((0, 0), (4, 4), fill=rgba('ffffff')))
        scene.set_keyframes('left_hand', 'rotation',
                            [(0.0, 0.0, 'hold'), (0.5, 10.0, 'linear')])
        self._window(scene, [(0.5, 90.0, 'hold')], node='left_hand', channel='rotation')
        keys = [k for node in scene.snapshot()['nodes'] if node['id'] == 'left_hand'
                for k in node['motion']['rotation']]
        self.assertEqual([(round(t * 2.0, 6), v) for t, v, _ in keys], [(0.5, 90.0)])


class ContactTolerance(unittest.TestCase):
    def test_every_grip_window_stays_within_one_world_pixel(self):
        scene, _, _, actors = _build()
        tracks = _tracks_of(scene)
        rows = module.contact_report(tracks, actors, module._contact_windows(tracks, actors))
        self.assertEqual([row['window'] for row in rows],
                         ['carry-grip', 'carry-grip-far', 'door-handle',
                          'handoff-giver', 'handoff-receiver', 'table-grip'])
        for row in rows:
            with self.subTest(window=row['window']):
                self.assertTrue(row['within'], f"{row['window']}: {row['worst_px']} px")
                self.assertLessEqual(row['worst_px'], 1.0)

    def test_box_root_holds_each_surface_checkpoint(self):
        scene, _, _, _ = _build()
        support = module._support_report(_tracks_of(scene), module._box_prop_view(scene),
                                         module._support_checkpoints())
        self.assertEqual(len(support), 7)
        for row in support:
            with self.subTest(frame=row['frame'], surface=row['surface']):
                self.assertTrue(row['holds'], f"frame {row['frame']}: gap {row['gap']}")


class RefuseOverwrite(unittest.TestCase):
    def test_export_refuses_an_existing_output_and_writes_nothing(self):
        with tempfile.TemporaryDirectory() as scratch:
            output = Path(scratch) / 'bundle'
            output.mkdir()
            (output / 'sentinel.txt').write_text('keep')
            with self.assertRaises(FileExistsError):
                module.export(output)
            self.assertEqual(sorted(p.name for p in output.iterdir()), ['sentinel.txt'])

    def test_publish_refuses_an_existing_target(self):
        with tempfile.TemporaryDirectory() as scratch:
            staged = Path(scratch) / 'staged'
            staged.mkdir()
            (staged / 'take.mp4').write_bytes(b'x')
            existing = Path(scratch) / 'bundle'
            existing.mkdir()
            with self.assertRaises(FileExistsError):
                module.publish(staged, existing)

    def test_redelivery_detects_a_changed_digest(self):
        with tempfile.TemporaryDirectory() as scratch:
            output = Path(scratch) / 'bundle'
            output.mkdir()
            take = output / module.TAKE
            take.write_bytes(b'frames')
            (output / module.PROJECT_DIR).mkdir()
            for name in (module.WEIGHT_TAKE, module.SLOW_TAKE, module.POSTER, module.README):
                (output / name).write_bytes(b'x')
            (output / module.METRICS).write_text(json.dumps(
                {'outputs': {module.TAKE: sha256(b'frames').hexdigest()}}))
            rows = module._already_delivered(output)[1]
            self.assertEqual(rows[module.TAKE], 'matches')
            self.assertEqual(rows[module.WEIGHT_TAKE], 'present')
            take.write_bytes(b'tampered')
            with self.assertRaisesRegex(ValueError, module.TAKE):
                module._already_delivered(output)

    def test_redelivery_reports_a_missing_output(self):
        with tempfile.TemporaryDirectory() as scratch:
            output = Path(scratch) / 'bundle'
            output.mkdir()
            (output / module.METRICS).write_text('{}')
            with self.assertRaises(FileNotFoundError):
                module._already_delivered(output)


def _synthetic_metrics():
    metrics = {key: {} for key in module._METRIC_TOP_KEYS}
    metrics.update(
        version=1, story='synthetic', duration_s=25.0, fps=FPS, frames=600,
        width=WIDTH, height=HEIGHT,
        contacts=[dict(zip(module._METRIC_ROW_FIELDS['contacts'],
                           ('carry-grip', 'pip', 'right', 34, 173, 0.25, True)))],
        support=[dict(zip(module._METRIC_ROW_FIELDS['support'],
                          (20, 'bench', 720.0, 720.0, 0.0, True)))],
        closures=[dict(zip(module._METRIC_ROW_FIELDS['closures'],
                           ('pip', [260, 300], [261, 299], 0.5, True)))],
        mouth={'pip': {'decoded_runs': [[261, 299]]}},
        waveform={'channel_intervals': {'left': {'full': {'lag_samples': 0}}}},
        clock={'video': {'all_pts_and_durations_exact': True}},
        fidelity={'min_psnr_db': 34.0},
        outputs={name: 'a' * 64 for name in module._METRIC_DIGESTED})
    return metrics


class MetricsSchema(unittest.TestCase):
    def test_full_manifest_passes_validation(self):
        metrics = _synthetic_metrics()
        self.assertIs(module.validate_metrics(metrics), metrics)

    def test_missing_top_level_key_is_refused(self):
        metrics = _synthetic_metrics()
        del metrics['fidelity']
        with self.assertRaisesRegex(ValueError, 'fidelity'):
            module.validate_metrics(metrics)

    def test_incomplete_row_is_refused(self):
        metrics = _synthetic_metrics()
        del metrics['contacts'][0]['worst_px']
        with self.assertRaisesRegex(ValueError, 'worst_px'):
            module.validate_metrics(metrics)

    def test_missing_output_digest_is_refused(self):
        metrics = _synthetic_metrics()
        del metrics['outputs'][module.SLOW_TAKE]
        with self.assertRaisesRegex(ValueError, module.SLOW_TAKE):
            module.validate_metrics(metrics)

    def test_non_boolean_clock_flag_is_refused(self):
        metrics = _synthetic_metrics()
        metrics['clock']['video']['all_pts_and_durations_exact'] = 'yes'
        with self.assertRaisesRegex(ValueError, 'boolean'):
            module.validate_metrics(metrics)

    def test_readme_renders_every_published_number(self):
        text = module._README(_synthetic_metrics())
        for fragment in ('worst 0.250 px', '34.0 dB', '0 samples',
                         'True', module.TAKE,
                         module.WEIGHT_TAKE, module.SLOW_TAKE, module.POSTER,
                         module.PROJECT_DIR):
            with self.subTest(fragment=fragment):
                self.assertIn(fragment, text)


if __name__ == '__main__':
    unittest.main()


class Coverage(unittest.TestCase):
    def test_backdrop_and_floor_cover_the_camera_bounds(self):
        from objects_showcase import _camera, _stage
        scene = _stage()
        bounds = _camera()[1]['bounds']
        nodes = {n['id']: n for n in scene.snapshot()['nodes']}
        back = nodes['backdrop']['shape']['geometry']
        left, top = back['origin']
        w, h = back['size']
        self.assertLessEqual(left, bounds[0] - 500)
        self.assertLessEqual(top, bounds[1] - 300)
        self.assertGreaterEqual(left + w, bounds[2] + 500)
        self.assertGreaterEqual(top + h, bounds[3] + 300)
        right = nodes['floor-right']['shape']['geometry']
        self.assertGreaterEqual(right['origin'][0] + right['size'][0], bounds[2] + 400)
        leftband = nodes['floor-left']['shape']['geometry']
        self.assertLessEqual(leftband['origin'][0], bounds[0] - 400)
