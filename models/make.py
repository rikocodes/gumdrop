# Makes src/models/*.bin and the lights they are drawn with. All shapes are our own, so they carry the licence of Gumdrop.
# blender --background --factory-startup --python models/make.py -- [name ...]
import bpy, bmesh, sys, os, math, random, struct
import numpy as np
from mathutils import Vector, Matrix
from mathutils.bvhtree import BVHTree
HERE = os.path.dirname(os.path.abspath(__file__)); OUT = os.path.join(HERE, '..', 'src', 'models'); os.makedirs(OUT, exist_ok=True)
BODY, SOFT, METAL, GLASS, WHITE, LIGHT = range(6)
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
def dome(r, h, n=5, z=0): return [(r * math.cos(TAU / 4 * i / n), z + h * math.sin(TAU / 4 * i / n)) for i in range(n + 1)]

def pair(s, places, one):
    """The same bud twice, the second as in a mirror: (side, place, turn)."""
    for k, at, turn in places:
        t = Matrix.Translation(at) @ Matrix.Rotation(turn[2], 4, 'Z') @ Matrix.Rotation(turn[0], 4, 'Y') @ Matrix.Rotation(turn[1], 4, 'X') @ Matrix.Diagonal((k, 1, 1, 1))
        def put(f, *a, **kw):
            n = len(s.parts); f(*a, **kw)
            for i in range(n, len(s.parts)): v, fa, m = s.parts[i]; s.parts[i] = ([t @ p for p in v], [x[::-1] for x in fa] if k < 0 else fa, m)
        one(put)
    return s

def buds():
    s = Shape()
    # One shows its outside and the other the side that goes into the ear.
    def one(put):
        put(s.melted, [((0.06, 0, 0.04), (0.25, 0.37, 0.39), (0, 0, 0)), ((0.03, 0.04, -0.17), (0.21, 0.27, 0.27), (0, 0, 0)), ((-0.14, 0.07, 0.10), (0.22, 0.24, 0.24), (0, 0, 0))], BODY, voxel=0.035, smooth=8, faces=2400)
        tip = dict(at=(-0.28, 0.12, 0.15), turn=(0, -TAU / 4 - 0.22, -0.38))
        put(s.lathe, [(0.135, -0.06), (0.125, 0.10)], METAL, n=26, **tip)
        put(s.lathe, [(0.12, 0.08), (0.205, 0.075), (0.222, 0.115), (0.212, 0.18), (0.175, 0.25), (0.125, 0.285), (0.095, 0.275), (0.085, 0.21), (0.0, 0.21)], SOFT, n=30, **tip)
        face = dict(at=(0.285, -0.015, 0.055), turn=(0, TAU / 4 - 0.02, -0.04))
        put(s.lathe, [(0.262, -0.07), (0.262, 0.02), (0.248, 0.036), (0.230, 0.028)], METAL, n=40, caps=False, **face)
        put(s.lathe, [(0.233, 0.018), (0.18, 0.034), (0.09, 0.042), (0.0, 0.045)], GLASS, n=40, **face)
        put(s.lathe, dome(0.024, 0.012, 3), LIGHT, n=12, at=(0.318, -0.02, 0.205), turn=(0, TAU / 4 - 0.02, -0.04))
    return pair(s, ((1, (-0.50, 0, 0), (0.10, -0.22, -TAU / 4 + 0.35)), (-1, (0.50, 0, 0), (0.06, 0.20, -TAU / 4 + 0.75))), one)

def stems():
    """White ones with a stem."""
    s = Shape()
    def one(put):
        stem = [((0.10 + 0.05 * i / 24, -0.16 - 0.05 * i / 24, 0.26 - 0.72 * i / 24), (0.122, 0.122, 0.122), (0, 0, 0)) for i in range(25)]
        put(s.melted, [((0.0, 0.0, 0.32), (0.27, 0.32, 0.29), (0, 0, 0)), ((-0.15, 0.08, 0.32), (0.20, 0.22, 0.22), (0, 0, 0)), ((0.06, -0.10, 0.20), (0.17, 0.18, 0.24), (0, 0, 0))] + stem, WHITE, voxel=0.028, smooth=10, faces=3200)
        tip = dict(at=(-0.27, 0.14, 0.33), turn=(0, -TAU / 4 - 0.12, -0.42))
        put(s.lathe, [(0.128, -0.06), (0.122, 0.10)], METAL, n=26, **tip)
        put(s.lathe, [(0.12, 0.07), (0.19, 0.065), (0.212, 0.10), (0.205, 0.16), (0.170, 0.225), (0.125, 0.255), (0.10, 0.245), (0.09, 0.19)], WHITE, n=30, caps=False, **tip)
        put(s.lathe, [(0.092, 0.20), (0.0, 0.205)], SOFT, n=24, **tip)
        # The dark openings for sound, and the end of the stem.
        put(s.lathe, dome(1, 1, 5), SOFT, n=24, at=(0.222, 0.10, 0.43), turn=(0, TAU / 4 - 0.35, 0.36), size=(0.042, 0.10, 0.045))
        put(s.lathe, [(0.116, 0.05), (0.1225, 0.045), (0.1225, 0.0), (0.112, -0.024), (0.0, -0.028)], METAL, n=28, at=(0.15, -0.21, -0.56))
    return pair(s, ((1, (-0.43, 0, 0), (0.10, -0.10, -TAU / 4 + 0.35)), (-1, (0.43, 0, 0), (0.06, 0.12, -TAU / 4 + 0.75))), one)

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
    for i in range(6): me.materials.append(None)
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
    for name, colour, rough, metal, coat in [('body', (0.76, 0.77, 0.80), 0.34, 0, 0.5), ('soft', (0.045, 0.048, 0.055), 0.52, 0, 0), ('metal', (0.72, 0.73, 0.76), 0.24, 1, 0), ('glass', (0.008, 0.009, 0.012), 0.10, 0, 1), ('white', (0.97, 0.97, 0.97), 0.30, 0, 0.5)]:
        p.inputs['Base Color'].default_value = (*colour, 1); p.inputs['Roughness'].default_value = rough; p.inputs['Metallic'].default_value = metal; p.inputs['Coat Weight'].default_value = coat; p.inputs['Coat Roughness'].default_value = 0.08
        f = os.path.join(bpy.app.tempdir, 'l.png'); sc.render.filepath = f; sc.render.image_settings.file_format = 'PNG'; bpy.ops.render.render(write_still=True)
        i = bpy.data.images.load(f, check_existing=False); a = np.array(i.pixels[:]).reshape(64, 64, 4)[::-1]; bpy.data.images.remove(i)
        # The corners outside the ball get the colour of its rim, so nothing dark bleeds in.
        y, x = np.mgrid[0:64, 0:64]; u, q = (x - 31.5) / 32, (y - 31.5) / 32; r = np.sqrt(u * u + q * q); k = np.where(r > 0.95, 0.95 / np.maximum(r, 1e-6), 1)
        a = a[np.clip((q * k * 32 + 31.5).round().astype(int), 0, 63), np.clip((u * k * 32 + 31.5).round().astype(int), 0, 63), :3]
        if name == 'white': a = a * 1.1 # white has to look white next to white words
        out += (a.clip(0, 1) * 255).round().astype(np.uint8).tobytes(); print('== light', name, a.mean((0, 1)).round(2))
    open(os.path.join(OUT, 'lights.bin'), 'wb').write(out)

args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
for n in args or ['lights', 'buds', 'stems']:
    lights() if n == 'lights' else save(n, mesh(globals()[n]()))
