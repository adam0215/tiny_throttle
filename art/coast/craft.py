"""Fittings formed in Blender for the three moored boats at Skäret."""
from math import cos, sin, tau, pi
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from blender_forms import bridge, face, loft, pipe, plate, tools, turn
from blender_mesh import save


X, Y, Z = (1., 0., 0.), (0., 1., 0.), (0., 0., 1.)
ZERO = (0., 0., 0.)


def tyre(mesh):
    # Used van tyre hung by the bead. The two tread shoulders have
    # staggered lugs. The openings run all the way through the carcass.
    half = [(0.081, 0.249), (0.105, 0.26), (0.116, 0.311), (0.118, 0.377),
            (0.108, 0.439), (0.08, 0.483)]
    profile = [(-z, r) for z, r in half] + list(reversed(half))
    turn(mesh, ZERO, Z, profile + [profile[0]], 20, 0, False)
    for i in range(20):
        def band(z, start, end):
            a = tau*(i+start)/20
            b = tau*(i+end)/20
            return [(r*cos(t), r*sin(t), z) for r, t in [
                (0.469, a), (0.492, a), (0.492, b), (0.469, b)]]
        loft(mesh, [band(-0.078, 0.054, 0.733), band(-0.004, 0.229, 0.91),
                    band(0.078, 0.019, 0.685)], 0)


def pilot(mesh):
    # A shaped back wraps under the shoulders. The two wings and the
    # ribbed leather insert share a continuous contour at the seat pan.
    levels = [(0., -0.183, 0.216, 0.192), (0.026, -0.222, 0.246, 0.258),
              (0.091, -0.222, 0.269, 0.249), (0.124, -0.214, 0.243, 0.212)]
    loft(mesh, [[(x*cos(tau*i/16), y*sin(tau*i/16), z) if i < 5 or i > 11
                 else (-rear*cos(tau*i/16), y*sin(tau*i/16), z)
                 for i in range(16)] for z, rear, x, y in levels], lambda i: int(i < 2))
    stations = [(0.061, -0.181, 0.187), (0.16, -0.209, 0.235), (0.387, -0.241, 0.238),
                (0.482, -0.253, 0.219), (0.512, -0.261, 0.183)]
    path = [(0.073, 0.), (0.088, 0.61), (0.129, 0.861), (0.121, 0.97),
            (0.078, 1.), (0.009, 0.847), (-0.042, 0.52), (-0.051, 0.)]
    path += [(x, -y) for x, y in path[-2:0:-1]]
    loft(mesh, [[(x+dx, width*dy, z) for dx, dy in path] for z, x, width in stations])
    for sign in (-1, 1):
        pipe(mesh, [(x+0.12, sign*w*0.888, z) for z, x, w in stations], 0.008, 5, 2)
        pipe(mesh, [(-0.139, sign*0.184, 0.041), (-0.092, sign*0.246, 0.197),
                    (-0.039, sign*0.252, 0.221), (0.119, sign*0.252, 0.221)], 0.014, 6, 3)
        xy = [(-0.097, -0.027), (0.144, -0.027), (0.161, -0.011),
              (0.161, 0.011), (0.144, 0.027), (-0.097, 0.027)]
        plate(mesh, [(x, sign*0.252+y) for x, y in xy], 0.214, 0.253, 1, bevel=0.009)
    for j in range(3):
        z = 0.201+0.071*j
        x = -0.125-0.01*j
        pipe(mesh, [(x+0.011, -0.129, z), (x, 0., z-0.008), (x+0.011, 0.129, z)],
             0.008, 5, 1, False)


