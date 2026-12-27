# Makes src/models/*.bin and the lights they are drawn with. All shapes are our own, so they carry the licence of Gumdrop.
# blender --background --factory-startup --python models/make.py -- [name ...]
import bpy, bmesh, sys, os, math, random, struct
import numpy as np
from mathutils import Vector, Matrix
from mathutils.bvhtree import BVHTree
HERE = os.path.dirname(os.path.abspath(__file__)); OUT = os.path.join(HERE, '..', 'src', 'models'); os.makedirs(OUT, exist_ok=True)
BODY, SOFT, METAL, GLASS, LIGHT = range(5)
TAU = math.tau

class Shape:
    """Parts, each a list of points, faces and a material. x is right, y is away, z is up."""
    def __init__(s): s.parts = []
    def add(s, v, f, m, at=(0, 0, 0), turn=(0, 0, 0), size=(1, 1, 1)):
        t = Matrix.Translation(at) @ Matrix.Rotation(turn[2], 4, 'Z') @ Matrix.Rotation(turn[1], 4, 'Y') @ Matrix.Rotation(turn[0], 4, 'X') @ Matrix.Diagonal((*size, 1))
        s.parts.append(([t @ Vector(p) for p in v], f, m)); return s
    def grid(s, rows, m, closed=True, caps=True, **k):
        """Skin over rings of points."""
        n = len(rows[0]); v = [p for r in rows for p in r]; f = []
        for i in range(len(rows) - 1):
            for j in range(n if closed else n - 1):
                a, b = i * n + j, i * n + (j + 1) % n; f.append((a, b, b + n, a + n))
        if caps: f += [tuple(range(n))[::-1], tuple(range((len(rows) - 1) * n, len(rows) * n))]
        return s.add(v, f, m, **k)
    def lathe(s, profile, m, n=40, wave=None, **k):
        """Turns (radius, z) around z."""
        w = wave or (lambda a, z: 1)
        return s.grid([[(max(r, 1e-4) * w(TAU * j / n, z) * math.cos(TAU * j / n), max(r, 1e-4) * w(TAU * j / n, z) * math.sin(TAU * j / n), z) for j in range(n)] for r, z in profile], m, **k)
    def sweep(s, path, size, m, n=20, e=2.6, **k):
        """A rounded band along a path in the xz plane. size(t) gives half its thickness and half its depth."""
        rows, c = [], len(path)
        for i, (x, z) in enumerate(path):
            a, b = path[max(i - 1, 0)], path[min(i + 1, c - 1)]; d = Vector((b[0] - a[0], b[1] - a[1])).normalized(); h, w = size(i / (c - 1))
            rows.append([(x - d[1] * u * h, v * w, z + d[0] * u * h) for u, v in (corner(TAU * j / n, e) for j in range(n))])
        return s.grid(rows, m, **k)
    def box(s, w, d, h, r, m, seg=4, rim=3, **k):
        """A slab with round corners `r` and softly rounded edges."""
        soft = min(r, h / 2) if rim > 1 else 0; soft = min(soft, k.pop('soft', 1e9)); rows = []
        def ring(inset, z):
            o = []
            for q, (sx, sy) in enumerate([(1, 1), (-1, 1), (-1, -1), (1, -1)]):
                for i in range(seg + 1):
                    a = TAU / 4 * (q + i / seg); q_ = max(r - inset, 1e-3); o.append((sx * (w / 2 - r) + q_ * math.cos(a), sy * (d / 2 - r) + q_ * math.sin(a), z))
            return o
        for i in range(rim + 1): a = TAU / 4 * i / rim; rows.append(ring(soft * (1 - math.sin(a)), -h / 2 + soft * (1 - math.cos(a))))
        for i in range(rim + 1): a = TAU / 4 * i / rim; rows.append(ring(soft * (1 - math.cos(a)), h / 2 - soft * (1 - math.sin(a))))
        return s.grid(rows, m, **k)
    def melted(s, balls, m, voxel=0.045, smooth=8, faces=2600, **k):
        """Rounded lumps grown together: (place, half sizes, turn)."""
        bm = bmesh.new()
        for at, size, turn in balls:
            t = Matrix.Translation(at) @ Matrix.Rotation(turn[2], 4, 'Z') @ Matrix.Rotation(turn[1], 4, 'Y') @ Matrix.Rotation(turn[0], 4, 'X') @ Matrix.Diagonal((*size, 1))
            bmesh.ops.create_icosphere(bm, subdivisions=4, radius=1, matrix=t)
        me = bpy.data.meshes.new('m'); bm.to_mesh(me); o = bpy.data.objects.new('m', me); bpy.context.collection.objects.link(o)
        r = o.modifiers.new('r', 'REMESH'); r.mode = 'VOXEL'; r.voxel_size = voxel
        q = o.modifiers.new('s', 'SMOOTH'); q.factor = 0.5; q.iterations = smooth
        d = o.modifiers.new('d', 'DECIMATE'); n = len(o.evaluated_get(bpy.context.evaluated_depsgraph_get()).data.polygons) * 2; d.ratio = min(1, faces / n)
        e = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).data
        s.add([v.co.copy() for v in e.vertices], [tuple(p.vertices) for p in e.polygons], m, **k); bpy.data.objects.remove(o); return s
