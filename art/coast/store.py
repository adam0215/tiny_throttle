"""Serving counter and ship chandler's window, built at actual size in Blender."""
from math import cos, exp, sin, tau, pi
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from blender_forms import bridge, face, loft, pipe, plate, tools, turn
from blender_mesh import save


X, Y, Z = (1., 0., 0.), (0., 1., 0.), (0., 0., 1.)
ZERO = (0., 0., 0.)


def pan(mesh):
    # A thin pressed sheet, a stiffening rib and a rolled lip. Stop the
    # inside wall beneath the fill. Tooling leaves a radius at each corner.
    def section(x, y, z):
        radius = 0.029
        points = []
        for j in range(4):
            a = tau*j/4
            cx = (x-radius)*(cos(a)-sin(a))
            cy = (y-radius)*(cos(a)+sin(a))
            for k in range(4):
                t = a+k*pi/6
                points.append((cx+radius*cos(t), cy+radius*sin(t), z))
        return points
    stations = [(0.131, 0.152, 0.), (0.144, 0.165, 0.016), (0.151, 0.173, 0.117),
                (0.157, 0.181, 0.123), (0.163, 0.19, 0.123), (0.166, 0.192, 0.129),
                (0.164, 0.191, 0.137), (0.147, 0.17, 0.137), (0.141, 0.164, 0.129),
                (0.141, 0.164, 0.091)]
    loft(mesh, [section(*s) for s in stations], lambda i: int(i in (3, 5)), False)


def fill(mesh, phase):
    # The spatula leaves a dragged ridge and a scoop at the service edge.
    # A thicker lip along the low side disappears into the pan.
    rows = []
    for j in range(12):
        y = 2*j/11-1
        row = []
        for i in range(15):
            x = 2*i/14-1
            r = x+0.116*sin(2.4*y+phase)+0.037*sin(3*x+4*y)
            peak = 0.0043*cos(12*r+phase)+0.0061*sin(6*r-0.9*y+phase)
            well = 0.043*exp(-5*((x-0.34*sin(phase))**2+(y-0.12)**2))
            depth = 0.205+peak-well-0.047*x**2-0.046*y**4
            h = max(0.119, depth)
            w = x*(0.146-0.016*abs(y)**8)
            row.append(mesh.verts.new((w, 0.168*y, h)))
        if rows:
            for i in range(1, len(row)):
                face(mesh, (rows[-1][i-1], rows[-1][i], row[i], row[i-1]))
        rows.append(row)
    edge = rows[0][:-1] + [r[-1] for r in rows[:-1]]
    edge += rows[-1][:0:-1] + [r[0] for r in rows[:0:-1]]
    rim = [mesh.verts.new((v.co.x, v.co.y, 0.111)) for v in edge]
    bridge(mesh, rim, edge)


def ripple(mesh):
    fill(mesh, 0.317)


def scoop(mesh):
    fill(mesh, 2.118)


def churn(mesh):
    fill(mesh, 4.966)


def server(mesh):
    # A cupped gelato spade riveted to an oval handle.
    rows = []
    for y, w, h in [(-0.057, 0.026, 0.), (-0.043, 0.038, -0.009), (-0.016, 0.045, -0.013),
                    (0.028, 0.04, -0.008), (0.059, 0.024, 0.008), (0.073, 0.012, 0.021)]:
        row = [mesh.verts.new((w*i/3, y, h+0.0016*i*i)) for i in range(-3, 4)]
        if rows:
            for i in range(1, len(row)):
                face(mesh, (rows[-1][i-1], rows[-1][i], row[i], row[i-1]))
        rows.append(row)
    import bmesh
    mesh.normal_update()
    bmesh.ops.solidify(mesh, geom=list(mesh.faces), thickness=0.004)
    pipe(mesh, [(0., 0.069, 0.027), (0., 0.097, 0.067), (0., 0.153, 0.149)], 0.01, 7, 0)
    turn(mesh, (0., 0.112, 0.087), (0., 0.57, 0.821),
         [(0., 0.012), (0.012, 0.019), (0.099, 0.016), (0.132, 0.021), (0.143, 0.015)],
         9, lambda i: int(i > 1))


