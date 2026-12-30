"""Drying laundry, restrained at the pegs and free below the fold."""
from math import cos, exp, sin, tau
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from blender_forms import face, loft, pipe, tools, turn
from blender_mesh import save
from tvatt import SHEETS, wire


def cord(mesh):
    pipe(mesh, [(x/4, 0., wire(x/4)) for x in range(-16, 17)], 0.0061, 6, 6)
    for side in (-1., 1.):
        # A screw eye and two tight turns of the free end at each post.
        turn(mesh, (3.937*side, 0., 2.37), (side, 0., 0.),
             [(-0.027, 0.008), (0.017, 0.008)], 6, 5)
        pipe(mesh, [((3.891+0.024*cos(tau*j/12))*side, 0., 2.37+0.024*sin(tau*j/12))
                    for j in range(13)], 0.005, 6, 5, False)
        knot = [((3.875-j*0.0015)*side, 0.0105*cos(tau*j/8),
                 wire(3.875-j*0.0015)+0.0105*sin(tau*j/8)) for j in range(17)]
        pipe(mesh, knot+[(3.831*side, 0.012, 2.345), (3.824*side, 0.012, 2.316)], 0.0059, 5, 6)


def peg(mesh, x, angle):
    # The spring passes through the mouth of both birch halves. The slot on
    # the inside of each jaw matches the diameter of rope plus folded hem.
    outline = [(0.007, -0.014), (0.017, -0.012), (0.016, 0.037), (0.023, 0.077),
               (0.014, 0.079), (0.004, 0.033), (0.008, 0.027), (0.005, 0.019),
               (0.005, 0.008), (0.01, 0.), (0.006, -0.008)]

    def p(i, j, k):
        return x+i, j*cos(angle)-k*sin(angle), wire(x)+j*sin(angle)+k*cos(angle)

    for side in (-1, 1):
        loft(mesh, [[p(i, j*side, k) for j, k in outline[::side]]
                    for i in (-0.008, 0.008)], 4)
    turn(mesh, p(0., 0., 0.028), (1., 0., 0.),
         [(-0.0092, 0.006), (-0.007, 0.0077), (0.007, 0.0077), (0.0092, 0.006)], 8, 5)
    pipe(mesh, [p(-0.009, -0.015, 0.039), p(-0.009, 0., 0.028),
                p(-0.008, 0.0158, 0.015), p(0.008, 0.0158, 0.015),
                p(0.009, 0., 0.028), p(0.009, -0.015, 0.039)], 0.0015, 4, 5)


def wash(mesh, index):
    center, w, h, dye = SHEETS[index]
    phi = (index+1)*2.399
    sheet = h > 1.
    nx = 30 if sheet else 20
    # Crest, return and hems are explicit loops. Interior rows follow the
    # gravity folds, with extra samples where the narrow pleats fan out.
    rows = [-0.082, -0.049, -0.017, -0.0001, 0., 0.0001, 0.017,
            0.067, 0.159, 0.288, 0.453, 0.615, 0.745, 0.837, 0.855, 0.882, 0.895,
            0.95, 0.989, 1.]
    if sheet:
        rows[10:-2] = [i/16 for i in range(6, 16)]

    def point(u, v):
        x = center+w*u
        if abs(v) <= 0.0001:
            return x, 0.009*v/0.0001, wire(x)+0.009*(1-abs(v)/0.0001)
        if v < 0:
            drop = v*(1.+0.102*sin(phi+u*5.))
            return x, -0.009+v*(0.14+0.063*sin(23*u+phi)), wire(x)+drop
        free = 1.-exp(-v*6.1)
        # Diagonal tension radiates from each peg. Differential shrinkage
        # gently gathers the side seams and pulls one corner above the other.
        pull = (abs(u)-0.432)/(0.075+0.44*v)
        ripple = sin(phi+u*(31. if sheet else 22.)+2.7*v)
        low = cos(phi-12.4*u+v)
        x += free*w*(0.013*sin(phi+v*3.4)-0.031*u*v+0.004*ripple)
        z = wire(x)-v*h + free*(0.021*sin(phi)*u+0.008*low)
        z += 0.013*free*exp(-pull*pull)
        y = 0.009+v*min(0.137, h*0.154)
        y += free*w*(0.029*ripple+0.032*low+0.022*sin(7.*pull)*exp(-pull*pull))
        return x, y, z

    # Double-sided with a shared topology, 1.8 mm separating the opposing
    # normals. The tiny return closes each free edge around the same cut.
    grids = []
    for outer in (True, False):
        grid = []
        for v in rows:
            row = []
            for i in range(nx+1):
                x, y, z = point(i/nx-0.5, v)
                if not outer:
                    if v == 0:
                        z -= 0.0018
                    else:
                        y += 0.0018 if v < 0 else -0.0018
                row.append(mesh.verts.new((x, y, z)))
            grid.append(row)
        grids.append(grid)
        for j, v in enumerate(rows[1:], 1):
            slot = dye
            if (not sheet and v in (0.855, 0.895)) or (sheet and v == 0.989):
                slot = 1 if dye == 0 else 0
            if index == 1 and v in (0.855, 0.895):
                slot = 3
            for i in range(nx):
                quad = (grid[j-1][i], grid[j-1][i+1], grid[j][i+1], grid[j][i])
                face(mesh, quad if outer else quad[::-1], slot)
    a, b = grids
    for i, step in [(0, 1), (-1, -1)]:
        for j in range(len(rows)-1):
            face(mesh, (a[j][i], a[j+1][i], b[j+1][i], b[j][i])[::step], dye)
        for j in range(nx):
            face(mesh, (a[i][j+1], a[i][j], b[i][j], b[i][j+1])[::step], dye)


def linen(mesh):
    for i in range(len(SHEETS)):
        wash(mesh, i)


def clips(mesh):
    for i, (x, w, _, _) in enumerate(SHEETS):
        for side in (-1, 1):
            peg(mesh, x+side*w*0.432, 0.09*sin(2.78*i+side))


PARTS = [cord, clips, linen]


if __name__ == "__main__":
    from workbenches import TABLES

    table = TABLES["farm/linen"]
    models = tools(PARTS, table.colors, table.pitch)
    save(models, "Äppelbacken", Path(__file__).with_suffix(".obj"), Path("target/varvet-blender/farm"))