def corner(a, e): c, d = math.cos(a), math.sin(a); return math.copysign(abs(c) ** (2 / e), c), math.copysign(abs(d) ** (2 / e), d)
def dome(r, h, n=5, z=0): return [(r * math.cos(TAU / 4 * i / n), z + h * math.sin(TAU / 4 * i / n)) for i in range(n + 1)]
def lerp(a, b, t): return a + (b - a) * t
def ring(R, r, n=10): return [(R + r * math.cos(TAU * i / n), r * math.sin(TAU * i / n)) for i in range(n + 1)]

def headphones():
    s = Shape()
    arc = [(1.02 * math.cos(a), 0.1 + 1.12 * math.sin(a)) for a in np.linspace(math.radians(8), math.radians(172), 41)]
    s.sweep(arc, lambda t: (0.045 + 0.035 * math.sin(math.pi * t), 0.10 + 0.10 * math.sin(math.pi * t)), BODY, n=20)
    pad = [(0.945 * math.cos(a), 0.1 + 1.035 * math.sin(a)) for a in np.linspace(math.radians(42), math.radians(138), 25)]
    s.sweep(pad, lambda t: (0.075 * min(1, 5 * min(t, 1 - t) + 0.25), 0.185 * min(1, 5 * min(t, 1 - t) + 0.4)), SOFT, n=16, e=2.2)
    for k in (-1, 1):
        s.sweep([(k * x, z) for x, z in [(1.03, 0.42), (1.06, 0.2), (1.075, 0.0), (1.07, -0.18)]], lambda t: (0.03, 0.075), METAL, n=14)
        o = dict(at=(k * 0.93, 0, -0.32), turn=(0, k * TAU / 4 + k * 0.10, 0), size=(1.2, 0.98, 1))
        s.lathe([(0.0, -0.02), (0.36, -0.02), (0.43, 0.0), (0.455, 0.05), (0.45, 0.12), (0.42, 0.175), (0.36, 0.205)], BODY, n=44, **o)
        s.lathe([(0.36, 0.205), (0.345, 0.218), (0.33, 0.205)], METAL, n=44, caps=False, **o)
        s.lathe([(0.33, 0.205), (0.22, 0.198), (0.0, 0.19)], BODY, n=44, **o)
        s.lathe([(0.315 + 0.125 * math.cos(a), -0.10 + 0.115 * math.sin(a)) for a in np.linspace(0, TAU, 15)], SOFT, n=40, caps=False, **o)
        s.lathe([(0.0, -0.05), (0.32, -0.05)], GLASS, n=30, **o)
    s.box(0.03, 0.10, 0.03, 0.012, LIGHT, at=(1.10, -0.30, -0.70), rim=2, seg=2)
    return s