def plotter(mesh):
    # A raked chart display faces aft, including the shadow box framing
    # its glass. Extending the top of the bezel shades the navigation keys.
    def profile(x, w, h):
        radius = 0.029
        path = []
        for side, (sy, sz) in enumerate(((1, 1), (-1, 1), (-1, -1), (1, -1))):
            for step in (0., 0.5, 1.):
                a = pi*(side+step)/2
                y, z = (w-radius)*sy+radius*cos(a), (h-radius)*sz+radius*sin(a)
                path.append((x+0.157*z, y, z))
        return path
    layers = [(0.064, 0.15, 0.081), (0.044, 0.207, 0.132), (0.024, 0.217, 0.143),
              (-0.047, 0.217, 0.143), (-0.059, 0.209, 0.135), (-0.059, 0.195, 0.122),
              (-0.051, 0.19, 0.116)]
    loft(mesh, [profile(*s) for s in reversed(layers)], lambda j: (2, 1, 4, 0, 0, 1, 0, 0)[j])
    hood = [(0., -0.216), (0.02, -0.192), (0.02, 0.193), (-0.02, 0.219),
            (-0.144, 0.217), (-0.157, 0.176), (-0.157, -0.179), (-0.131, -0.216)]
    plate(mesh, hood, 0.131, 0.148, 0, bevel=0.005)
    for sign in (-1, 1):
        for i in range(3):
            x = -0.024+i*0.017
            pipe(mesh, [(x, sign*0.217, 0.027), (x+0.009, sign*0.217, 0.081)],
                 0.0045, 4, 1, False)
        turn(mesh, (0., sign*0.215, -0.031), (0., sign, 0.),
             [(0., 0.038), (0.022, 0.034), (0.023, 0.018), (0.035, 0.013)], 8, 3)
        pipe(mesh, [(0., sign*0.225, -0.031), (0.028, sign*0.223, -0.162),
                    (0.042, sign*0.206, -0.184), (0.044, 0., -0.184)], 0.017, 5, 0)
    turn(mesh, (0.044, 0., -0.219), Z,
         [(0., 0.102), (0.015, 0.091), (0.021, 0.058), (0.044, 0.041)], 10, 3)


def oar(mesh):
    # Oiled ash shaft, hand grip, stitched leather, laminated spoon blade
    # and end strip. A lenticular section sheds the water on recovery.
    turn(mesh, ZERO, X, [(0., 0.016), (0.014, 0.018), (0.129, 0.019), (0.168, 0.026),
                         (0.555, 0.031), (1.35, 0.024), (1.941, 0.029)], 10, 0)
    turn(mesh, ZERO, X, [(0.548, 0.033), (0.559, 0.046), (0.585, 0.046),
                         (0.595, 0.036), (0.791, 0.035), (0.803, 0.031)], 10,
         lambda i: 2 if i in (1, 2, 3, 5) else 1)
    panels = [(1.818, 0.026, 0.024, 0.), (1.947, 0.044, 0.021, 0.),
              (2.031, 0.081, 0.019, -0.005), (2.224, 0.101, 0.018, -0.018),
              (2.568, 0.105, 0.015, -0.029), (2.612, 0.098, 0.014, -0.031),
              (2.635, 0.083, 0.009, -0.031)]
    contour = [(1., 0.), (0.87, 0.53), (0.207, 0.87), (0., 1.15), (-0.207, 0.87),
               (-0.87, 0.53), (-1., 0.), (-0.82, -0.58), (0., -0.96), (0.82, -0.58)]
    loft(mesh, [[(x, y*w, z+r*h+0.009*y*y) for y, r in contour] for x, w, h, z in panels],
         lambda i: 2 if i >= 6 else 1)


