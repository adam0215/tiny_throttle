"""Form the kitchen's stove and coffee fittings with Blender in millimetres."""
from math import cos, sin, tau
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from blender_forms import loft, pipe, plate, tools, turn
from blender_mesh import save

X, Y, Z = (1., 0., 0.), (0., 1., 0.), (0., 0., 1.)
ORIGIN = (0., 0., 0.)


def paper(mesh):
    # A thin waved paper filter. Its open mouth creases over the black rim
    # while the paper below follows the taper to the drip valve.
    sections = []
    count = 52
    for z, r, ripple in [(234, 21, 0.), (279, 53, 1.6), (311, 65, 3.8),
                         (330, 66, 4.1), (330, 65.2, 4.1), (311, 64.2, 3.8),
                         (279, 52.2, 1.6), (234, 20.2, 0.)]:
        rim = []
        for i in range(count):
            angle = tau*i/count
            radius = r+ripple*((i%2)-0.5+0.261*sin(6*angle))
            height = z+ripple*0.422*sin(3*angle+0.4)
            rim.append((radius*cos(angle), radius*sin(angle), height))
        sections.append(rim)
    loft(mesh, sections, 0, False)

    # Damp grounds settle in the centre beneath the shower. A narrower
    # coffee stain remains on the paper where the water stood.
    roll = []
    for z, r in [(258., 40.), (276., 51.), (277., 44.), (271., 31.), (267., 18.), (264., 6.)]:
        points = []
        for i in range(24):
            a = tau*i/24
            wobble = 1.2*sin(3.*a+0.52*r)+0.73*sin(8*a+0.27*z)
            points.append((r*cos(a), r*sin(a), z+wobble))
        roll.append(points)
    loft(mesh, roll, lambda j: 2 if j in (1, 2) else 1)


def hinge(mesh):
    # The projecting lip captures the final drop. A second wall and rolled
    # edge show the thickness of the spout on the clear side of the carafe.
    stations = [(-77., 7., 177.), (-72., 12., 174.), (-64., 16., 166.), (-49., 22., 158.)]
    section = [(-1., 1.), (-0.95, 0.65), (-0.71, 0.23), (-0.36, 0.06),
               (0., 0.), (0.36, 0.06), (0.71, 0.23), (0.95, 0.65), (1., 1.)]
    section += [(0.846*y, 0.78*z+0.22) for y, z in reversed(section)]
    loft(mesh, [[(x, y*w, z+t*(184.-z)) for y, t in section] for x, w, z in stations])
    for sign in (-1, 1):
        pipe(mesh, [(x, sign*w*0.913, 183.5) for x, w, _ in stations], 1.33, 6, 1)

    # Hinge ears wrap around a real pin spanning the base of the thumb rest.
    for sign in (-1, 1):
        y = 10*sign
        plate(mesh, [(41., y-2.), (62., y-2.), (62., y+2.), (41., y+2.)],
              167., 190., 1, bevel=1.2)
    turn(mesh, (57., 0., 183.), Y,
         [(-14., 3.1), (-12., 4.2), (12., 4.2), (14., 3.1)], 10, 2)
    path = [(51., -7.), (78., -10.), (85., -7.), (85., 7.), (78., 10.), (51., 7.)]
    plate(mesh, path, 180., 187., 1, bevel=1.7)
    for i in range(4):
        x = 68.+3.7*i
        pipe(mesh, [(x, -7., 187.), (x, 7., 187.)], 0.87, 5, 1)


def crema(mesh):
    # A caramel-coloured meniscus with a few bright bubbles caught against
    # the glaze. The middle of the cup stays dark.
    sections = []
    count = 48
    for r, h, spread in [(36., 68., 0.), (36.2, 70.7, 0.), (34., 69.8, 0.21),
                         (31., 69.4, 1.), (26., 69.2, 1.), (13., 69.1, 0.41), (3., 69.1, 0.)]:
        row = []
        for i in range(count):
            a = tau*i/count
            variation = 1.3*sin(5*a+0.71)+0.77*sin(9*a)+0.42*sin(16*a)
            radius = r + variation*spread
            row.append((radius*cos(a), radius*sin(a), h))
        sections.append(row)
    loft(mesh, sections, lambda j: 0 if j>3 else 1)
    for i, size in enumerate((0.71, 1.22, 0.58, 1.02, 0.71, 0.68, 0.94, 1.2, 0.76, 0.63)):
        a = 1.83 + 0.076*i + (0.842 if i>5 else 0.)
        r = 33.6 + 0.61*sin(i*1.52)
        turn(mesh, (cos(a)*r, sin(a)*r, 69.6), Z,
             [(0., size), (0.57, size*0.88), (size+0.211, size*0.46)], 7,
             lambda j: 2 if j == 3 else 1, True)


def ears(mesh):
    # Thickened cast-on lugs take the bending load of the iron pot. The
    # small return underneath is dark where a wet mitt meets the iron.
    for side in (-1, 1):
        shape = [(102., 27.), (121., 29.), (137., 37.), (137., 47.),
                 (120., 52.), (102., 48.)]
        shape = [(x, side*y) for x, y in shape[::side]]
        plate(mesh, shape, 85., 98., 0, bevel=3.)
        turn(mesh, (120., side*41., 91.), (0.91, side*0.37, 0.),
             [(-12., 7.7), (-7., 10.), (2., 9.), (7., 6.)], 9, 0)


