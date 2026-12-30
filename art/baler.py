"""Form a six-turn hay roll in Blender, with the spindle along local Z."""

from math import cos, sin, tau
from pathlib import Path
from random import Random
import sys

try:
    from mathutils import Vector
except ImportError:
    from forms import Vector


SPOKES = 24
PITCH = 0.12
BIND = 0.338
GOLD, SHADE = range(2)


def polar(angle, r, z):
    return Vector((r*cos(angle), r*sin(angle), z))


def turn(i):
    return tau*(i % SPOKES)/SPOKES


def join(mesh, lower, upper, slot=GOLD):
    for i in range(len(lower)):
        mesh.faces.new((lower[i-1], lower[i], upper[i], upper[i-1])).material_index = slot


def barrel(mesh):
    # The chamber leaves a shallow crown. Each tightening loop draws a
    # little shoulder of uncompressed straw up against the twine.
    stations = [(0., 0.719), (0.214, 0.716), (0.311, 0.719), (BIND, 0.701),
                (0.373, 0.716), (0.539, 0.704), (0.591, 0.697), (0.618, 0.67)]
    rings = {}
    previous = None
    for z, radius in [(-z, r) for z, r in reversed(stations[1:])] + stations:
        ring = []
        for i in range(SPOKES):
            a = turn(i)
            r = radius + 0.005*sin(4*a+5*z) + 0.004*cos(9*a-2*z)
            if z == 0 and i % (SPOKES//4) == 0:
                r = 0.725
            ripple = (0.003*sin(5*a+2*z) + 0.002*cos(9*a-3*z))
            ring.append(mesh.verts.new(polar(a, min(0.725, r), z+ripple)))
        if previous:
            join(mesh, previous, ring)
        rings[z] = previous = ring
    return rings


def end(mesh, edge, side):
    # Helical compression seam, advancing one pitch per revolution.
    # Clamp the inner and outer turns to the same vertices as the two
    # collars. Reindexing by radius at 2π welds each turn to the next.
    center = mesh.verts.new((0., 0., side*0.598))
    spokes = [{} for _ in range(SPOKES)]

    def point(i, r, groove):
        rim = spokes[i % SPOKES]
        key = round(max(0.034, min(r, 0.644)), 6)
        if key not in rim:
            a = turn(i)
            if key == 0.034:
                z = 0.614 + 0.005*cos(3*a)
            elif key == 0.644:
                z = 0.629 + 0.005*sin(5*a)
            else:
                z = 0.639 + 0.004*sin(3*a+9*r) + 0.003*cos(7*a-6*r)
                z -= groove*(0.009+0.004*cos(5*a+7*r))
            wobble = 0.004*cos(4*a+8*key) + 0.003*sin(9*a-4*key)
            rim[key] = mesh.verts.new(polar(a, key+wobble, side*z))
        return rim[key]

    def fan(*points):
        path = list(dict.fromkeys(points))
        if len(path) >= 3:
            mesh.faces.new(path[::side]).material_index = GOLD

    before = None
    for i in range(SPOKES+1):
        ray = [point(i, 0., 0.)]
        for j in range(6):
            r = (j+i/SPOKES)*PITCH
            ray.extend((point(i, r-0.010, 0.), point(i, r, 1.), point(i, r+0.014, 0.)))
        ray.extend((point(i, 1., 0.), edge[i%SPOKES]))
        if before:
            fan(center, before[0], ray[0])
            for k in range(1, len(ray)):
                fan(before[k-1], before[k], ray[k], ray[k-1])
        before = ray


def twine(mesh, groove, side):
    # Subdivide along each actual flat of the core. Following a perfect
    # circle here would make the binder hover at the middle of a flat.
    rings = [[], [], [], []]
    for i in range(SPOKES*2):
        a = groove[i//2].co
        b = groove[(i//2+1)%SPOKES].co
        p = a.lerp(b, (i%2)*0.5)
        out = Vector((p.x, p.y, 0.)).normalized()
        lay = 0.0057*sin(i*tau*17/(SPOKES*2)+side)
        braid = [(-0.013, 0.008), (lay-0.002, 0.015), (lay+0.002, 0.015), (0.013, 0.008)]
        for ring, (z, rise) in zip(rings, braid):
            ring.append(mesh.verts.new(p + out*rise + Vector((0., 0., z))))
    for lower, upper, slot in zip(rings, rings[1:], [SHADE, GOLD, SHADE]):
        join(mesh, lower, upper, slot)


def stem(mesh, root, tip, width):
    # A bent, split bundle. The cut tip casts from either direction while
    # the root disappears into the packed crop.
    axis = (tip-root).normalized()
    right = axis.orthogonal().normalized()
    away = axis.cross(right)
    middle = root.lerp(tip, 0.66) + away*width
    a = mesh.verts.new(root)
    b = mesh.verts.new(tip)
    for i in range(3):
        angle = tau*i/3
        v = mesh.verts.new(middle + (right*cos(angle)+away*sin(angle))*width)
        if i == 0:
            first = v
        else:
            mesh.faces.new((a, v, last))
            mesh.faces.new((b, last, v))
        last = v
    mesh.faces.new((a, first, last))
    mesh.faces.new((b, last, first))


def flyaways(mesh, side):
    rng = Random(213+side)
    for i in range(23):
        angle = rng.uniform(0., tau)
        z = side*rng.uniform(0.42, 0.583)
        for _ in range(2 + i%2):
            a = angle + rng.uniform(-0.025, 0.025)
            root = polar(a, 0.684, z)
            tip = polar(a + rng.uniform(0.03, 0.133), rng.uniform(0.708, 0.724),
                        z+side*rng.uniform(-0.016, 0.056))
            stem(mesh, root, tip, rng.uniform(0.002, 0.005))
    for i in range(28):
        a = rng.uniform(0., tau)
        r = rng.uniform(0.126, 0.65)
        root = polar(a, r, side*0.613)
        tip = polar(a+rng.uniform(0.081, 0.239), r+rng.uniform(-0.027, 0.018),
                    side*(0.655 if i == 0 else rng.uniform(0.645, 0.654)))
        stem(mesh, root, tip, rng.uniform(0.002, 0.004))


def bale(mesh):
    rings = barrel(mesh)
    for side in (-1, 1):
        end(mesh, rings[side*0.618], side)
        twine(mesh, rings[side*BIND], side)
        flyaways(mesh, side)


def build():
    import bpy
    import bmesh

    bpy.ops.wm.read_factory_settings(use_empty=True)
    mesh = bmesh.new()
    bale(mesh)
    mesh.normal_update()
    data = bpy.data.meshes.new("Bale")
    mesh.to_mesh(data)
    mesh.free()
    for name, color in [("Stubble@27", (0.54, 0.31, 0.077, 1.)),
                        ("Binding@27", (0.229, 0.122, 0.032, 1.))]:
        material = bpy.data.materials.new(name)
        material.diffuse_color = color
        data.materials.append(material)
    if data.validate():
        raise ValueError("Invalid bale mesh")
    obj = bpy.data.objects.new("Bale", data)
    bpy.context.scene.collection.objects.link(obj)
    bpy.context.scene.unit_settings.system = "METRIC"
    for area in bpy.context.screen.areas:
        if area.type == "VIEW_3D":
            view = area.spaces.active
            view.shading.color_type = "MATERIAL"
            view.shading.show_cavity = True
            view.region_3d.view_distance = 3.2
            view.region_3d.view_rotation = Vector((-2., 3., -2.)).to_track_quat("-Z", "Y")
    return data


if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from blender_mesh import save

    save([build()], "Äppelbacken", Path(__file__).with_name("bale.obj"), Path("target/varvet-blender"))
