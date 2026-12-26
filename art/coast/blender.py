"""Blender-built tools for the piers and small craft at Skäret."""
from math import cos, sin, tau, pi, sqrt
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from blender_forms import bridge, face, loft, pipe, plate, tools, turn
from blender_mesh import save


X, Y, Z = (1., 0., 0.), (0., 1., 0.), (0., 0., 1.)


def knap(mesh, distant=False):
    # A long cast cleat. Raised horns retain the figure-eight turns,
    # leaving a clear eye between the two splayed legs for a painter.
    shoe = [(-0.109, -0.024), (-0.093, -0.05), (0.093, -0.05), (0.109, -0.024),
            (0.109, 0.024), (0.093, 0.05), (-0.093, 0.05), (-0.109, 0.024)]
    plate(mesh, shoe, 0., 0.009, 1)
    plate(mesh, shoe, 0.008, 0.025, 0, bevel=0. if distant else 0.004)
    for side in (-1, 1):
        if distant:
            for y in (-0.025, 0.025):
                turn(mesh, (side*0.079, y, 0.027), Z, [(0., 0.009), (0.006, 0.008)], 4, 2)
        for y in (() if distant else (-0.025, 0.025)):
            p = (side*0.079, y, 0.025)
            turn(mesh, p, Z, [(0., 0.012), (0.003, 0.012)], 8, 1)
            turn(mesh, p, Z, [(0.003, 0.009), (0.009, 0.009), (0.011, 0.007)], 6, 2)
        stations = [(0.023, 0.051, 0.021, 0.031), (0.03, 0.049, 0.016, 0.026),
                    (0.074, 0.04, 0.014, 0.02), (0.094, 0.045, 0.027, 0.024)]
        span = 4 if distant else 8
        loft(mesh, [[(x*side+r*cos(tau*i/span), w*sin(tau*i/span), z) for i in range(span)]
                    for z, x, r, w in (stations[::3] if distant else stations)], 0, False)
    half = [(0.055, 0.095, 0.027, 0.024), (0.082, 0.096, 0.022, 0.017),
            (0.153, 0.109, 0.021, 0.016), (0.17, 0.113, 0.018, 0.015),
            (0.177, 0.113, 0.01, 0.009)]
    if distant:
        half = [(0.055, 0.095, 0.026, 0.022), (0.153, 0.109, 0.021, 0.012),
                (0.176, 0.113, 0.016, 0.011)]
    horns = [(-x, z, w, h) for x, z, w, h in reversed(half)] + half
    span = 4 if distant else 10
    loft(mesh, [[(x, w*cos(tau*i/span), z+h*sin(tau*i/span)) for i in range(span)]
                for x, z, w, h in horns])


def knap_far(mesh):
    knap(mesh, True)


