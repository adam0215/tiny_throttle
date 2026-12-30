"""Casting, pressed metal and woodwork for Varvet, in metres."""
from itertools import product
from math import cos, sin, sqrt, tau
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from blender_forms import bridge, face, tools
from forms import single
from scenery import X, Y, Z, add, cross, dot, length, mul, sub, unit
from sheet import sheet


def press(mesh, path, width, depth, slot=0, normal=Z):
    """Meet the two offset edge lines at each mitre. Keep the new flat for a second stroke."""
    points = [tuple(v.co) for v in path]
    inward = [unit(cross(normal, sub(b, a))) for a, b in zip(points, points[1:] + points[:1])]
    result = []
    for i, p in enumerate(points):
        a, b = inward[i-1], inward[i]
        inset = mul(add(a, b), width / (1 + dot(a, b)))
        result.append(mesh.verts.new(add(p, inset, mul(normal, depth))))
    bridge(mesh, path, result, slot)
    return result


def casting(mesh):
    half = .099, .087, .086
    sides = (-1, 1)
    corners = {}

    def local(axis, h, u, v):
        point = h, u, v
        return point[-axis:] + point[:-axis]

    def corner(signs, axis):
        return corners[signs, axis]

    for signs in product(sides, repeat=3):
        for i in range(3):
            p = [s * (r if i == j else r-.009) for j, (s, r) in enumerate(zip(signs, half))]
            corners[signs, i] = mesh.verts.new(p)
        direction = signs[0]*signs[1]*signs[2]
        face(mesh, [corner(signs, i) for i in range(3)][::direction])

    # The outer faces of an ISO corner have three different openings.
    for axis, (a, b) in enumerate(((.037, .033), (.035, .052), (.063, .034))):
        for x, y in product(sides, repeat=2):
            lo = local(axis, -1, x, y)
            hi = local(axis, 1, x, y)
            u = (axis + (2 if x*y < 0 else 1)) % 3
            v = 3 - axis - u
            face(mesh, (corner(lo, u), corner(lo, v), corner(hi, v), corner(hi, u)))
        frame = ((-1, -1), (1, -1), (1, 1), (-1, 1))
        outer = [corner(local(axis, 1, x, y), axis) for x, y in frame]
        face(mesh, [corner(local(axis, -1, x, y), axis) for x, y in reversed(frame)])
        mouth = []
        for j in range(8):
            angle = tau*(j-3.5)/8
            mouth.append(mesh.verts.new(local(axis, half[axis], a*cos(angle), b*sin(angle))))
        for k, point in enumerate(outer):
            i = k*2
            face(mesh, (point, mouth[i+1], mouth[i]))
            face(mesh, (point, outer[(k+1)%4], mouth[(i+2)%8], mouth[i+1]))
        face(mesh, press(mesh, mouth, .009, -.023, normal=(X, Y, Z)[axis]), 1)


def pressing(mesh):
    w, d, z, r = .97/2, .277/2, .038/2, .038
    path = [(-w+r, -d), (w-r, -d), (w, -d+r), (w, d-r),
            (w-r, d), (-w+r, d), (-w, d-r), (-w, -d+r)]
    skin = [mesh.verts.new((x, y, z)) for x, y in path]
    # The buried return has eight isolated spot welds and no visible faces.
    for x, y in path:
        mesh.verts.new((x, y, -z))
    for width, depth in ((.013, .002), (.032, .027), (.009, .002)):
        skin = press(mesh, skin, width, depth)
    face(mesh, skin)


CHAMFER = .006


def joint(p, before, after, width=CHAMFER):
    # Each corner of the curved forging has its own plane.
    a = unit(sub(before, p))
    b = unit(sub(after, p))
    offset = add(mul(b, CHAMFER), mul(a, width))
    return add(p, mul(offset, 1 / length(cross(a, b))))


def horizontal(p):
    return p[0], p[1], 0.


def runout(p, grip, heel, width, wall):
    # Project the midpoint between two skew bevels onto the heel.
    u = unit(sub(grip, p))
    w = sub(heel, p)
    h = unit(horizontal(w))
    a = mul(unit(sub(mul(u, dot(w, u)), w)), CHAMFER)
    b = mul(h, width)
    e = horizontal(u)
    t = dot(sub(b, a), e) / dot(e, e)
    q = add(a, mul(u, t))
    mid = mul(add(horizontal(q), b), .5)
    return add(p, mul(h, dot(mid, h)), mul(Z, q[2])) if wall else add(p, mid)


