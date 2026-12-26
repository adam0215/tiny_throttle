"""Model the yard fittings with Blender. See art/README.md for the headless build.

All tools have a local mounting origin. The bench layout in the .blend file
lets an artist inspect the pressings separately at their actual sizes.
"""

from math import cos, sin, sqrt, tau
from pathlib import Path
import sys

import bmesh
import bpy


def bevel(mesh, edges, radius, segments=1):
    bmesh.ops.bevel(mesh, geom=[*edges], offset=radius, segments=segments,
                    profile=0.5, affect="EDGES", loop_slide=True, material=-1)
    mesh.normal_update()


def inset(mesh, face, width, depth):
    bmesh.ops.inset_individual(mesh, faces=[face], thickness=width, depth=depth,
                              use_even_offset=True)
    mesh.normal_update()


def block(mesh, dimensions):
    bmesh.ops.create_cube(mesh, size=1.)
    bmesh.ops.scale(mesh, vec=dimensions, verts=list(mesh.verts))
    mesh.normal_update()


def face_towards(mesh, axis):
    return max(mesh.faces, key=lambda face: face.normal[axis])


def casting(mesh):
    # Three punched sockets on the outer faces of an ISO corner. The visible
    # edge of each hole turns inward before the light dies in the casting.
    block(mesh, (0.198, 0.174, 0.172))
    bevel(mesh, mesh.edges, 0.009)
    for axis, a, b in ((0, 0.037, 0.033), (1, 0.035, 0.052), (2, 0.063, 0.034)):
        front = face_towards(mesh, axis)
        center = front.calc_center_median()
        outside = list(front.verts)
        mesh.faces.remove(front)
        # Walk the four flats of the outer casting from the lower left.
        u = (axis + 1) % 3
        v = (axis + 2) % 3
        outside.sort(key=lambda p: (p.co[v] > 0, (p.co[u] > 0) != (p.co[v] > 0)))
        mouth = []
        for j in range(8):
            angle = tau * (j - 3.5) / 8.
            p = center.copy()
            p[u] = a*cos(angle)
            p[v] = b*sin(angle)
            mouth.append(mesh.verts.new(p))
        for k, point in enumerate(outside):
            i = k*2
            mesh.faces.new((point, mouth[i+1], mouth[i]))
            mesh.faces.new((point, outside[(k+1)%4], mouth[(i+2)%8], mouth[i+1]))
        back = mesh.faces.new(mouth)
        mesh.normal_update()
        inset(mesh, back, 0.009, -0.023)
        back.material_index = 1


def pressing(mesh):
    # A door skin pressed from one side with two bends and a broad face.
    block(mesh, (0.97, 0.277, 0.038))
    bevel(mesh, [edge for edge in mesh.edges if abs(edge.verts[0].co.z-edge.verts[1].co.z) > 0.03], 0.038)
    crest = face_towards(mesh, 2)
    inset(mesh, crest, 0.013, 0.002)
    inset(mesh, crest, 0.032, 0.027)
    inset(mesh, crest, 0.009, 0.002)
    # The return is spot welded to the door. Never draw buried faces.
    for face in list(mesh.faces):
        if face.normal.z < 0.1:
            mesh.faces.remove(face)


def latch(mesh):
    # The cam end wraps around the lock rod. The smaller heel of the flat
    # forging offsets the grip to clear the riveted captive plate.
    path = [(-0.027, -0.034), (0.054, -0.034), (0.101, -0.019),
            (0.253, -0.019), (0.265, -0.012), (0.265, 0.013),
            (0.255, 0.023), (0.102, 0.023), (0.047, 0.035), (-0.027, 0.035)]
    for x, y in path:
        mesh.verts.new((x, y, -0.014))
    face = mesh.faces.new(mesh.verts)
    mesh.normal_update()
    bmesh.ops.solidify(mesh, geom=[face], thickness=0.028)
    for v in mesh.verts:
        v.co.z += 0.022*max(0., min(1., (v.co.x-0.056)/0.07))
    bevel(mesh, [e for e in mesh.edges if min(v.co.x for v in e.verts) > 0.09], 0.006)
    # Assign the grip after bevel. At a shared edge Blender may inherit
    # the material of either neighbour, depending on allocation order.
    for face in mesh.faces:
        face.material_index = int(min(v.co.x for v in face.verts) > 0.09)


def timber(mesh):
    # Each board is cut to the same rolling circle before the two cheeks
    # are strapped together. Leave a shallow V along the sawn joints.
    def height(x):
        return sqrt(0.905**2 - x*x)

    for index in range(-5, 6):
        a, b = 0.162*index - 0.08, 0.162*index + 0.08
        steps = 4 if abs(index) == 5 else 2
        edge = [a + (b-a)*t/steps for t in range(steps+1)]
        path = [(x, -height(x)) for x in edge] + [(x, height(x)) for x in reversed(edge)]
        face = mesh.faces.new([mesh.verts.new((x, y, 0.003*cos(9.4*index))) for x, y in path])
        face.material_index = int(index in (-4, -2, 1, 2, 5))
        mesh.normal_update()
        inset(mesh, face, 0.006, 0.009)


