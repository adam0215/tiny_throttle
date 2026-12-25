"""Mouldings and castings for the Äppelbacken orchard tractor."""
from math import cos, exp, sin, tau
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from blender_forms import loft, pipe, plate, tools, turn
from blender_mesh import save


X, Y, Z = (1., 0., 0.), (0., 1., 0.), (0., 0., 1.)
ORIGIN = (0., 0., 0.)


def tyre(mesh, radius, width, count):
    # The outer ribs curve as they approach the shoulder. An alternating
    # pitch leaves a path for mud to escape between the two runs of lugs.
    def point(dx, phi, r):
        y = radius*r*cos(phi)
        z = radius*r*sin(phi)
        pressure = exp(-37.*(z/radius+1.01)**2)
        return dx*width*(1.+pressure*0.046), y, max(-radius-0.0049, z)

    wall = [(-0.74, 0.543), (-0.937, 0.619), (-1.006, 0.711),
            (-0.981, 0.836), (-0.861, 0.914), (-0.428, 0.948),
            (0., 0.953), (0.428, 0.948), (0.861, 0.914), (0.981, 0.836),
            (1.006, 0.738), (0.991, 0.659), (0.922, 0.591), (0.806, 0.549)]
    segments = 36
    loft(mesh, [[point(dx, tau*j/segments, r) for j in range(segments)]
                for dx, r in wall], 0, False)
    # A shallow raised bead follows the loaded sidewall into the flat.
    for band in [[(0.962, 0.614), (0.973, 0.621), (0.984, 0.632), (0.972, 0.636)],
                 [(0.986, 0.813), (1.012, 0.824), (0.976, 0.838)]]:
        loft(mesh, [[point(dx, tau*i/segments, r) for i in range(segments)]
                    for dx, r in band], 1, False)

    for lane in (-1, 1):
        for j in range(count):
            angle = tau*((j+0.384*(lane>0))/count-0.25)
            sections = []
            for u, r, w in [(-0.062, 1.006, 0.043), (0.32, 1.013, 0.051),
                            (0.811, 0.994, 0.059), (0.958, 0.956, 0.052)]:
                phi = angle+0.158*u+0.048*u*(1-u)
                profile = [(-1., -0.084), (-0.91, -0.014), (-0.69, 0.),
                           (0.724, 0.), (0.984, -0.019), (1.16, -0.092)]
                # Increasing angle runs toward the crown of the tread.
                section = [point(lane*u, phi+w*d, r+h) for d, h in profile]
                sections.append(section[::lane])
            # A lighter edge where the steel door sill scuffs the outermost
            # tread. Cut-edge faces are part of the same moulded rubber.
            loft(mesh, sections, lambda i: int(i == 4 and j%5 in (1, 2)))


def front(mesh):
    tyre(mesh, 0.496, 0.139, 18)


def rear(mesh):
    tyre(mesh, 0.778, 0.214, 21)


def ballast(mesh):
    # One slotted suitcase weight, with a cast handle and eased arrises.
    # The opening runs across the entire rack on the front of the tractor.
    outline = [(-0.145, -0.172), (0.129, -0.172), (0.165, -0.134), (0.173, 0.039),
               (0.162, 0.099), (0.12, 0.166), (0.103, 0.174), (0.035, 0.174),
               (-0.082, 0.167), (-0.138, 0.11), (-0.169, 0.041), (-0.173, -0.133)]
    hole = [(-0.007, 0.081), (0.046, 0.081), (0.092, 0.082), (0.103, 0.09),
            (0.103, 0.104), (0.096, 0.12), (0.074, 0.121), (0.026, 0.121),
            (-0.052, 0.121), (-0.063, 0.115), (-0.063, 0.093), (-0.05, 0.081)]
    def plate_face(x, path, scale):
        return [(x, y*scale, z*scale) for y, z in path]
    loft(mesh, [plate_face(x, path, k) for x, path, k in [
        (-0.031, outline, 1.), (0.031, outline, 1.), (0.041, outline, 0.933),
        (0.041, hole, 1.), (-0.041, hole, 1.), (-0.041, outline, 0.933),
        (-0.031, outline, 1.)]], lambda j: int(j == 4), False)