def buds():
    s = Shape()
    # One shows its outside and the other the side that goes into the ear.
    for k, x, turn in ((1, -0.50, (0.10, -0.22, -TAU / 4 + 0.35)), (-1, 0.50, (0.06, 0.20, -TAU / 4 + 0.75))):
        t = Matrix.Translation((x, 0, 0.0)) @ Matrix.Rotation(turn[2], 4, 'Z') @ Matrix.Rotation(turn[0], 4, 'Y') @ Matrix.Rotation(turn[1], 4, 'X') @ Matrix.Diagonal((k, 1, 1, 1))
        def put(f, *a, **kw):
            n = len(s.parts); f(*a, **kw)
            for i in range(n, len(s.parts)): v, fa, m = s.parts[i]; s.parts[i] = ([t @ p for p in v], [x[::-1] for x in fa] if k < 0 else fa, m)
        put(s.melted, [((0.06, 0, 0.04), (0.25, 0.37, 0.39), (0, 0, 0)), ((0.03, 0.04, -0.17), (0.21, 0.27, 0.27), (0, 0, 0)), ((-0.14, 0.07, 0.10), (0.22, 0.24, 0.24), (0, 0, 0))], BODY, voxel=0.035, smooth=8, faces=2400)
        tip = dict(at=(-0.28, 0.12, 0.15), turn=(0, -TAU / 4 - 0.22, -0.38))
        put(s.lathe, [(0.135, -0.06), (0.125, 0.10)], METAL, n=26, **tip)
        put(s.lathe, [(0.12, 0.08), (0.205, 0.075), (0.222, 0.115), (0.212, 0.18), (0.175, 0.25), (0.125, 0.285), (0.095, 0.275), (0.085, 0.21), (0.0, 0.21)], SOFT, n=30, **tip)
        face = dict(at=(0.285, -0.015, 0.055), turn=(0, TAU / 4 - 0.02, -0.04))
        put(s.lathe, [(0.262, -0.07), (0.262, 0.02), (0.248, 0.036), (0.230, 0.028)], METAL, n=40, caps=False, **face)
        put(s.lathe, [(0.233, 0.018), (0.18, 0.034), (0.09, 0.042), (0.0, 0.045)], GLASS, n=40, **face)
        put(s.lathe, dome(0.024, 0.012, 3), LIGHT, n=12, at=(0.318, -0.02, 0.205), turn=(0, TAU / 4 - 0.02, -0.04))
    return s
def speaker():
    s = Shape(); up = (TAU / 4, 0, 0); w, h, d = 1.10, 1.72, 0.92; f = -d / 2
    s.box(w, h, d, 0.16, BODY, seg=8, rim=5, turn=up, soft=0.07)
    s.box(w - 0.13, h - 0.13, 0.05, 0.11, SOFT, seg=8, rim=3, at=(0, f - 0.004, 0), turn=up, soft=0.018)
    def driver(z, r, deep):
        o = dict(at=(0, f - 0.026, z), turn=up)
        s.lathe([(r * 1.13, -0.01), (r * 1.13, 0.022), (r * 1.07, 0.036), (r, 0.026)], METAL, n=48, caps=False, **o)
        s.lathe([(r * 1.02, 0.02), (r * 0.94, 0.040), (r * 0.84, 0.034), (r * 0.80, 0.008)], GLASS, n=48, caps=False, **o)
        s.lathe([(r * 0.81, 0.012), (r * 0.36, -0.075 if deep else -0.02)], SOFT, n=48, caps=False, **o)
        s.lathe([(r * 0.37, -0.08 if deep else -0.03), *dome(r * 0.35, 0.07, 6, -0.06 if deep else -0.02)], METAL, n=36, caps=False, **o)
    driver(-0.27, 0.37, True); driver(0.43, 0.185, False)
    s.box(0.13, 0.026, 0.012, 0.0129, LIGHT, at=(0, f - 0.032, -0.745), turn=up, seg=3, rim=2)
    for x in (-0.36, 0.36):
        for y in (-0.28, 0.28): s.lathe([(0.07, -h / 2 - 0.05), (0.08, -h / 2 + 0.02)], SOFT, n=20, at=(x, y, 0))
    return s