def locker(mesh):
    # Teak locker lid and wrap-around coaming. Long axis forward,
    # upholstered backrest against the outboard (+Y) edge.
    outline = [(-0.93, -0.181), (0.917, -0.181), (0.943, -0.154),
               (0.943, 0.14), (0.911, 0.174), (-0.923, 0.174), (-0.944, 0.122), (-0.944, -0.144)]
    plate(mesh, outline, 0., 0.199, 0, bevel=0.026)
    plate(mesh, outline, 0.201, 0.232, 1, bevel=0.011)
    for j in range(4):
        y = 0.081*j-0.121
        plate(mesh, [(-0.918, y-0.036), (0.913, y-0.036),
                     (0.913, y+0.036), (-0.918, y+0.036)], 0.228, 0.251, 2, bevel=0.005)
    for x in (-0.774, 0.73):
        plate(mesh, [(x-0.059, 0.11), (x+0.059, 0.11), (x+0.059, 0.184), (x-0.059, 0.184)],
              0.248, 0.264, 3, bevel=0.005)
        turn(mesh, (x, 0.176, 0.257), X, [(-0.059, 0.016), (0.059, 0.016)], 6, 3)
    turn(mesh, (0., -0.181, 0.119), (0, -1, 0),
         [(0., 0.068), (0.017, 0.068), (0.02, 0.049), (0.011, 0.04)], 12, 3)
    pipe(mesh, [(-0.816, 0.232, 0.148), (-0.738, 0.238, 0.366), (0.83, 0.244, 0.366),
                (0.847, 0.246, 0.118)], 0.031, 7, 3)
    loft(mesh, [[(x, 0.213+0.066*cos(tau*i/10), 0.364+height*sin(tau*i/10))
                 for i in range(10)] for x, height in [(-0.863, 0.066), (-0.794, 0.104),
                 (0.807, 0.104), (0.881, 0.051)]], 4)


def boom(mesh):
    # The sail is down. Cloth sags between the reef points and gathers
    # under the cover straps, with a folded seam along the underside.
    wraps = 7
    columns = []
    for i in range(4*wraps+1):
        x = 4.322*i/(4*wraps)
        r = 0.158 + 0.057*x/4.322
        tie = i%4 == 2
        angle = tau*i/4
        z = 0.014*sin(i*1.3)-0.011*cos(angle)
        column = []
        for j in range(12):
            t = j*tau/12
            wrinkle = 0.013*sin(i*2.39+3*t)+0.011*sin(i*0.7+4*t)
            radius = (r-0.013) if tie else r+wrinkle
            column.append(mesh.verts.new((x, cos(t)*radius, z+sin(t)*radius*0.906)))
        if columns:
            for j in range(12):
                slot = 1 if j == 10 else 0
                face(mesh, (columns[-1][j-1], columns[-1][j], column[j], column[j-1]), slot)
        columns.append(column)
        if tie:
            turn(mesh, (x, 0., z), X, [(-0.03, r+0.012), (0.03, r+0.012)], 12, 2, False)
            plate(mesh, [(x-0.048, -0.031), (x+0.048, -0.031), (x+0.048, 0.031), (x-0.048, 0.031)],
                  z+r*0.892, z+r+0.028, 3, bevel=0.009)
    face(mesh, columns[0][::-1], 1)
    face(mesh, columns[-1], 1)


def capstan(mesh):
    # A cast, self-tailing sheet winch with a separate feed jaw.
    turn(mesh, ZERO, Z, [(0., 0.113), (0.024, 0.117), (0.037, 0.106),
                         (0.056, 0.081), (0.129, 0.074), (0.149, 0.094), (0.166, 0.093),
                         (0.17, 0.075), (0.187, 0.082), (0.2, 0.082), (0.208, 0.064)],
         12, lambda i: 1 if i in (0, 1, 7, 8, 11) else 0)
    turn(mesh, (0., 0., 0.21), Z, [(0., 0.037), (0.012, 0.034)], 8, 1)
    pipe(mesh, [(0.082, -0.011, 0.143), (0.123, 0., 0.168), (0.131, 0.048, 0.203),
                (0.086, 0.076, 0.203)], 0.013, 6, 0)
    pipe(mesh, [((0.082+0.018*max(0., 1.-i/5))*cos(i*tau/10),
                 (0.082+0.018*max(0., 1.-i/5))*sin(i*tau/10), 0.056+i*0.0024)
                for i in range(31)], 0.011, 5, 2)


if __name__ == "__main__":
    palette = [("Enamel", (0.17, 0.224, 0.273)), ("Trim", (0.029, 0.032, 0.044)),
               ("Rope", (0.624, 0.486, 0.38)), ("Alloy", (0.504, 0.511, 0.519)),
               ("Canvas", (0.018, 0.06, 0.139))]
    build = tools([tyre, pilot, oar, locker, boom, capstan, plotter], palette, 4.7)
    save(build, "Skäret", Path(__file__).with_suffix(".obj"), Path("target/varvet-blender/coast"))
