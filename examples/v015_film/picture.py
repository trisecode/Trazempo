"""Cut-paper staging and local-second pose keys for The Last Lantern."""
from trazempo.graph import SceneGraph, ellipse, path, rect

W, H, FPS = 1920, 1080, 24
NIGHT, INK, BLUE, SEA, FOAM = '122935', '1e3741', '395a63', '294d55', '5b8080'
PAPER, RED, BRASS, GOLD = 'e9e2c7', 'bd634e', 'a48168', 'ffe2a0'


def rgba(ink):
    return [*bytes.fromhex(ink), 255]


class Stage:
    def __init__(self, seconds):
        self.g = SceneGraph(W, H, duration=seconds, fps=FPS)
        self.root = self.group('paper-stage', [(0, 0, 0, 2)], parent=None)

    def keys(self, node, channel, points, curve='linear'):
        self.g.set_keyframes(node, channel, [(t, v, curve) for t, v in points])

    def group(self, id, poses, parent='paper-stage', order=0):
        self.g.group(id, parent=parent, order=order)
        for axis, channel in enumerate(('x', 'y', 'scale', 'rotation'), 1):
            points = [(p[0], p[axis]) for p in poses if len(p) > axis]
            if points:
                self.keys(id, channel, points)
        return id

    def box(self, id, xy, wh, ink, parent='paper-stage', order=0, oval=False):
        self.g.shape(id, (ellipse if oval else rect)(xy, wh, fill=rgba(ink)), parent=parent, order=order)

    def poly(self, id, xy, ink, parent='paper-stage', order=0):
        commands = [{'op': 'move_to' if not i else 'line_to', 'to': p} for i,p in enumerate(xy)]
        self.g.shape(id, path([*commands, {'op': 'close'}], fill=rgba(ink)), parent=parent, order=order)

    def type(self, id, text, x, y, size, parent):
        self.g.shape(id, {'geometry': {'kind':'text', 'text':text, 'origin':[x,y], 'size':size, 'align':'left'},
                          'fill':rgba(PAPER)}, parent=parent)

    def sea(self, horizon, *, dawn=False, overhead=False):
        self.box('sky', (0,0), (960,540), 'b2a68b' if dawn else BLUE, order=-12)
        if not overhead:
            self.box('moon', (743,57), (92,92), 'ddc4a0' if dawn else '8ea1a0', order=-11, oval=True)
            self.poly('headlands', [(0,horizon+40),(0,horizon-34),(152,horizon-80),(320,horizon-23),
                                   (529,horizon-35),(720,horizon+5),(960,horizon-61),(960,horizon+40)],
                      '767e72' if dawn else INK, order=-10)
        self.box('tide', (0,horizon), (960,540), '4d7578' if dawn else SEA, order=-9)
        for i in range(24):
            x, y = (i*187)%960-24, horizon+11+(i*61)%(523-horizon)
            node = f'tidal-stroke-{i}'
            self.poly(node, [(x,y),(x+42+i%7*9,y-2),(x+31+i%7*9,y+2),(x+7,y+3)], FOAM, order=-8)
            self.keys(node, 'x', [(0,0),(self.g.duration*.55,20+i%4*6),(self.g.duration,43+i%3*8)])

    def room(self, name, *, window=False):
        self.box(name, (0,0), (960,540), INK, order=-12)
        self.poly('floor', [(0,393),(960,358),(960,540),(0,540)], NIGHT, order=-5)
        self.poly('wall-light', [(60,0),(598,0),(665,357),(28,397)], BLUE, order=-10)
        for i in range(6):
            self.box(f'tile-{i}', (34+153*i,409+i%2*38), (85,2), BLUE, order=-4)
        if window:
            self.box('window-frame', (544,63), (338,244), NIGHT, order=-9)
            self.box('window-glass', (561,80), (303,208), '6b8584', order=-8)
            self.poly('window-land', [(561,238),(688,190),(772,227),(864,203),(864,288),(561,288)], SEA, order=-7)

    def tower(self, lit):
        self.poly('island', [(0,408),(0,346),(129,328),(271,358),(409,409),(583,438),(0,513)], NIGHT)
        self.poly('tower', [(120,358),(149,135),(225,135),(246,368)], INK, order=1)
        self.poly('roof', [(129,135),(186,85),(242,135)], NIGHT, order=3)
        self.box('housing', (149,135), (77,47), '3a4750', order=2)
        if lit:
            self.lamp('tower-light', [(0,186,161,.45),(6,186,155,.45),(9,186,159,.39)], order=4)
        self.box('tower-door', (178,300), (23,64), NIGHT, order=2)

    def lamp(self, id, poses, parent='paper-stage', order=7):
        root = self.group(id, poses, parent, order)
        self.box(id+'-halo', (-54,-54), (108,108), '806e52', root, oval=True)
        self.box(id+'-rim', (-15,-19), (30,38), NIGHT, root, 1)
        self.poly(id+'-flame', [(-10,8),(-7,-7),(3,-16),(11,-2),(9,12),(-7,13)], GOLD, root, 2)
        self.box(id+'-handle', (-9,-24), (18,5), BRASS, root, 3)
        return root

    def keeper(self, poses, gaze, reach):
        k = self.group('keeper', poses, order=6)
        self.poly('keeper-coat', [(-41,-106),(19,-106),(38,-18),(-45,-18)], BRASS, k, 2)
        self.box('keeper-seam', (-31,-30), (59,5), NIGHT, k, 3)
        for side in (-1,1):
            toe = self.group(f'boot-{side}', [(0,side*20,-20)], k)
            self.box(f'sole-{side}', (-11,0), (29,20), NIGHT, toe)
            self.keys(toe, 'rotation', [(t,side*r/2) for t,r in reach])
        h = self.group('keeper-cap', [(0,0,-111)], k, 4)
        self.box('keeper-face', (-31,-45), (62,49), BRASS, h, oval=True)
        self.poly('keeper-brim', [(-38,-23),(-18,-58),(22,-52),(52,-28)], RED, h, 1)
        self.box('keeper-visor', (3,-22), (27,9), PAPER, h, 2)
        self.keys(h, 'rotation', gaze)
        a = self.group('keeper-arm', [(0,16,-93)], k, 3)
        self.box('keeper-sleeve', (-8,0), (16,54), 'b29275', a)
        self.box('keeper-mitt', (-8,47), (17,18), NIGHT, a, 1, oval=True)
        self.keys(a, 'rotation', reach)
        return a

    def boat(self, id, poses, *, sail=False, gold=False, pilot=False):
        b = self.group(id, poses, order=5)
        self.poly(id+'-wake', [(-154,15),(-55,2),(75,6),(39,18),(-112,20)], FOAM, b)
        self.poly(id+'-hull', [(-81,-19),(81,-23),(55,12),(-56,15)], RED if sail else BRASS, b, 1)
        self.poly(id+'-gunwale', [(-80,-22),(81,-26),(71,-18),(-75,-14)], PAPER, b, 2)
        if sail:
            self.box(id+'-mast', (-5,-124), (6,112), NIGHT, b, 3)
            self.poly(id+'-canvas', [(1,-119),(61,-31),(4,-40),(-12,-62)], RED, b, 4)
            self.poly(id+'-stitch', [(4,-104),(49,-37),(41,-41)], PAPER, b, 5)
        if gold:
            self.lamp(id+'-cargo', [(0,-11,-31,.55)], b, 4)
        if pilot:
            self.box('pilot-head', (-64,-77), (32,31), PAPER, b, 6, oval=True)
            self.poly('pilot-coat', [(-66,-56),(-35,-59),(-25,-20),(-72,-20)], NIGHT, b, 6)
            tiller = self.group('tiller', [(0,-50,-25),(9,-50,-25,1,0),(10,-50,-25,1,-37),(15,-50,-25,1,-16)], b, 7)
            self.box('tiller-handle', (0,-3), (53,7), BRASS, tiller)
        return b

    def rocks(self, left, right):
        for id, points in [('black-teeth', left), ('far-teeth', right)]:
            self.poly(id, points, NIGHT, order=6)
            x,y = points[1]
            self.poly(id+'-facet', [points[0],points[1],(x-14,y+56),points[2]], INK, order=7)