def mouse():
    s = Shape(); n = 44
    prof = lambda t: (0.60 * (max(0, 1 - abs(2 * t - 1) ** 3.0)) ** 0.5 * (1 - 0.07 * math.sin(math.pi * t) ** 6) * lerp(0.95, 1.03, t), 0.50 * (max(0, 1 - abs(2 * t - 1) ** 2.7)) ** 0.5 * (0.74 + 0.40 * math.sin(math.pi * min(1, t * 0.86)) ** 1.5) )
    ts = [0.5 - 0.5 * math.cos(math.pi * i / 34) for i in range(1, 34)]
    def shell(lo, hi, grow, m, a0=0, a1=TAU, closed=True):
        rows = []
        for t in ts:
            w, h = prof(t); r = []
            for j in range(n):
                a = a0 + (a1 - a0) * j / (n if closed else n - 1); c, d = corner(a, 2.35); r.append((c * (w + grow), lerp(-1, 1, t), min(hi, max(lo, d * h * (1 if d > 0 else 0.5)) ) + grow * (d > 0)))
            rows.append(r)
        s.grid(rows, m, closed=closed, caps=closed)
    shell(-0.13, 9, 0, BODY)
    base = [(-0.10, 0.012), (-0.03, 0.018), (0.035, 0.012)]
    s.grid([[(x * (1 + g), y * (1 + g * 0.6), z) for x, y in outline(prof)] for z, g in [(-0.15, -0.05), *base, (0.05, -0.02)]], SOFT)
    top = lambda y: prof((y + 1) / 2)[1]
    # The line between the buttons, and the wheel in it.
    line = [(y, top(y)) for y in np.linspace(-0.955, -0.02, 26)]
    s.grid([[(x, y, z + g) for x, g in [(-0.014, -0.02), (-0.014, 0.003), (0.014, 0.003), (0.014, -0.02)]] for y, z in line], GLASS)
    s.box(0.17, 0.46, 0.10, 0.083, GLASS, at=(0, -0.50, top(-0.50) - 0.035), turn=(0.23, 0, 0), rim=3, seg=6, soft=0.02)
    s.lathe([(0.10, -0.055), (0.165, -0.052), (0.18, -0.03), (0.18, 0.03), (0.165, 0.052), (0.10, 0.055)], METAL, n=48, wave=lambda a, z: 1 + 0.02 * math.cos(24 * a), at=(0, -0.50, top(-0.50) - 0.06), turn=(0, TAU / 4, 0))
    s.box(0.045, 0.12, 0.03, 0.02, LIGHT, at=(0, -0.14, top(-0.14) - 0.004), turn=(0.12, 0, 0), rim=2)
    return s
def outline(prof):
    side = [0.5 - 0.5 * math.cos(math.pi * i / 30) for i in range(31)]
    return [(prof(t)[0], lerp(-1, 1, t)) for t in side] + [(-prof(t)[0], lerp(-1, 1, t)) for t in side[-2:0:-1]]
def keyboard():
    s = Shape(); w, d = 2.5, 0.98; tilt = 0.10
    s.box(w, d, 0.13, 0.12, SOFT, seg=6, rim=3, turn=(tilt, 0, 0), soft=0.04)
    s.box(w - 0.015, d - 0.015, 0.05, 0.115, METAL, seg=6, rim=2, at=(0, -0.0045, 0.045), turn=(tilt, 0, 0), soft=0.012)
    s.box(w - 0.07, d - 0.07, 0.03, 0.09, SOFT, seg=6, rim=2, at=(0, -0.0065, 0.062), turn=(tilt, 0, 0), soft=0.01)
    rows = [[1] * 13 + [1], [1.5] + [1] * 11 + [1.5], [1.8] + [1] * 10 + [2.2], [2.3] + [1] * 9 + [2.7], [1.3, 1.3, 1.3, 5.6, 1.3, 1.3, 1.9]]
    unit, gap = (w - 0.17) / 14, 0.026; pitch = (d - 0.17) / 5
    for r, row in enumerate(rows):
        x, k = -(w - 0.17) / 2, (w - 0.17) / (sum(row) * unit)
        for i, u in enumerate(row):
            l = u * unit * k; y = (d - 0.17) / 2 - pitch * (r + 0.5)
            m = LIGHT if (r, i) == (2, len(rows[2]) - 1) else SOFT if u > 1 and r != 4 or r == 4 and i != 3 else BODY
            z = 0.105; c, q = math.cos(tilt), math.sin(tilt)
            s.box(l - gap, pitch - gap, 0.075, 0.03, m, seg=2, rim=2, at=(x + l / 2, y * c - z * q, y * q + z * c), turn=(tilt, 0, 0), soft=0.018); x += l
    return s