def tina(mesh):
    # Bent ash hoops, oak runners, tarred twine and a captive marking float.
    for y in (-0.246, 0., 0.246):
        plate(mesh, [(-0.475, y-0.032), (0.475, y-0.032),
                     (0.475, y+0.032), (-0.475, y+0.032)], 0., 0.069, 1, bevel=0.005)
    for i in range(-4, 5):
        x = i*0.103
        plate(mesh, [(x-0.044, -0.267), (x+0.044, -0.267),
                     (x+0.044, 0.267), (x-0.044, 0.267)], 0.065, 0.081, 0)
    arch = [(0.271, 0.046, 0.), (0.271, 0.153, 0.)]
    for j in range(17):
        a = j*pi/16
        arch.append((0.271*cos(a), 0.228+0.208*sin(a), a))
    arch.extend([(-0.271, 0.153, pi), (-0.271, 0.046, pi)])

    def shell(x, i, r=0.):
        y, z, a = arch[i]
        return x, y+r*cos(a), z+r*sin(a)

    for x in (-0.448, -0.16, 0.16, 0.448):
        shape = [(-0.019, -0.009), (0.019, -0.009), (0.019, 0.009), (-0.019, 0.009)]
        loft(mesh, [[shell(x+dx, i, r) for dx, r in shape] for i in range(len(arch))])
        for sign in (-1, 1):
            turn(mesh, (x, sign*0.279, 0.064), (0, sign, 0), [(0., 0.012), (0.006, 0.009)], 7, 2)
    for i in (1, 4, 8, 12, 16, 19):
        pipe(mesh, [shell(x, i, 0.011) for x in (-0.468, 0.468)], 0.011, 6, 1)
    # Interlaced diamond mesh. Quads bend over the same hoop stations
    # as the frame. The cut ends wrap around the outer pair of ribs.
    for direction in (-1, 1):
        for i in range(len(arch)-1):
            for j in range(12):
                x = -0.448 + j*0.896/12
                a, b = (x, x+0.896/12) if direction > 0 else (x+0.896/12, x)
                strip = [mesh.verts.new(shell(t, k, 0.009+0.002*direction))
                         for t, k in [(a-0.0045, i), (a+0.0045, i), (b+0.0045, i+1), (b-0.0045, i+1)]]
                face(mesh, strip[::-1], 2)
                face(mesh, [mesh.verts.new(v.co) for v in strip], 2)
    for x in (-0.453, 0.453):
        turn(mesh, (x, 0., 0.242), X,
             [(-0.014, 0.142), (-0.01, 0.146), (0.01, 0.146), (0.014, 0.142),
              (0.014, 0.12), (-0.014, 0.12), (-0.014, 0.142)], 24, 0, False)
        for k in range(18):
            a = tau*k/18
            y, z = cos(a), sin(a)
            if z > 0.:
                outer = (y/0.271)**2 + (z/0.208)**2
                rise = 0.014*z/0.208**2
                scale = (sqrt(rise*rise+outer*(1.-(0.014/0.208)**2))-rise)/outer
            else:
                scale = min(0.271/(abs(y)+1e-5), 0.169/(abs(z)+1e-5))
            pipe(mesh, [(x, y*r, 0.242+z*r) for r in (0.14, scale)], 0.0045, 4, 2, False)
            pipe(mesh, [(x, 0.131*y, 0.242+0.131*z), (x*0.45, 0.063*y, 0.226+0.063*z)],
                 0.004, 4, 2, False)
        turn(mesh, (x*0.45, 0., 0.226), X, [(-0.012, 0.064), (0.012, 0.064)], 12, 2, False)
    turn(mesh, (0.176, 0.016, 0.544), (1., 0.277, 0.),
         [(-0.146, 0.018), (-0.12, 0.031), (-0.098, 0.067), (-0.072, 0.094),
          (-0.048, 0.107), (0.018, 0.107), (0.051, 0.104), (0.086, 0.089),
          (0.113, 0.057), (0.138, 0.018)], 16, lambda i: 4 if i == 5 else 3)

    # A hemp lead doubled back and belayed to the crown of the middle
    # stave. Its slack rests on the ribbing under the neck of the float.
    pipe(mesh, [(0.038, -0.021, 0.544), (0.018, -0.027, 0.543),
                (-0.011, -0.035, 0.527), (-0.033, -0.046, 0.488),
                (-0.049, -0.07, 0.454), (-0.066, -0.087, 0.44),
                (-0.091, -0.097, 0.438), (-0.12, -0.103, 0.445),
                (-0.149, -0.11, 0.451)], 0.007, 6, 5)
    snub = [(-0.158+0.026*cos(tau*i/10), -0.108-0.00072*i,
             0.43+0.021*sin(tau*i/10)) for i in range(23)]
    pipe(mesh, snub+[(-0.148, -0.147, 0.429), (-0.156, -0.19, 0.397),
                     (-0.181, -0.222, 0.371)], 0.007, 5, 5)
    turn(mesh, (0.028, -0.023, 0.544), (1., 0.277, 0.),
         [(-0.013, 0.008), (-0.009, 0.013), (0.011, 0.013)], 8, 5)


