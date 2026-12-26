"""An everyday, three-speed orchard roadster. All dimensions in metres."""
from math import cos, exp, sin, tau
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from blender_forms import face, loft, pipe, plate, tools, turn
from blender_mesh import save
from cykel import PAINT


X, Y, Z = (1., 0., 0.), (0., 1., 0.), (0., 0., 1.)
PAINTED, GOLD, RUBBER, CANVAS, LEATHER, CHROME, IRON, STOP, GLASS, BRASS = range(10)
BACK, FRONT = -0.554, 0.552
CRANK = (-0.083, 0., 0.327)


def wheels(mesh):
    for x in (BACK, FRONT):
        # A tanwall city tyre, stainless rim and two opposing flanges.
        hub = x, 0., 0.339
        section = [(-0.006, 0.302), (-0.014, 0.307), (-0.021, 0.316),
                   (-0.020, 0.327), (-0.014, 0.335), (0., 0.34), (0.014, 0.335),
                   (0.020, 0.327), (0.021, 0.316), (0.014, 0.307), (0.006, 0.302)]
        turn(mesh, hub, Y, section, 44, lambda i: CANVAS if i in (1, 2, 9, 10) else RUBBER, False)
        turn(mesh, hub, Y, [(-0.012, 0.295), (-0.013, 0.307), (0.013, 0.307),
                            (0.012, 0.295), (0., 0.29), (-0.012, 0.295)], 40, CHROME, False)
        turn(mesh, hub, Y, [(-0.065, 0.013), (-0.054, 0.017), (-0.039, 0.025),
                            (-0.032, 0.025), (-0.031, 0.015), (0.031, 0.015),
                            (0.032, 0.025), (0.039, 0.025), (0.054, 0.017),
                            (0.065, 0.013)], 10, CHROME)
        for i in range(32):
            side = 1 if i % 2 else -1
            ahead = 3 if (i // 2) % 2 else -3
            a, b = tau*i/32, tau*(i+ahead)/32
            start = x+0.02*cos(a), 0.035*side, 0.339+0.02*sin(a)
            end = x+0.294*cos(b), 0., 0.339+0.294*sin(b)
            pipe(mesh, [start, end], 0.0015, 3, CHROME, False)

        a = 0.41 if x==FRONT else -0.293
        end = 3.284 if x==FRONT else 3.517
        # The folded edge of each curved mudguard carries a narrow rolled bead.
        arc = [[(x+r*cos(a+(end-a)*i/22), y, 0.339+r*sin(a+(end-a)*i/22))
                for y, r in [(-0.027, 0.349), (-0.026, 0.357), (-0.018, 0.364), (0., 0.366),
                             (0.018, 0.364), (0.026, 0.357), (0.027, 0.349),
                             (0.02, 0.35), (0., 0.362), (-0.02, 0.35)]] for i in range(23)]
        loft(mesh, arc, PAINTED)
        for side in (-1, 1):
            endpoint = arc[-3][0 if side==-1 else 6]
            pipe(mesh, [(x, side*0.058, 0.339), endpoint], 0.0032, 4, CHROME)
            turn(mesh, (x, side*0.066, 0.339), (0., side, 0.),
                 [(0., 0.013), (0.006, 0.013), (0.007, 0.009)], 6, IRON)


def steel(mesh):
    # The front blades bow forward below the crown. Each stay joins its own
    # dropout outside the tyre. There are no rods through the wheels.
    post = (-0.242, 0., 0.811)
    neck = [(0.402, 0., 0.706), (0.32, 0., 0.907)]
    for start, end, r in [(post, CRANK, 0.017), (neck[0], neck[1], 0.022),
                          (CRANK, neck[0], 0.019), (post, (0.348, 0., 0.837), 0.015)]:
        pipe(mesh, [start, end], r, 9, PAINTED)
    for side in (-1, 1):
        rear = BACK, side*0.055, 0.339
        pipe(mesh, [rear, (-0.406, side*0.042, 0.564), (-0.284, side*0.027, 0.749),
                    (-0.231, side*0.011, 0.785)], 0.009, 7, PAINTED)
        pipe(mesh, [rear, (-0.351, side*0.044, 0.317), (-0.178, side*0.038, 0.322),
                    (-0.083, side*0.02, 0.327)], 0.0105, 7, PAINTED)
        pipe(mesh, [(FRONT, side*0.055, 0.339), (0.522, side*0.052, 0.368),
                    (0.501, side*0.048, 0.405), (0.431, side*0.041, 0.666),
                    (0.418, side*0.033, 0.697), (0.401, 0., 0.715)],
             lambda i: (0.008, 0.009, 0.011, 0.014, 0.015, 0.017)[i], 8, PAINTED)
        pipe(mesh, [(-0.175, 0.0152*side, 0.816), (0.278, 0.0152*side, 0.835)],
             0.0016, 4, GOLD)
    for j in (0., 0.022, 0.146, 0.168, 0.192):
        neck_start = (0.402-0.408*j, 0., 0.706+j)
        turn(mesh, neck_start, (-0.408, 0., 1.), [(0., 0.023), (0.008, 0.023)],
             10, CHROME if j in (0., 0.192) else GOLD)
    turn(mesh, post, (-0.32, 0., 1.), [(-0.042, 0.018), (0., 0.018), (0., 0.013),
                                    (0.091, 0.013)], 9, CHROME)


def seat(mesh):
    # The backs of the brass studs also retain the rolled edge. Soft leather
    # first widens at the sit bones and then rounds into the horn.
    def ring(x, width, high):
        return [(x, width*cos(tau*j/14),
                 high+0.021*sin(tau*j/14)-0.011*exp(-13*cos(tau*j/14)**2)) for j in range(14)]
    body = [(-0.402, 0.048, 0.936), (-0.388, 0.083, 0.94), (-0.361, 0.091, 0.935),
            (-0.32, 0.087, 0.921), (-0.284, 0.064, 0.912), (-0.244, 0.042, 0.914),
            (-0.191, 0.026, 0.917), (-0.157, 0.024, 0.919), (-0.141, 0.012, 0.916)]
    loft(mesh, [ring(*station) for station in body], LEATHER)
    for side in (-1, 1):
        pipe(mesh, [(x, side*w, h-0.008) for x, w, h in body], 0.0022, 5, CANVAS)
        for x, w, h in body[1::3]:
            turn(mesh, (x, side*w, h), (0., side, 0.),
                 [(-0.003, 0.005), (0., 0.005), (0.002, 0.003)], 6, BRASS)
        pipe(mesh, [(-0.35+0.017*cos(tau*i/7), side*0.053+0.017*sin(tau*i/7),
                     0.864+i*0.0021) for i in range(22)], 0.0031, 4, CHROME)
        pipe(mesh, [(-0.376, side*0.048, 0.865), (-0.32, side*0.047, 0.865),
                    (-0.263, side*0.014, 0.869), (-0.173, side*0.012, 0.897)], 0.006, 5, IRON)


def controls(mesh):
    pipe(mesh, [(0.319, 0., 0.905), (0.291, 0., 0.981), (0.296, 0., 0.999),
                (0.367, 0., 1.017)], 0.014, 9, CHROME)
    turn(mesh, (0.367, 0., 1.017), Y, [(-0.02, 0.021), (0.02, 0.021)], 10, IRON)
    for side in (-1, 1):
        pipe(mesh, [(0.367, 0., 1.017), (0.369, 0.144*side, 1.025),
                    (0.356, 0.193*side, 1.043), (0.326, 0.222*side, 1.047),
                    (0.298, 0.234*side, 1.048), (0.166, 0.234*side, 1.048)],
             0.011, 8, CHROME)
        grip = 0.156, 0.234*side, 1.048
        turn(mesh, grip, X, [(0., 0.01), (0.003, 0.017), (0.01, 0.019),
                             (0.014, 0.017), (0.111, 0.017), (0.115, 0.02),
                             (0.122, 0.02), (0.126, 0.012)], 9,
             lambda i: CHROME if i in (0, 1, 7) else RUBBER)
        for k in (0.021, 0.033, 0.093, 0.105):
            turn(mesh, grip, X, [(k, 0.016), (k+0.002, 0.0185),
                                 (k+0.004, 0.016)], 9, RUBBER, False)
    # A short lever on the right feeds the cable to the front caliper.
    pipe(mesh, [(0.291, 0.226, 1.042), (0.289, 0.213, 1.016),
                (0.251, 0.191, 1.005), (0.2, 0.18, 1.003),
                (0.192, 0.18, 1.005)], 0.0058, 6, CHROME)
    pipe(mesh, [(0.286, 0.216, 1.021), (0.392, 0.163, 1.001),
                (0.449, 0.093, 0.979), (0.466, 0.022, 0.932),
                (0.463, -0.024, 0.879), (0.443, -0.046, 0.812),
                (0.407, -0.051, 0.706)], 0.0031, 5, RUBBER)
    turn(mesh, (0.364, -0.167, 1.035), Z, [(0., 0.009), (0.01, 0.012),
                                          (0.011, 0.03), (0.018, 0.03),
                                          (0.027, 0.025), (0.035, 0.012), (0.036, 0.005)],
         12, lambda i: BRASS if i in (4, 5, 6) else IRON)
    pipe(mesh, [(0.362, -0.164, 1.047), (0.32, -0.176, 1.04),
                (0.314, -0.18, 1.043)], 0.0057, 5, IRON)


def drive(mesh):
    # A closed chain case shields the rider's skirt from the oiled upper run.
    turn(mesh, CRANK, Y, [(-0.063, 0.016), (-0.037, 0.021),
                          (0.034, 0.021), (0.036, 0.011), (0.092, 0.011)], 10, IRON)
    turn(mesh, (-0.083, 0.068, 0.327), Y, [(-0.009, 0.078), (-0.009, 0.099),
                                           (0.009, 0.099), (0.009, 0.078),
                                           (-0.009, 0.078)], 28, IRON, False)
    for i in range(5):
        a = tau*i/5
        pipe(mesh, [(-0.083, 0.066, 0.327),
                    (-0.083+0.086*cos(a), 0.066, 0.327+0.086*sin(a))], 0.007, 6, CHROME)
    turn(mesh, (BACK, 0.067, 0.339), Y, [(-0.009, 0.038), (0.009, 0.038)], 14, IRON)
    pipe(mesh, [(BACK, 0.068, 0.301), (-0.083, 0.068, 0.229)], 0.0048, 5, IRON)
    # The channel flares around the front sprocket.
    case = [(BACK-0.017, 0.351, 0.371), (BACK, 0.341, 0.385),
            (-0.172, 0.374, 0.439), (-0.093, 0.37, 0.439), (-0.042, 0.339, 0.433),
            (-0.013, 0.306, 0.414), (0.014, 0.295, 0.387),
            (0.03, 0.296, 0.344), (0.032, 0.303, 0.327)]
    loft(mesh, [[(x, y, z) for y, z in [(0.052, high-0.011), (0.052, high-0.018),
                                        (0.078, high-0.018), (0.078, low), (0.083, low),
                                        (0.085, high-0.007), (0.078, high),
                                        (0.058, high)]] for x, low, high in case], PAINTED)
    pipe(mesh, [(x, 0.085, high-0.012) for x, low, high in case], 0.0017, 4, GOLD)
    for sign in (-1, 1):
        cx, cy, cz = -0.083+sign*0.142, sign*0.097, 0.327+sign*0.069
        pipe(mesh, [(-0.083, cy*0.51, 0.327), (-0.083, cy, 0.327),
                    (cx, cy, cz), (cx, cy*2, cz)], 0.011, 8, CHROME)
        plate(mesh, [(cx+dx, cy*1.50+dy) for dx, dy in
                     [(-0.037,-0.047),(0.037,-0.047),(0.037,0.047),(-0.037,0.047)]],
              cz-0.012, cz+0.012, RUBBER, 0.004)
        for side in (-1, 1):
            turn(mesh, (cx+side*0.037, cy*1.50, cz), (side, 0., 0.),
                 [(-0.003, 0.009), (0.001, 0.009)], 8, GOLD)


def fittings(mesh):
    for side in (-1., 1.):
        # The carrier supports the lamp. The folded spring locks parcels down.
        pipe(mesh, [(BACK, side*0.054, 0.339), (-0.735, side*0.068, 0.727),
                    (-0.746, side*0.068, 0.746), (-0.417, side*0.068, 0.746),
                    (-0.251, side*0.02, 0.774)], 0.007, 6, PAINTED)
        pipe(mesh, [(-0.678, 0., 0.761), (-0.678, side*0.043, 0.761),
                    (-0.46, side*0.043, 0.761), (-0.448, side*0.043, 0.746)],
             0.0045, 6, CHROME)
    for i in range(5):
        x = -0.746+i*0.073
        pipe(mesh, [(x, -0.069, 0.746), (x, 0.069, 0.746)], 0.006, 6, PAINTED)
    turn(mesh, (-0.746, 0., 0.723), X, [(-0.033, 0.019), (-0.029, 0.026),
                                       (-0.017, 0.029), (-0.009, 0.029), (0.011, 0.023)],
         12, lambda i: STOP if i < 3 else CHROME)
    pipe(mesh, [(0.392, 0., 0.736), (0.481, 0., 0.756), (0.479, 0., 0.813)],
         0.008, 6, CHROME)
    turn(mesh, (0.504, 0., 0.81), X, [(-0.081, 0.012), (-0.066, 0.033),
                                    (-0.028, 0.049), (0.007, 0.05), (0.014, 0.053),
                                    (0.028, 0.051), (0.03, 0.044), (0.035, 0.037),
                                    (0.04, 0.019)], 14,
         lambda i: PAINTED if i < 4 else CHROME if i < 7 else GLASS)
    pipe(mesh, [(-0.122, 0.028, 0.327), (-0.203, 0.076, 0.164),
                (-0.24, 0.163, 0.009), (-0.271, 0.176, 0.008)], 0.008, 7, IRON)


if __name__ == "__main__":
    palette = [(name, tuple((v/255)**2.2 for v in rgb)) for name, rgb in PAINT.items()]
    models = tools([wheels, steel, seat, controls, drive, fittings], palette, 1.91)
    save(models, "Äppelbacken", Path(__file__).with_suffix(".obj"), Path("target/varvet-blender/farm"))