def gamepad():
    s = Shape()
    b = [((0, 0.0, 0.0), (0.66, 0.42, 0.20), (0, 0, 0)), ((0, -0.16, 0), (0.46, 0.30, 0.18), (0, 0, 0)), ((-0.50, 0.08, 0.0), (0.42, 0.40, 0.21), (0, 0, 0)), ((0.50, 0.08, 0.0), (0.42, 0.40, 0.21), (0, 0, 0))]
    for k in (-1, 1): b += [((k * (0.63 + 0.17 * t), -0.02 - 0.55 * t, -0.03 - 0.12 * t), (0.31 - 0.05 * t, 0.30 - 0.03 * t, 0.20 - 0.01 * t), (0, 0, 0)) for t in np.linspace(0, 1, 7)]
    s.melted(b, BODY, voxel=0.036, smooth=14, faces=4200)
    for k in (-1, 1):
        s.box(0.44, 0.17, 0.13, 0.065, SOFT, at=(k * 0.56, 0.44, 0.015), turn=(0, 0, k * -0.16), seg=5, rim=3)
        x, y = k * 0.29, -0.20
        s.lathe([(0.205, 0.10), (0.205, 0.185), (0.19, 0.20), (0.165, 0.195), (0.15, 0.15)], METAL, n=36, at=(x, y, 0), caps=False)
        s.lathe([(0.155, 0.12), (0.10, 0.18), (0.07, 0.25)], GLASS, n=26, at=(x, y, 0))
        s.lathe([(0.07, 0.24), (0.135, 0.255), (0.15, 0.275), (0.148, 0.30), (0.125, 0.318), (0.10, 0.305), (0.0, 0.292)], SOFT, n=34, at=(x, y, 0))
    s.lathe([(0.0, 0.19), (0.185, 0.19), (0.18, 0.215), (0.0, 0.222)][::1], GLASS, n=32, at=(-0.60, 0.13, 0))
    for t in (0, TAU / 4): s.box(0.30, 0.095, 0.06, 0.03, SOFT, at=(-0.60, 0.13, 0.235), turn=(0, 0, t), rim=2, seg=3, soft=0.02)
    for i in range(4): a = TAU / 4 * i; s.lathe([(0.062, 0.17), (0.062, 0.235), (0.05, 0.252), (0.0, 0.258)], LIGHT if i == 3 else SOFT, n=20, at=(0.60 + 0.125 * math.cos(a), 0.13 + 0.125 * math.sin(a), 0))
    s.box(0.34, 0.035, 0.03, 0.015, LIGHT, at=(0, 0.24, 0.192), rim=2, turn=(-0.12, 0, 0))
    for k in (-1, 1): s.lathe([(0.032, 0.17), (0.032, 0.215), (0.0, 0.222)], SOFT, n=14, at=(k * 0.17, 0.10, 0))
    return s
