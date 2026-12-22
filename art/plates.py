#!/usr/bin/env python3
"""Ship plate stock, including the cut blanks and chalk marks for frame 214."""
from math import cos, sin
from pathlib import Path
from random import Random
import sys

from finish import Decals
from scenery import Z, add, box, export, mul, oriented, plate, proxy

BLUE = "Mill scale@19"
GREY = "Primer@4"
RAW = "Bare cut@10"
RED = "Shop primer@19"
RUST = "Oxidised@19"
HEAT = "Heat affected@10"
PINE = "Packers@17"
OAK = "Cribbing@17"
CHALK = "Soapstone@4"
BAND = "Binding@3"
PAINT = {
    BLUE: (77, 95, 106), GREY: (120, 134, 139), RAW: (155, 151, 137),
    RED: (147, 74, 49), RUST: (132, 75, 43), HEAT: (55, 60, 63),
    PINE: (166, 121, 85), OAK: (115, 82, 59), CHALK: (219, 217, 183),
    BAND: (47, 49, 45),
}
rng = Random(107)


def axes(yaw):
    return ((cos(yaw), sin(yaw), 0), (-sin(yaw), cos(yaw), 0), Z)


def dunnage(z, depth, width, x_locations):
    for x in x_locations:
        w = rng.uniform(0.167, 0.254)
        half = width/2 + rng.uniform(-0.141, 0.18)
        origin = (x, rng.uniform(-0.103, 0.123), z + depth/2)
        u, v, n = axes(rng.uniform(-0.08, 0.075))
        outline = [(-w/2, -half+0.052), (-w/3, -half),
                   (w/2, -half+0.018), (w/2, half-0.017),
                   (w*0.4, half), (-w/2, half-0.029)]
        plate(rng.choice((OAK, PINE)), origin, outline, depth, (u, v, n),
              bevel=0.009, lip=PINE)
        # Axes of the proxy follow the full length of this bearer.
        proxy(origin, (w, depth, 2*half), v)
        for side in (-1, 1):
            face = Decals(add(origin, mul(v, side*(half+0.009))),
                          mul(u, -side), n)
            face.wear(BAND, rng, -0.02, 0, 0.043, depth*0.7,
                      angle=rng.uniform(-0.31, 0.31), vertices=5)
            if rng.random() < 0.47:
                face.stripe(RED, 0.04, 0, 0.025, depth*0.82)
    return z + depth


def marks(face, x, y, detail):
    for i in range(13 if detail else 4):
        # Exposed cut edges show rolling scars and oxide bleeds.
        u = rng.uniform(-0.75*x, 0.75*x)
        v = (y - rng.uniform(0.035, 0.167)) * rng.choice((-1, 1))
        face.wear(rng.choice((HEAT, RUST, BLUE)), rng, u, v, rng.uniform(0.106, 0.75),
                  rng.uniform(0.017, 0.082), vertices=7)
    if not detail:
        return
    for _ in range(23):
        u, v = rng.uniform(-0.59*x, 0.75*x), rng.uniform(-0.67*y, 0.55*y)
        face.wear(rng.choice((HEAT, RUST, RAW)), rng, u, v, rng.uniform(0.06, 0.81),
                  rng.uniform(0.018, 0.102), vertices=8, depth=0.001,
                  angle=rng.uniform(-0.75, 0.75))
    # Chalk stations, scribed datum and a pair of alignment marks.
    face.stencil(CHALK, (-x*0.69, -y*0.63), "214", 0.268, depth=0.008)
    face.stripe(CHALK, -x*0.69, -y*0.63-0.177, 0.707, 0.017, depth=0.008)
    for u in [-1.22, 1.68]:
        face.stripe(CHALK, u, 0, 0.016, y*1.94, slant=0.095, depth=0.007)
        face.stripe(CHALK, u, -y*0.57, 0.21, 0.018, depth=0.007)