def lamp(mesh):
    # A spun steel back, retaining rim and a parabolic reflector with a
    # small central lamp shield. The fluted front sits inside the bezel.
    turn(mesh, ORIGIN, Y, [(-0.132, 0.044), (-0.111, 0.083), (-0.072, 0.113),
                          (-0.021, 0.127), (0.045, 0.127), (0.058, 0.124),
                          (0.064, 0.12), (0.082, 0.122), (0.092, 0.116),
                          (0.091, 0.103), (0.085, 0.099), (0.063, 0.099)],
         22, lambda i: (0 if i<=5 else 1 if i in (6, 10, 11) else 2), False)
    turn(mesh, ORIGIN, Y, [(0.086, 0.099), (0.019, 0.073), (-0.011, 0.038), (-0.021, 0.019)],
         16, 2, False)
    turn(mesh, ORIGIN, Y, [(-0.012, 0.017), (0.016, 0.016), (0.041, 0.029),
                          (0.055, 0.018)], 10, lambda i: 4 if i<3 else 1)
    turn(mesh, ORIGIN, Y, [(0.086, 0.1), (0.096, 0.074), (0.101, 0.029), (0.102, 0.002)],
         16, 3, False)
    for k in (-2, -1, 1, 2):
        x = k*0.031
        h = (0.095**2-x*x)**0.5
        pipe(mesh, [(x, 0.085, -h), (x, 0.097-0.002*k*k, 0.), (x, 0.085, h)],
             0.0023, 4, 2, False)


def step(mesh):
    # The open slots pass all the way through. Turned-down hems reinforce
    # both ends, with the polished grip surfaces set on the cross strips.
    for side in (-1, 1):
        y = side*0.161
        plate(mesh, [(-0.122, y-0.014), (0.122, y-0.014), (0.122, y+0.014), (-0.122, y+0.014)],
              -0.026, 0.021, 0, bevel=0.005)
    for i in range(6):
        x = -0.111+i*0.0444
        profile = [(x-0.013, -0.155), (x+0.013, -0.155), (x+0.013, 0.155), (x-0.013, 0.155)]
        plate(mesh, profile, -0.011, 0.015, 0)
        plate(mesh, profile, 0.014, 0.025, 1)
    plate(mesh, [(0.114, -0.162), (0.126, -0.162), (0.126, 0.162), (0.114, 0.162)],
          -0.019, 0.017, 2)