def phone():
    s = Shape(); w, h, d = 0.98, 2.0, 0.11; up = (TAU / 4, 0, 0)
    s.box(w, h, d, 0.17, METAL, seg=8, rim=4, turn=up, soft=0.035)
    s.box(w - 0.035, h - 0.035, 0.03, 0.155, GLASS, seg=8, rim=2, at=(0, -d / 2 + 0.008, 0), turn=up, soft=0.008)
    s.box(w - 0.035, h - 0.035, 0.03, 0.155, BODY, seg=8, rim=2, at=(0, d / 2 - 0.008, 0), turn=up, soft=0.008)
    s.box(0.24, 0.62, 0.05, 0.119, METAL, seg=8, rim=3, at=(-0.27, d / 2 + 0.018, 0.60), turn=up, soft=0.02)
    for z in (0.47, 0.73): s.lathe([(0.095, 0), (0.095, 0.03), (0.08, 0.036), (0.072, 0.02), (0.0, 0.026)], GLASS, n=28, at=(-0.27, d / 2 + 0.035, z), turn=(-TAU / 4, 0, 0))
    s.box(0.20, 0.045, 0.012, 0.0224, SOFT, seg=5, rim=2, at=(0, -d / 2 - 0.008, 0.88), turn=up)
    s.box(0.30, 0.018, 0.008, 0.0089, LIGHT, seg=3, rim=2, at=(0, -d / 2 - 0.009, -0.92), turn=up)
    for z in (0.42, 0.18): s.box(0.02, 0.05, 0.20, 0.009, METAL, at=(w / 2 + 0.004, 0, z), rim=2, seg=2)
    return s

def mesh(shape):
    """One mesh of all parts, with the points where it is sharp doubled."""
    bm = bmesh.new(); mat = []
    for v, f, m in shape.parts:
        q = [bm.verts.new(p) for p in v]
        for x in f:
            try: a = bm.faces.new([q[i] for i in x]); a.material_index = m; a.smooth = True
            except ValueError: pass
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=2e-4); bmesh.ops.dissolve_degenerate(bm, edges=bm.edges, dist=1e-5)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces); bmesh.ops.triangulate(bm, faces=bm.faces)
    me = bpy.data.meshes.new('x'); bm.to_mesh(me); bm.free()
    for i in range(5): me.materials.append(None)
    me.set_sharp_from_angle(angle=math.radians(42)); return me
def shade(me, rays=96, far=1.1):
    """How much of the light around each corner is not in the way."""
    t = BVHTree.FromPolygons([v.co for v in me.vertices], [tuple(p.vertices) for p in me.polygons]); random.seed(1); d = []
    for i in range(rays): z = 1 - 2 * (i + 0.5) / rays; a = i * 2.399963; r = math.sqrt(1 - z * z); d.append(Vector((r * math.cos(a), r * math.sin(a), z)))
    def one(p, n):
        s = w = 0
        for x in d:
            c = x.dot(n)
            if c < 0.05: continue
            hit = t.ray_cast(p + n * 0.006, x, far)[3]; w += c; s += c * (1 if hit is None else min(1, hit / far) ** 1.2)
        return s / w
    return one
def save(name, me):
    light, seen, v, tri = shade(me), {}, [], []
    co = np.array([p.co for p in me.vertices]); mid = (co.max(0) + co.min(0)) / 2; size = np.linalg.norm(co - mid, axis=1).max()
    for p in me.polygons:
        t = []
        for l in p.loop_indices:
            i, n = me.loops[l].vertex_index, me.corner_normals[l].vector
            k = (i, p.material_index, *(round(x * 30) for x in n))
            if k not in seen:
                q = (me.vertices[i].co - Vector(mid)) / size
                # Here y goes away and z up; there y goes up and z comes nearer.
                seen[k] = len(v); v.append((q.x, q.z, -q.y, n.x, n.z, -n.y, light(me.vertices[i].co, n), p.material_index))
            t.append(seen[k])
        tri.append(t)
    b = struct.pack('<HH', len(v), len(tri))
    for q in v: b += struct.pack('<hhhbbbBB', *(round(x * 32767) for x in q[:3]), *(round(x * 127) for x in q[3:6]), round(q[6] * 255), q[7]) + b'\0'
    for t in tri: b += struct.pack('<HHH', *t)
    open(os.path.join(OUT, name + '.bin'), 'wb').write(b); print(f'== {name}: {len(v)} points, {len(tri)} triangles, {len(b) // 1024} KB')