def cone(mesh):
    # A rolled waffle edge and a double helix of baked ridges. Only the
    # uppermost cone in a dispenser needs the full inside surface.
    turn(mesh, ZERO, Z, [(0., 0.002), (0.129, 0.057), (0.147, 0.061),
         (0.149, 0.054), (0.137, 0.053), (0.019, 0.004)], 14, 0, False)
    for i in range(7):
        for sign in (-1, 1):
            path = []
            for j in range(6):
                a = i*tau/7 + sign*0.211*j
                r = 0.008 + 0.0098*j
                path.append((r*cos(a), r*sin(a), 0.011+0.024*j))
            pipe(mesh, path, 0.0021, 3, 1, False)


def beacon(mesh):
    # A small kerosene storm lantern for the chandler's display.
    turn(mesh, ZERO, Z, [(0., 0.093), (0.011, 0.103), (0.031, 0.104), (0.072, 0.087),
                        (0.081, 0.069), (0.09, 0.06)], 12, 0)
    turn(mesh, ZERO, Z, [(0.084, 0.059), (0.119, 0.079), (0.197, 0.067),
                        (0.225, 0.052)], 12, 1, False)
    turn(mesh, ZERO, Z, [(0.222, 0.051), (0.237, 0.083), (0.248, 0.086),
                        (0.272, 0.058), (0.309, 0.044), (0.314, 0.051),
                        (0.323, 0.044)], 12, lambda i: 2 if i in (2, 3, 6) else 0)
    for sign in (-1, 1):
        pipe(mesh, [(x*sign, 0., z) for x, z in [(0.078, 0.059), (0.108, 0.102),
             (0.106, 0.231), (0.078, 0.268), (0.046, 0.273)]], 0.013, 6, 0)
        pipe(mesh, [(0.078*sign*cos(a), 0.078*sin(a), 0.095+0.036*a)
                    for a in [0., 0.81, 1.53, 2.37, pi]], 0.006, 4, 2)
    pipe(mesh, [(0.11*cos(a*pi/8), 0.049*sin(a*pi/8), 0.238+0.184*sin(a*pi/8))
                for a in range(9)], 0.008, 5, 2)


def sloop(mesh):
    # A planked display hull. The sheer and the crown of the sails have
    # distinct curves even from the far side of the glass.
    sections = [(-0.392, 0.029, 0.078), (-0.33, 0.084, 0.024), (-0.256, 0.119, 0.004),
                (-0.099, 0.147, 0.), (0.127, 0.132, 0.006), (0.263, 0.091, 0.026),
                (0.367, 0.028, 0.064), (0.409, 0.009, 0.101)]
    path = [(0., 0.), (0.573, 0.023), (0.871, 0.063), (0.963, 0.098),
            (1., 0.125), (0.923, 0.129), (0.867, 0.111), (-0.867, 0.111),
            (-0.923, 0.129), (-1., 0.125), (-0.963, 0.098), (-0.871, 0.063),
            (-0.573, 0.023)]
    last = []
    for x, w, high in sections:
        ring = [mesh.verts.new((x, w*y, high+z)) for y, z in path]
        if last:
            for i in range(len(ring)):
                color = 1 if i in (0, 1, 2, 12) else 2 if i in (5, 6, 8, 9) else 0
                face(mesh, (last[i-1], last[i], ring[i], ring[i-1]), color)
        else:
            face(mesh, ring[::-1])
        last = ring
    face(mesh, last)
    turn(mesh, ZERO, Z, [(0.103, 0.013), (0.917, 0.008)], 7, 2)
    for sign, width, top, base, slot in [(-1, 0.338, 0.878, 0.219, 3),
                                         (1, 0.362, 0.797, 0.261, 1)]:
        last = []
        for j in range(10):
            v = j/9
            row = []
            for i in range(6):
                u = i/5
                x = sign*(0.016+width*u*(1.-0.941*v))
                y = 0.018+0.061*sin(u*pi)*(1.-v)
                z = base+(top-base)*v+0.056*u*(1.-v)
                row.append(mesh.verts.new((x, y, z)))
            if last:
                for i in range(1, len(row)):
                    front = [last[i-1], last[i], row[i], row[i-1]]
                    face(mesh, front, slot)
                    face(mesh, [mesh.verts.new(v.co) for v in front[::-1]], slot)
            last = row
        pipe(mesh, [(0., 0., top+0.017), (sign*(width+0.023), 0., 0.203)], 0.004, 4, 2)
    plate(mesh, [(-0.151, -0.059), (-0.033, -0.059), (-0.033, 0.059),
                 (-0.151, 0.059)], 0.102, 0.161, 3, bevel=0.012)