def boss(mesh):
    # Rolled flange carrying the through-bolts. Form six pressed ribs
    # between the stud lands and leave the winding spindle bore open.
    rings = []
    for radius, z in ((0.284, 0.), (0.276, 0.018), (0.247, 0.023), (0.152, 0.023),
                      (0.134, 0.048), (0.111, 0.048), (0.098, 0.035), (0.098, -0.041)):
        ring = [mesh.verts.new((radius*cos(a), radius*sin(a), z))
                for a in (tau*(i+0.5)/24 for i in range(24))]
        if rings:
            prev = rings[-1]
            for i in range(24):
                face = mesh.faces.new((prev[i-1], prev[i], ring[i], ring[i-1]))
                if len(rings) == 3 and i%4 == 2:
                    mesh.normal_update()
                    inset(mesh, face, 0.012, 0.012)
                if len(rings) == 7:
                    face.material_index = 1
        rings.append(ring)


def seat(mesh):
    # A single moulded tub with a rolled front lip and a lumbar pad.
    # (x, height, half width, bolster height, lean of the outer bolster)
    profile = [
        (0.295, -0.025, 0.254, 0.009, 0.),
        (0.304, 0.042, 0.279, 0.009, 0.),
        (0.267, 0.083, 0.297, 0.016, 0.),
        (0.187, 0.091, 0.30, 0.039, 0.),
        (0.139, 0.080, 0.301, 0.057, 0.),
        (-0.087, 0.052, 0.301, 0.08, 0.006),
        (-0.223, 0.064, 0.284, 0.056, 0.064),
        (-0.261, 0.111, 0.281, 0.027, 0.095),
        (-0.254, 0.194, 0.287, 0., 0.117),
        (-0.239, 0.255, 0.294, 0., 0.118),
        (-0.244, 0.317, 0.293, 0., 0.117),
        (-0.291, 0.412, 0.295, 0., 0.096),
        (-0.327, 0.479, 0.269, -0.017, 0.04),
        (-0.349, 0.511, 0.23, -0.026, 0.008),
        (-0.416, 0.507, 0.226, -0.028, 0.),
    ]
    previous = []
    for x, z, width, lift, lean in profile:
        ring = []
        for t, factor in [(-1., 0.73), (-0.919, 1.), (-0.769, 0.94),
                          (-0.613, 0.08), (-0.554, 0.), (0.554, 0.),
                          (0.613, 0.08), (0.769, 0.94), (0.919, 1.), (1., 0.73)]:
            ring.append(mesh.verts.new((x+lean*factor, t*width, z+lift*factor)))
        if previous:
            for i in range(1, len(ring)):
                face = mesh.faces.new((previous[i-1], previous[i], ring[i], ring[i-1]))
                face.material_index = int(i < 4 or i > 6)
        previous = ring
    mesh.normal_update()
    bmesh.ops.solidify(mesh, geom=list(mesh.faces), thickness=0.048)


def fender(mesh):
    # Formed sheet steel arch with a rolled return above the front tyre.
    # Side elevation uses the wheel radius as the local unit.
    last = []
    for x, z in [(-1.06, 0.692), (-0.832, 0.994), (-0.665, 1.105),
                 (-0.48, 1.147), (0.49, 1.147), (0.711, 1.087),
                 (0.847, 0.971), (1.051, 0.679)]:
        row = [mesh.verts.new((x, y, z+dz)) for y, dz in [
            (-0.361, -0.073), (-0.358, 0.), (0.311, 0.), (0.349, -0.043), (0.349, -0.145)]]
        if last:
            for i in range(1, len(row)):
                face = mesh.faces.new((last[i-1], row[i-1], row[i], last[i]))
                face.material_index = int(i == 3)
        last = row
    mesh.normal_update()
    bmesh.ops.solidify(mesh, geom=list(mesh.faces), thickness=0.038)


def build():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    slots = []
    for name, color in [("Body", (0.831, 0.42, 0.045, 1.)), ("Trim", (0.076, 0.094, 0.104, 1.))]:
        material = bpy.data.materials.new(name)
        material.diffuse_color = color
        slots.append(material)

    models = []
    for index, tool in enumerate([casting, pressing, latch, timber, boss, seat, fender]):
        mesh = bmesh.new()
        tool(mesh)
        mesh.normal_update()
        data = bpy.data.meshes.new(tool.__name__)
        mesh.to_mesh(data)
        mesh.free()
        for material in slots:
            data.materials.append(material)
        if data.validate():
            raise ValueError(f"{tool.__name__} needed repairs")
        part = bpy.data.objects.new(tool.__name__, data)
        part.location = (index%3*2.35, index//3*2.35, 0.)
        scene.collection.objects.link(part)
        models.append(data)
    return models


if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    from blender_mesh import save

    save(build(), "Varvet", Path(__file__).with_name("fittings.obj"), Path("target/varvet-blender"))