def tina_far(mesh):
    # Below a few dozen pixels the diamond grid reduces to a handful
    # of broad intersections. Keep the two open ends and the stripe.
    plate(mesh, [(-0.47, -0.268), (0.47, -0.268), (0.47, 0.268), (-0.47, 0.268)], 0., 0.063, 1)
    arch = [(0.265, 0.062), (0.265, 0.244), (0.177, 0.388),
            (0., 0.426), (-0.177, 0.388), (-0.265, 0.244), (-0.265, 0.062)]
    for x in (-0.444, 0., 0.444):
        pipe(mesh, [(x, y, z) for y, z in arch], 0.016, 4, 0, False)
    for y, z in arch:
        pipe(mesh, [(-0.455, y, z), (0.455, y, z)], 0.012, 4, 2, False)
    for y, z in [(0.214, 0.327), (0., 0.426), (-0.214, 0.327)]:
        pipe(mesh, [(-0.455, y, z), (0.455, y, z)], 0.013, 4, 1, False)
    for x in (-0.45, 0.45):
        turn(mesh, (x, 0., 0.242), X, [(-0.012, 0.143), (0.012, 0.143),
                                        (0.012, 0.108), (-0.012, 0.108)], 8, 0, False)
        turn(mesh, (x, 0., 0.242), X, [(0., 0.105), (0., 0.057)], 8, 2, False)
    turn(mesh, (0.176, 0.016, 0.544), (1., 0.277, 0.),
         [(-0.134, 0.015), (-0.046, 0.099), (0.016, 0.098), (0.13, 0.02)],
         7, lambda i: 4 if i == 2 else 3)
    pipe(mesh, [(0.031, -0.026, 0.532), (-0.074, -0.09, 0.436),
                (-0.154, -0.108, 0.44), (-0.176, -0.214, 0.377)], 0.009, 4, 5, False)


def krans(mesh, distant=False):
    # Four short reflective bands sit slightly proud of a moulded ring.
    # A hanging rope returns through the underside of each band.
    bands = []
    span = 6 if distant else 10
    for i in range(49):
        if distant and i%12 not in (0, 1, 3, 6, 9, 11):
            continue
        a = i*tau/48
        y = 0.063 if i%12 in (0, 1, 11) else 0.059
        band = []
        for j in range(span):
            t = j*tau/span
            r = (0.337 if distant else 0.344)+y*cos(t)
            band.append(mesh.verts.new((cos(a)*r, y*sin(t), sin(a)*r)))
        if bands:
            bridge(mesh, bands[-1], band, 1 if i%12 in (0, 1) else 0)
        bands.append(band)
    for k in range(4):
        curve = []
        steps = 4 if distant else 9
        for j in range(steps+1):
            a = tau*(k+j/steps)/4
            sag = sin(pi*j/steps)
            radius = (0.388 if distant else 0.393)+0.058*sag
            curve.append((radius*cos(a), -0.024*sag, radius*sin(a)-0.025*sag))
        pipe(mesh, curve, 0.011, 4 if distant else 6, 2, False)
        if distant:
            continue
        radial = (cos(tau*k/4), 0., sin(tau*k/4))
        socket = tuple(r*0.398 for r in radial)
        tangent = (-radial[2], 0., radial[0])
        turn(mesh, socket, tangent, [(-0.027, 0.018), (-0.021, 0.022), (0.021, 0.022), (0.027, 0.018)], 7, 1)


def krans_far(mesh):
    krans(mesh, True)


if __name__ == "__main__":
    palette = [("Enamel", (0.73, 0.138, 0.033)), ("Trim", (0.784, 0.726, 0.597)),
               ("Rope", (0.148, 0.146, 0.118)), ("Marker", (0.817, 0.146, 0.026)),
               ("Stripe", (0.851, 0.783, 0.639)), ("Lead", (0.47, 0.35, 0.211))]
    build = tools([knap, tina, krans, knap_far, tina_far, krans_far], palette, 1.25)
    save(build, "Skäret", Path(__file__).with_name("fittings.obj"), Path("target/varvet-blender/coast"))