def knob(mesh):
    # Two-part steel fitting, a dished button and a recessed enamel band.
    turn(mesh, ORIGIN, Z, [(132., 16.), (134., 21.), (136., 17.5), (138., 12.),
                         (144., 12.), (148., 17.), (153., 24.), (157., 26.),
                         (162., 26.), (165., 24.), (166., 18.), (166., 14.),
                         (163.8, 13.), (163.7, 4.)], 24, lambda j: 1 if j in (8, 12, 13, 14) else 0)
    # A simple raised crown mark stamped into the removable button.
    path = [(-7., -5.), (-9., 4.), (-4., -1.), (0., 6.), (4., -1.), (9., 4.), (7., -5.)]
    plate(mesh, path[::-1], 163.6, 165.4, 0, bevel=0.46)


def spoon(mesh):
    # A shallow S curve from handle to bowl. On the front, each elliptical
    # cross-section hollows inwards until the tip rolls up again.
    sections = [(-5., 6., 6., 0., 0.), (6., 7., 6., 0., 0.), (14., 12., 5., -1., 1.3),
                (21., 18., 4.1, -3., 3.8), (31., 24., 3., -4., 7.3),
                (43., 28., 2.8, -5., 9.), (56., 27., 2.6, -7., 9.2),
                (66., 24., 2.3, -9., 7.6), (74., 19., 2.2, -10., 5.),
                (80., 13., 2., -10., 2.1), (83., 7., 1.8, -10., 0.6),
                (84., 2., 1.4, -10., 0.)]
    rays = [(cos(i*tau/16), sin(i*tau/16)) for i in range(16)]
    loft(mesh, [[(w*x, back+bow*(1-x*x)+thickness*y, z) for x, y in rays]
                for z, w, thickness, back, bow in sections])
    turn(mesh, ORIGIN, Z, [(-42., 6.6), (-39., 7.2), (-25., 7.3), (-21., 6.7)], 12, 0)
    turn(mesh, ORIGIN, Z, [(-39., 7.5), (-34., 7.6)], 12, 2, False)
    turn(mesh, ORIGIN, Z, [(-28., 7.6), (-26., 7.6)], 12, 1, False)


def board(mesh):
    # Rounded end with a genuine hole. Both sides turn into it along a
    # shallow chamfer that keeps the leather lacing clear of a sharp edge.
    def contour(bevel):
        r = 20.5-bevel
        path = [(r*cos(i*tau/24), r*sin(i*tau/24)) for i in range(13)]
        return path+[(-r, -13.), (-r, -28.), (-r, -69.), (0., -69.),
                     (r, -69.), (r, -28.), (r, -13.)]

    def outline(bevel, y):
        return [(x, y, z) for x, z in contour(bevel)]

    def eye(r, y):
        path = []
        for x, z in contour(1.5):
            k = r/(x*x+z*z)**0.5
            path.append((x*k, y, z*k))
        return path

    loft(mesh, [outline(1.9, -11.5), eye(8.9, -11.5), eye(7., -9.6),
                eye(7., 9.6), eye(8.9, 11.5), outline(1.9, 11.5),
                outline(0., 9.6), outline(0., -9.6), outline(1.9, -11.5)],
         lambda j: int(j in (2, 3, 4)), False)
    # Knotted leather tag through the eye. Both tails are tensioned towards
    # the loop, which is bent to rest on the back of the board.
    pipe(mesh, [(4., 14.8, 7.), (2., 14.7, 3.), (0., 13., 1.), (0., 8., 1.),
                (0., -9., 1.), (0., -14., 3.), (-2., -16., 8.)], 2.28, 7, 1)
    turn(mesh, (-2., -16., 7.), (0.28, 0., 1.),
         [(-6., 1.9), (-4., 3.7), (0., 4.3), (3., 3.1), (5., 1.8)], 8, 1)


def clasp(mesh):
    # Brass bail and sprung clasp for the pantry tins.
    pin = (-8., -3.2, -8.)
    turn(mesh, pin, X, [(-2., 2.4), (0., 3.1), (16., 3.1), (18., 2.4)], 8, 1)
    for sign in (-1, 1):
        a = sign*6.8
        pipe(mesh, [(a, -2., -7.), (a, -5., -10.), (a, -5., -25.),
                    (a, -4., -28.), (0., -4., -28.)], 1.1, 6, 0)
    arm = [(-5., -4.), (5., -4.), (5., 1.), (-5., 1.)]
    plate(mesh, arm, -40., -21., 0, bevel=1.1)
    turn(mesh, (0., -4., -23.), X, [(-8., 1.8), (8., 1.8)], 8, 0)
    turn(mesh, (0., 0., -35.), (0., -1., 0.),
         [(0., 2.1), (5., 2.1), (5.9, 1.7)], 7, 1)


if __name__ == "__main__":
    palette = [("Nickel", (0.58, 0.62, 0.65)), ("Coffee", (0.046, 0.02, 0.01)),
               ("Cork", (0.512, 0.256, 0.131))]
    models = tools([paper, hinge, crema, ears, knob, spoon, board, clasp], palette, 0.27)
    for model in models:
        for vertex in model.vertices:
            vertex.co *= 0.001
    save(models, "Köket", Path(__file__).with_suffix(".obj"), Path("target/varvet-blender/home"))