def build(panel):
    id, duration = panel['id'], panel['end']-panel['start']
    s = Stage(duration)
    if id in ('watch','home'):
        end = id == 'home'
        s.sea(305, dawn=end); s.tower(not end)
        s.boat('homecoming' if end else 'distant-sail', [(0,876,350,.37),(8,714,359,.38),(duration,613,354,.35)], sail=True)
        if end:
            for i in range(5):
                s.box(f'far-lamp-{i}', (616+31*i,301+i%2*4), (7,7), GOLD, oval=True)
        else:
            title = s.group('title', [(0,0,0),(5,0,0),(5.5,0,-235)], order=9)
            s.type('title-lettering','THE LAST LANTERN',290,139,43,title)
            s.type('title-line','A  S T O R Y  O F  T H E  S H O A L S',296,174,14,title)
    elif id in ('ratchet','break'):
        s.room('machine-wall'); s.box('machine', (160,105), (555,324), NIGHT)
        s.box('piston', (214,135), (426,253), SEA)
        wheel = s.group('ratchet-wheel', [(0,437,260)], order=2)
        s.box('wheel-rim', (-104,-104), (208,208), BRASS, wheel, oval=True)
        for i in range(8):
            tooth = s.group(f'tooth-{i}', [(0,0,0,1,i*45)], wheel)
            s.box(f'cog-{i}', (-12,-121), (24,44), BRASS, tooth)
        s.box('wheel-hub', (-72,-72), (144,144), NIGHT, wheel, 1, oval=True)
        s.box('wheel-spoke', (-83,-9), (166,18), BRASS, wheel, 2)
        s.keys(wheel,'rotation',[(0,0),(2.8,78),(3,-12),(8.8,104),(9,0),(13,13)] if id=='ratchet'
               else [(0,0),(4,17),(7.9,43),(8,-11),(10,-11)])
        if id=='ratchet':
            s.lamp('glass-flash', [(0,604,214,0),(12.95,604,214,0),(13,604,214,1.1),(13.5,604,214,0)])
            s.keeper([(0,790,545,1.65),(3,824,550,1.65),(9,766,565,1.65),(15,821,549,1.65)], [(0,-12),(9,-21),(14,13)], [(0,47),(3,78),(9,107),(14,30)])
        else:
            lever = s.group('broken-lever', [(0,480,273,1,-30),(4,480,273,1,-12),(7.95,480,273,1,22),(8,484,279,1,25),(10,629,546,1,175)], order=5)
            s.box('lever-shaft', (-7,-141), (14,141), BRASS, lever)
            s.box('lever-grip', (-22,-156), (44,25), RED, lever)
            s.keeper([(0,724,521,1.32),(7.9,640,519,1.32),(8.4,782,522,1.32),(14,767,524,1.32)], [(0,-32),(8,-12),(10,23)], [(0,78),(4,110),(8,95),(10,-22)])
    elif id in ('answer','teeth','narrows'):
        s.sea(234 if id=='answer' else 172)
        if id=='answer':
            s.boat('red-ferry', [(0,739,351,.60,4),(4,701,365,.62,-4),(7,665,360,.66,4),(13,606,386,.70,-6)], sail=True)
            s.lamp('ferry-flashes', [(0,713,341,0),(4,701,339,.48),(4.55,696,340,0),(7,660,336,.48),(7.55,655,340,0)])
        elif id=='teeth':
            s.rocks([(0,53),(280,136),(392,395),(300,319),(419,540),(0,540)], [(960,90),(841,231),(879,361),(960,420)])
            s.boat('driven-ferry', [(0,748,338,1.24,8),(5,637,358,1.30,-12),(11,465,395,1.40,9),(17,501,381,1.40,-10)], sail=True)
            for j, pts in enumerate([[(0,0),(304,0),(96,101),(0,270)],[(960,0),(656,0),(864,101),(960,270)],[(0,540),(284,540),(91,441),(0,270)],[(960,540),(676,540),(869,441),(960,270)]]):
                s.poly(f'spyglass-mask-{j}', pts, NIGHT, order=10)
        else:
            s.rocks([(0,0),(250,143),(427,375),(348,540),(0,540)], [(960,0),(734,196),(602,403),(829,540),(960,540)])
            s.boat('piloted-skiff', [(0,545,355,.64),(3,558,314,.56,-17),(8,523,257,.42,-8),(13,468,197,.29,-17)], gold=True)
            s.boat('following-ferry', [(0,550,489,1.05),(3,514,445,.86,-22),(8,499,350,.65,-7),(13,465,269,.49,-19)], sail=True)
    elif id in ('mirror','dark'):
        if id=='dark':
            s.room('empty-room', window=True)
            s.box('stool',(317,398),(107,45),BLUE, order=1)
            s.keeper([(0,364,420,1.04),(4,361,458,.96),(10,378,454,.96),(15,374,450,.96)], [(0,22),(4,39),(10,-25),(15,-31)], [(0,13),(4,-19),(10,-7)])
            s.lamp('far-window-light', [(0,783,237,0),(9.95,783,237,0),(10,783,237,.33),(15,783,237,.37)], order=-6)
        else:
            s.sea(320)
            s.poly('platform', [(0,406),(380,351),(455,462),(0,540)], NIGHT)
            s.rocks([(960,0),(730,65),(685,195),(715,377),(641,540),(960,540)], [(960,200),(823,367),(796,487),(960,540)])
            arm = s.keeper([(0,267,400,1.45),(5,289,409,1.45),(10,278,408,1.45),(16,244,407,1.45)], [(0,0),(5,-17),(10,15)], [(0,-18),(5,-100),(10,-98),(16,-30)])
            s.lamp('keeper-lamp', [(0,0,70,.78)], arm)
            s.poly('short-beam', [(397,254),(683,187),(710,339)], '8c7958', order=1)
            s.keys('short-beam','scale',[(0,0),(4.99,0),(5,1),(9.95,1),(10,0)], 'hold')
    elif id in ('mooring','load','release'):
        s.sea(0, overhead=True)
        s.poly('quay-edge', [(0,0),(270,0),(351,540),(0,540)], BLUE)
        for i in range(8):
            s.poly(f'quay-plank-{i}', [(0,i*74),(275+i*11,i*74-8),(275+i*11,i*74-4),(0,i*74+5)], INK, order=1)
        s.box('post', (249,254), (42,42), NIGHT, order=2, oval=True)
        rope = s.group('rope', [(0,270,276),(5,270,276,1,-10),(10,270,276,1,12)], order=3)
        s.poly('rope-fiber', [(0,-2),(124,-20),(221,-6),(125,-13),(0,4)], PAPER, rope)
        if id=='mooring':
            s.boat('empty-skiff', [(0,547,276,1.5,7),(3,536,259,1.5,-9),(6,561,273,1.5,8),(13,528,249,1.5,-6)])
            s.lamp('idea-light', [(0,165,116,.55),(9,165,116,1.03),(13,177,129,.85)])
        elif id=='load':
            s.keeper([(0,225,367,1.12),(5,332,390,1.12),(9,352,412,1.12),(14,250,372,1.12)], [(0,10),(5,20),(9,31)], [(0,-39),(5,-74),(9,-101),(14,9)])
            s.boat('loading-skiff', [(0,465,289,1.25),(8,465,289,1.25),(9,528,299,1.25,-7),(12,463,287,1.25,4),(14,468,290,1.25)])
            s.lamp('lowering-lamp', [(0,288,303,.75),(5,451,253,.58),(8,451,253,.58),(9,514,263,.58),(12,449,251,.58),(14,454,254,.58)])
        else:
            s.keys(rope,'scale',[(0,1),(4.8,1),(5,.85),(10,.30),(13,.23)])
            s.keeper([(0,208,369,1.10),(5,235,374,1.04),(10,227,372,1.04),(16,195,377,1.08)], [(0,24),(5,34),(10,-8)], [(0,-25),(5,-62),(10,-107),(16,-8)])
            s.boat('freed-skiff', [(0,470,290,1.25),(5,478,284,1.25),(10,641,255,1.08,-18),(16,856,191,.87,-14)], gold=True)
    elif id=='stairs':
        s.room('stairwell')
        s.poly('stair-stringer', [(0,82),(960,432),(960,510),(0,160)], BLUE)
        for i in range(12):
            s.box(f'tread-{i}', (i*80,i*29+100),(80,12), PAPER, order=2)
        a = s.keeper([(0,119,139,.85),(2,200,174,.86),(4,268,197,.79),(7,414,250,.85),(10,527,295,.86),(13,680,342,.86),(17,836,408,.83)], [(0,4),(7,12),(13,4),(17,20)], [(0,-63),(2,-72),(4,-60),(7,-73),(10,-59),(13,-71),(17,-58)])
        s.lamp('carried-lamp', [(0,0,73,.84)], a)
    elif id=='path':
        s.sea(0, overhead=True)
        s.rocks([(0,0),(512,0),(410,110),(314,201),(414,299),(253,405),(385,540),(0,540)],
                [(960,0),(794,0),(634,115),(550,203),(659,306),(518,439),(601,540),(960,540)])
        s.boat('gold-path', [(0,449,521,.59,-31),(3,395,417,.56,-45),(6,548,310,.56,-27),(9,429,200,.54,-118),(14,618,31,.48,-47)], gold=True)
    elif id=='tiller':
        s.sea(216)
        s.boat('starboard-close', [(0,544,512,3.12,-7),(4,532,523,3.1,5),(10,527,482,3.21,-11),(15,617,451,3.0,-20),(18,691,424,2.9,-18)], sail=True, pilot=True)
        s.boat('gold-off-bow', [(0,23,290,.20),(4,142,283,.36),(10,249,257,.31),(18,320,239,.21)], gold=True)
    elif id=='quay':
        s.sea(283, dawn=True)
        s.poly('far-quay', [(443,294),(960,247),(960,424),(563,385)], INK, order=1)
        for i,t in enumerate((3,7,11)):
            x,y = 543+i*155,269-i*12
            s.box(f'quay-post-{i}', (x-6,y), (12,91), NIGHT, order=2)
            s.lamp(f'quay-light-{i}', [(0,x,y,0),(t-.05,x,y,0),(t,x,y,.60),(16,x,y,.56)])
        s.boat('arriving-ferry', [(0,59,483,1.17),(7,363,454,.90),(14,519,441,.76),(16,561,437,.72)], sail=True)
        s.boat('arriving-skiff', [(0,332,445,.79),(7,541,425,.67),(14,698,420,.60),(16,705,419,.60)], gold=True)
    else:
        raise ValueError(f'unknown panel {id}')
    return s.g