def pack(z, length, width, offset, yaw, gauges, finish, *, bound=False, cut=False):
    """Individual plate gauges are in millimetres. Keep stack heights cumulative."""
    base = z
    for j, gauge in enumerate(gauges):
        t = gauge / 1000
        top = j == len(gauges)-1
        half = length/2 + rng.uniform(-0.073, 0.031)
        span = width/2 + rng.uniform(-0.038, 0.044)
        origin = (offset[0]+rng.uniform(-0.062, 0.081),
                  offset[1]+rng.uniform(-0.058, 0.021), z+t/2)
        u, v, n = axes(yaw + rng.uniform(-0.0085, 0.0085))
        h, d = half, span
        if cut and top:
            # Splayed bow-panel blank, waiting to be rolled.
            outline = [(-h, -0.55*d), (-0.89*h, -d), (0.694*h, -d), (h, -0.073*d),
                       (h, 0.44*d), (0.86*h, d), (-0.61*h, d), (-h, 0.46*d)]
        else:
            c = rng.uniform(0.013, 0.073)
            outline = [(-h+c, -d), (h-0.072, -d), (h, -d+0.072),
                       (h, d-c), (h-c, d), (-h, d)]
        edge = rng.choice((RUST, HEAT, BLUE, RUST))
        plate(finish if top else rng.choice((BLUE, GREY, BLUE, HEAT)),
              origin, outline, t, (u, v, n), bevel=min(0.009, t*0.3),
              edge=edge, lip=RAW if j % 3 == 0 else HEAT)
        if top:
            marks(Decals(add(origin, mul(Z, t/2+0.008)), u, v),
                  h * (0.8 if cut else 1), d * (0.88 if cut else 1), cut)
        for side in (-1, 1):
            face = Decals(add(origin, mul(u, side*(h+0.008))), mul(v, side), n)
            limit = 0.21 if cut and top else 0.44
            for _ in range(2):
                face.wear(RUST if edge != RUST else RAW, rng,
                          rng.uniform(-limit*d, limit*d), 0., 0.54, t*0.69, vertices=6)
        z += t
    # Straight contact faces preserve the gaps between bundles at either end.
    proxy((*offset, (base+z)/2), (z-base, width, length), axes(yaw)[0])
    if bound:
        for x in (-2.23, 1.76):
            center = (*offset, (base+z)/2)
            ax = axes(yaw)
            for side in (-1, 1):
                p = add(center, oriented(ax, (x, side*(width/2+0.074), 0)))
                box(BAND, p, (0.061, 0.013, z-base+0.032), ax)
                buckle = add(p, mul(ax[1], side*0.017))
                box(RAW, buckle, (0.079, 0.029, 0.07), ax)
                p = add(center, oriented(ax, (x, 0, side*((z-base)/2+0.012))))
                box(BAND, p, (0.061, width+0.155, 0.011), ax)
    return z


def stock():
    z = dunnage(0, 0.219, 3.68, [-3.02, -0.93, 1.42, 3.25])
    z = pack(z, 8.32, 3.447, (0, 0), 0., [42, 42, 42, 35, 35], GREY, bound=True)
    z = dunnage(z+0.018, 0.133, 3.47, [-2.845, -0.675, 1.148, 3.08])
    z = pack(z, 7.916, 3.251, (-0.168, 0.119), 0.013, [30, 30, 30, 30, 30], RED)
    z = dunnage(z, 0.14, 3.164, [-2.93, -0.415, 2.571])
    z = pack(z, 7.42, 2.974, (0.217, -0.088), -0.044, [49, 49, 49], BLUE)
    z = dunnage(z, 0.096, 2.927, [-2.51, -0.114, 2.1])
    pack(z, 6.896, 2.732, (-0.449, -0.029), -0.113, [31, 31, 31], GREY, cut=True)


if __name__ == "__main__":
    stock()
    output = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("target/plates.glb")
    export(output, PAINT, "Tiny Throttle hull plate stock")