def strap(mesh):
    # Hand-forged leaf with two upset shoulders and a folded pintle.
    # Local X runs inward over the door, Y is the hinge axis.
    outline = [(-0.027, -0.057), (0.117, -0.054), (0.166, -0.037), (0.211, -0.042),
               (0.494, -0.019), (0.548, -0.026), (0.583, -0.052), (0.623, -0.022),
               (0.708, 0.)]
    plate(mesh, outline+[(x, -y) for x, y in outline[-2::-1]], -0.017, 0.009, 0, bevel=0.004)
    plate(mesh, [(-0.165, -0.091), (-0.028, -0.091), (0.011, -0.074), (0.011, -0.042),
                 (-0.028, -0.036), (-0.161, -0.043)], -0.017, 0.02, 0, bevel=0.004)
    turn(mesh, (0., 0., 0.032), Y, [(-0.121, 0.021), (-0.111, 0.041), (-0.087, 0.041),
         (-0.081, 0.036), (-0.048, 0.036), (-0.042, 0.03), (0.068, 0.038),
         (0.089, 0.039), (0.096, 0.03), (0.123, 0.029), (0.128, 0.022)],
         8, lambda i: 2 if i in (0, 1, 2, 9, 10, 11) else 0)
    for x, y in [(-0.124, -0.065), (0.079, 0.), (0.254, 0.), (0.474, 0.), (0.588, 0.)]:
        turn(mesh, (x, y, 0.009 if x > 0 else 0.02), Z,
             [(0., 0.019), (0.009, 0.018), (0.017, 0.01)], 6, 1)


def latch(mesh):
    # The shackle passes through a slotted staple. The key cover faces
    # the water, leaving a shadow over the keyway when the sun is low.
    body = [(-0.039, -0.051), (-0.029, -0.059), (0.027, -0.059),
            (0.039, -0.049), (0.039, 0.049), (0.023, 0.061),
            (-0.025, 0.061), (-0.039, 0.049)]
    plate(mesh, body, -0.151, -0.049, 0, bevel=0.009)
    plate(mesh, body, -0.137, -0.129, 2)
    pipe(mesh, [(x, 0., z) for x, z in [(-0.021, -0.051), (-0.021, 0.043),
          (-0.011, 0.064), (0.006, 0.069), (0.026, 0.061), (0.033, 0.038),
          (0.033, -0.057)]], 0.013, 8, 1)
    turn(mesh, (-0.036, 0., -0.091), (-1., 0., 0.),
         [(0., 0.023), (0.009, 0.021), (0.014, 0.016)], 9, 1)
    turn(mesh, (-0.049, 0., -0.091), (-1., 0., 0.),
         [(0., 0.007), (0.005, 0.007)], 7, 2)
    pipe(mesh, [(-0.05, 0., -0.093), (-0.05, 0., -0.106)], 0.004, 5, 2)
    for y in (-0.022, 0.022):
        plate(mesh, [(-0.009, y-0.007), (0.091, y-0.007), (0.091, y+0.007),
                     (-0.009, y+0.007)], -0.028, 0.021, 1)


if __name__ == "__main__":
    palette = [("Enamel", (0.208, 0.282, 0.237)), ("Red", (0.636, 0.076, 0.044)),
               ("Brass", (0.667, 0.352, 0.116)), ("Canvas", (0.806, 0.714, 0.526))]
    assembly = tools([pan, ripple, scoop, churn, server, cone, beacon, sloop, strap, latch], palette, 0.94)
    save(assembly, "Skäret", Path(__file__).with_suffix(".obj"), Path("target/varvet-blender/coast"))