def cam(mesh, upper):
    path = [(-.027, -.034), (.054, -.034), (.101, -.019), (.253, -.019), (.265, -.012),
            (.265, .013), (.255, .023), (.102, .023), (.047, .035), (-.027, .035)]
    z = -.014 if upper else -.042
    p = []
    for x, y in path:
        rise = .022*max(0., min(1., (x-.056)/.07))
        p.append(tuple(map(single, (x, y, z+rise))))

    # Slide the shoulder along the heel to minimise the squared error in
    # the two bevel widths, favouring continuity over the tool radius 25:1.
    heel = unit(sub(p[8], p[7]))
    grip = unit(sub(p[6], p[7]))
    a = length(cross(heel, grip))
    b = length(horizontal(heel))
    distance = CHAMFER*(a+b)/(a*a+b*b)
    lower = (25*distance*a + CHAMFER)/26
    vertical = (25*distance*b + CHAMFER)/26

    cap = p.copy()
    cap[2] = runout(p[2], p[3], p[1], CHAMFER, not upper)
    cap[7] = runout(p[7], p[6], p[8], vertical, False) if upper else add(p[7], mul(heel, distance))
    for i in range(3, 7):
        cap[i] = joint(p[i], p[i-1], p[i+1], lower if i == 6 and not upper else CHAMFER)
    incoming, outgoing = {}, {}
    for i in range(2, 8):
        other = sub(p[i], Z) if upper else add(p[i], Z)
        if i > 2:
            incoming[i] = mesh.verts.new(joint(p[i], p[i-1], other))
        if i < 7:
            outgoing[i] = mesh.verts.new(joint(p[i], other, p[i+1]))
    return [mesh.verts.new(point) for point in cap], incoming, outgoing


def latch(mesh):
    top, ti, to = cam(mesh, True)
    bottom, bi, bo = cam(mesh, False)
    face(mesh, top)
    face(mesh, bottom[::-1])
    # Dark bevel around the grip, square edges on the heel.
    for i in range(len(top)):
        j = (i+1) % len(top)
        if 2 <= i < 7:
            face(mesh, (top[i], to[i], ti[j], top[j]), 1)
            face(mesh, (bo[i], bi[j], ti[j], to[i]), 1)
            face(mesh, (bottom[i], bottom[j], bi[j], bo[i]), 1)
        else:
            face(mesh, (bottom[i], bottom[j], top[j], top[i]))
    face(mesh, (top[2], bottom[2], bo[2], to[2]), 1)
    face(mesh, (bottom[7], top[7], ti[7], bi[7]), 1)
    for i in range(3, 7):
        face(mesh, (ti[i], to[i], top[i]), 1)
        face(mesh, (bi[i], bo[i], to[i], ti[i]), 1)
        face(mesh, (bottom[i], bo[i], bi[i]), 1)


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
        rim = [mesh.verts.new((x, y, 0.003*cos(9.4*index))) for x, y in path]
        slot = int(index in (-4, -2, 1, 2, 5))
        face(mesh, press(mesh, rim, .006, .009, slot), slot)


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
                patch = (prev[i-1], prev[i], ring[i], ring[i-1])
                if len(rings) == 3 and i%4 == 2:
                    patch = press(mesh, patch, .012, .012)
                face(mesh, patch, int(len(rings) == 7))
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
    pad = [(-1., 0.73), (-0.919, 1.), (-0.769, 0.94), (-0.613, 0.08), (-0.554, 0.),
           (0.554, 0.), (0.613, 0.08), (0.769, 0.94), (0.919, 1.), (1., 0.73)]
    rows = [[(x+lean*factor, t*width, z+lift*factor) for t, factor in pad]
            for x, z, width, lift, lean in profile]
    sheet(mesh, rows, .048, [1, 1, 1, 0, 0, 0, 1, 1, 1])


def fender(mesh):
    # Formed sheet steel arch with a rolled return above the front tyre.
    # Side elevation uses the wheel radius as the local unit.
    rows = []
    for x, z in [(-1.06, 0.692), (-0.832, 0.994), (-0.665, 1.105),
                 (-0.48, 1.147), (0.49, 1.147), (0.711, 1.087),
                 (0.847, 0.971), (1.051, 0.679)]:
        rows.append([(x, y, z+dz) for y, dz in [
            (.349, -.145), (.349, -.043), (.311, 0.), (-.358, 0.), (-.361, -.073)]])
    sheet(mesh, rows, .038, [0, 1, 0, 0])


PARTS = [casting, pressing, latch, timber, boss, seat, fender]


if __name__ == "__main__":
    from blender_mesh import save
    from workbenches import TABLES

    table = TABLES["yard/fittings"]
    models = tools(PARTS, table.colors, table.pitch)
    save(models, table.site, Path(__file__).with_name("fittings.obj"), Path("target/varvet-blender"))
