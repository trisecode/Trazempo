import json
import math
import unittest

from . import objects_showcase, parcel_arrival
from .facing_objects import _oriented_graph
from .facing_parcel import _retake_graph
from .objects_hands import _envelope, _forearm, _value
from .vela_door import door_performance


class VelaDoor(unittest.TestCase):
    def test_greet_in_front_of_the_face_after_releasing_the_door(self):
        graph, contacts = parcel_arrival.build(2)
        source = json.loads(_retake_graph(json.dumps(graph).encode(), 2, 'vela', parcel_arrival._look_back))
        self.check_performance(source, {'contacts': contacts})

    def test_elbow_follows_left_profile_in_the_object_showcase(self):
        audio = objects_showcase.AudioTimeline()
        for track in ('ambience', 'music', 'effects', 'voice'):
            audio.add_track(track, track)
        scene, _, _, actors = objects_showcase.build_showcase(objects_showcase.Dialogue(), audio)
        tracks = objects_showcase._seconds_tracks(scene)
        windows = objects_showcase._contact_windows(tracks, actors)
        contacts = objects_showcase._contacts_document(scene, tracks, actors, windows)
        self.check_performance(_oriented_graph(json.loads(scene.to_json())), contacts)

    def check_performance(self, source, contacts):
        original = json.dumps(source)
        result = door_performance(source, contacts)
        self.assertEqual(json.dumps(source), original)
        old, new = ({n['id']: n for n in scene['nodes']} for scene in (source, result))
        for name in old:
            if not name.startswith(('vela--near_arm', 'vela--far_arm', 'vela--near_hand', 'vela--far_hand')) and name != 'vela':
                self.assertEqual(old[name], new[name], name)
        grip = next(c for c in contacts['contacts'] if c['id'] == 'door-handle')
        duration = source['duration']
        for side in ('near', 'far'):
            arm = new[f'vela--{side}_arm']
            hand = new[f'vela--{side}_hand']
            self.assertEqual(arm['arm']['bend'], 'clockwise')
            envelope = _envelope(arm['arm'])
            last = None
            for tick in range(round(duration * 96) + 1):
                t = tick / 96
                p = t / duration
                (x, y), tangent = _forearm(arm, p, envelope)
                angle = _value(hand, 'rotation', p)
                self.assertLess(abs(math.remainder(tangent - angle, 360)), 1)
                if last is not None:
                    self.assertLess(abs(angle - last), 6)
                last = angle
                if side == 'near':
                    self.assertGreater(x, 105 if y < 0 else 0)
                    if grip['t0'] <= t <= grip['t1']:
                        shift = _value(new['vela'], 'x', p) - _value(old['vela'], 'x', p)
                        self.assertAlmostEqual(x, _value(old[arm['id']], 'x', p) + shift / _value(new['vela'], 'scale', p), delta=.06)
                        self.assertAlmostEqual(y, _value(old[arm['id']], 'y', p), delta=.06)
        if duration == 10:
            self.assertLess(_value(new['vela--near_arm'], 'y', .45), -40)