def lights():
    """A ball of each material in a small studio. What a point looks like depends on where it faces, so one picture of the ball is all the light the bar needs."""
    sc = bpy.context.scene; sc.render.engine = 'CYCLES'; sc.cycles.samples = 512; sc.cycles.use_denoising = False
    sc.render.resolution_x = sc.render.resolution_y = 64; sc.render.film_transparent = True; sc.view_settings.view_transform = 'Standard'
    for o in list(bpy.data.objects): bpy.data.objects.remove(o)
    w = bpy.data.worlds.new('w'); sc.world = w; w.use_nodes = True; bg = next(n for n in w.node_tree.nodes if n.type == 'BACKGROUND'); bg.inputs[0].default_value = (0.55, 0.62, 0.75, 1); bg.inputs[1].default_value = 0.34
    c = bpy.data.cameras.new('c'); c.type = 'ORTHO'; c.ortho_scale = 2; co = bpy.data.objects.new('c', c); co.location = (0, -6, 0); co.rotation_euler = (TAU / 4, 0, 0); sc.collection.objects.link(co); sc.camera = co
    def lamp(at, size, power, colour=(1, 1, 1)):
        l = bpy.data.lights.new('l', 'AREA'); l.shape = 'RECTANGLE'; l.size, l.size_y = size; l.energy = power; l.color = colour; o = bpy.data.objects.new('l', l); o.location = at; o.rotation_euler = (-Vector(at)).to_track_quat('-Z', 'Y').to_euler(); sc.collection.objects.link(o)
    lamp((-2.6, -3.0, 3.4), (2.6, 1.6), 175); lamp((3.8, -0.6, 1.4), (0.7, 3.4), 120, (0.86, 0.92, 1)); lamp((-3.4, 2.4, 0.4), (0.8, 3.2), 130); lamp((0, -1.0, -4), (3, 2), 22, (0.8, 0.88, 1))
    bpy.ops.mesh.primitive_uv_sphere_add(segments=128, ring_count=64, radius=1); o = bpy.context.object; bpy.ops.object.shade_smooth()
    m = bpy.data.materials.new('m'); m.use_nodes = True; o.data.materials.append(m); p = next(n for n in m.node_tree.nodes if n.type == 'BSDF_PRINCIPLED')
    out = b''
    for name, colour, rough, metal, coat in [('body', (0.76, 0.77, 0.80), 0.34, 0, 0.5), ('soft', (0.045, 0.048, 0.055), 0.52, 0, 0), ('metal', (0.72, 0.73, 0.76), 0.24, 1, 0), ('glass', (0.008, 0.009, 0.012), 0.10, 0, 1)]:
        p.inputs['Base Color'].default_value = (*colour, 1); p.inputs['Roughness'].default_value = rough; p.inputs['Metallic'].default_value = metal; p.inputs['Coat Weight'].default_value = coat; p.inputs['Coat Roughness'].default_value = 0.08
        f = os.path.join(bpy.app.tempdir, 'l.png'); sc.render.filepath = f; sc.render.image_settings.file_format = 'PNG'; bpy.ops.render.render(write_still=True)
        i = bpy.data.images.load(f, check_existing=False); a = np.array(i.pixels[:]).reshape(64, 64, 4)[::-1]; bpy.data.images.remove(i)
        # The corners outside the ball get the colour of its rim, so nothing dark bleeds in.
        y, x = np.mgrid[0:64, 0:64]; u, q = (x - 31.5) / 32, (y - 31.5) / 32; r = np.sqrt(u * u + q * q); k = np.where(r > 0.95, 0.95 / np.maximum(r, 1e-6), 1)
        a = a[np.clip((q * k * 32 + 31.5).round().astype(int), 0, 63), np.clip((u * k * 32 + 31.5).round().astype(int), 0, 63), :3]
        out += (a.clip(0, 1) * 255).round().astype(np.uint8).tobytes(); print('== light', name, a.mean((0, 1)).round(2))
    open(os.path.join(OUT, 'lights.bin'), 'wb').write(out)

args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
for n in args or ['lights', 'headphones', 'buds', 'speaker', 'mouse', 'keyboard', 'gamepad', 'phone']:
    lights() if n == 'lights' else save(n, mesh(globals()[n]()))