def seat(mesh):
    # The cab faces +Y. A moulded shell sits on a sprung scissor base
    # carrying a worn vinyl pad, raised side rolls and a split back.
    def bar(x, a, b):
        pipe(mesh, [(x, -0.159, a), (x, 0.141, b)], 0.017, 5, 0)
    for x in (-0.147, 0.147):
        bar(x, 0.012, 0.124)
        bar(x, 0.124, 0.012)
        turn(mesh, (x, -0.005, 0.068), X, [(-0.027, 0.021), (0.027, 0.021)], 6, 1)
    outline = [(-0.203, -0.211), (0.203, -0.211), (0.245, -0.178),
               (0.244, 0.186), (0.213, 0.222), (-0.213, 0.222),
               (-0.244, 0.186), (-0.245, -0.178)]
    plate(mesh, outline, 0.116, 0.147, 0, bevel=0.009)
    rings = [(0.136, 0.229, 0.204), (0.158, 0.259, 0.228),
             (0.213, 0.26, 0.234), (0.234, 0.234, 0.217), (0.229, 0.136, 0.093)]
    loft(mesh, [[(x*cos(tau*i/18), y*sin(tau*i/18), z) for i in range(18)]
                for z, x, y in rings], lambda j: 1 if j<2 else 2)
    for s in (-1, 1):
        arch = [(0.163, 0.071), (0.211, 0.088), (0.249, 0.064), (0.266, 0.031)]
        loft(mesh, [[(s*0.197+w*0.631*cos(tau*i/12), w*2.15*sin(tau*i/12), z)
                     for i in range(12)] for z, w in arch], 2)
        pipe(mesh, [(s*0.197, -0.18, 0.131), (s*0.222, -0.185, 0.291),
                    (s*0.18, -0.253, 0.562)], 0.018, 6, 0)
        pipe(mesh, [(s*0.206, -0.185, 0.19), (s*0.259, -0.129, 0.383),
                    (s*0.262, 0.059, 0.391)], 0.016, 6, 1)
        p = 0.259*s
        rail = [(p-0.032, -0.165), (p+0.032, -0.165), (p+0.039, 0.083),
                (p+0.029, 0.109), (p-0.029, 0.109), (p-0.039, 0.083)]
        plate(mesh, rail, 0.382, 0.428, 1, bevel=0.013)
    shape = [(0., -0.04), (0.432, -0.039), (0.811, -0.012), (1., 0.04),
             (0.957, 0.112), (0.781, 0.131), (0.494, 0.091), (0., 0.073)]
    shape += [(-x, y) for x, y in shape[-2:0:-1]]
    stations = [(0.219, 0.186, -0.178), (0.254, 0.246, -0.19),
                (0.403, 0.259, -0.209), (0.573, 0.239, -0.244),
                (0.629, 0.203, -0.253), (0.644, 0.163, -0.254)]
    loft(mesh, [[(x*width, y+rear, z) for x, y in shape]
                for z, width, rear in stations], lambda j: 1 if j<2 else 2)
    for sign in (-1, 1):
        pipe(mesh, [(0.802*width*sign, rear+0.128, z) for z, width, rear in stations],
             0.0055, 5, 3)
    for j in range(4):
        z = 0.285+0.082*j
        y = -0.126-0.018*j
        pipe(mesh, [(-0.139, y+0.023, z), (-0.064, y+0.01, z),
                    (0., y, z-0.009), (0.064, y+0.01, z), (0.139, y+0.023, z)],
             0.0075, 5, 1, False)


def fob(mesh):
    # Lever selector, leather gaiter, pressed ring and rounded grip.
    turn(mesh, ORIGIN, Z, [(0., 0.066), (0.019, 0.064)], 12, 0)
    stations = [(0.018, 0.056), (0.033, 0.055), (0.046, 0.041),
                (0.057, 0.049), (0.071, 0.032), (0.079, 0.043),
                (0.095, 0.024), (0.108, 0.033), (0.12, 0.013)]
    turn(mesh, ORIGIN, Z, stations, 10, 1)
    pipe(mesh, [(0., 0., 0.102), (0.007, 0.012, 0.176),
                (0.015, 0.027, 0.199), (0.018, 0.11, 0.256)], 0.011, 7, 0)
    turn(mesh, (0.018, 0.11, 0.256), (0.06, 0.378, 1.),
         [(-0.013, 0.017), (0.004, 0.032), (0.039, 0.035),
          (0.047, 0.032), (0.052, 0.021)], 10, lambda j: 2 if j in (2, 3) else 1)


def latch(mesh):
    # Door catch, pin and handle in the side plane of the cab.
    outline = [(-0.006, -0.079), (0.016, -0.079), (0.021, 0.055),
               (0.016, 0.076), (-0.006, 0.076)]
    plate(mesh, outline, -0.029, 0.029, 0, bevel=0.008)
    turn(mesh, (0.017, -0.055, 0.), X,
         [(0., 0.017), (0.012, 0.016), (0.014, 0.011)], 10, 1)
    pipe(mesh, [(0.013, 0.021, 0.), (0.038, 0.018, 0.),
                (0.046, 0.035, -0.003), (0.046, 0.132, -0.017),
                (0.041, 0.159, -0.019)], 0.014, 7, 2)


if __name__ == "__main__":
    palette = [("Cast", (0.088, 0.099, 0.107)), ("Detail", (0.153, 0.137, 0.114)),
               ("Rim", (0.411, 0.209, 0.104)), ("Light", (0.62, 0.572, 0.426)),
               ("Bulb", (0.951, 0.841, 0.632))]
    models = tools([rear, front, seat, ballast, lamp, step, fob, latch], palette, 1.6)
    save(models, "Äppelbacken", Path(__file__).with_suffix(".obj"), Path("target/varvet-blender/farm"))
