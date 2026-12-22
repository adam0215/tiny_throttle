#!/usr/bin/env python3
"""A corrugated 40-foot dry-freight box. Doors face local +X.

Only the shell receives the instance colour. Recesses, locking gear, rust
trails and corner castings retain their own responses across the yard.
"""
from pathlib import Path
from random import Random
import sys

from finish import Decals
from scenery import X, Y, Z, add, beam, box, cylinder, export, mul, parts, proxy, rod


SHELL = "Marine paint@19"
EDGE = "Casting@10"
BLACK = "Gasket@7"
RUST = "Rust trails@4"
LABEL = "Weight card@4"
STRIPE = "Amber@0"
PAINT = {
    SHELL: (165, 69, 37), EDGE: (134, 133, 119), BLACK: (41, 46, 49),
    RUST: (108, 57, 34), LABEL: (215, 210, 184), STRIPE: (254, 185, 71),
}
rng = Random(8807)


def fold(start, end, count, rise):
    pitch = (end - start)/count
    for i in range(count):
        for u, depth in [(0, 0), (0.32, 0), (0.441, rise), (0.88, rise)]:
            yield start + pitch*(i+u), depth
    yield end, 0


def corrugation():
    for side in (-1, 1):
        # The folded side replaces vertical strips on top of a solid slab.
        back = None
        for x, depth in fold(-5.911, 5.911, 37, 0.051):
            y = side*(1.145 + depth)
            pair = [(x, y, 0.166), (x, y, 2.463)]
            if back:
                parts[SHELL].face((back[0], back[1], pair[1], pair[0])[::side])
            back = pair
        for z, h in [(0.081, 0.163), (2.513, 0.121)]:
            box(SHELL, (0, side*1.155, z), (11.85, 0.124, h))
        for x in [-5.996, 5.947]:
            box(SHELL, (x, side*1.146, 1.295), (0.172, 0.143, 2.539))
            for z in [0.087, 2.504]:
                p = (5.996 if x > 0 else x, side*1.131, z)
                box(EDGE, p, (0.198, 0.176, 0.174))
                end = Decals((p[0], side*1.222, z), mul(X, -side), Z)
                end.stripe(BLACK, 0, 0, 0.101, 0.059)
                socket = Decals((p[0], p[1], 2.593 if z > 1. else -0.003),
                                X, Y if z > 1. else mul(Y, -1))
                socket.stripe(BLACK, 0, 0, 0.1, 0.064)
            box(STRIPE, (x, side*1.219, 2.196), (0.078, 0.009, 0.223))
        face = Decals((0, side*1.204, 0), mul(X, -side), Z)
        # Abrasion starts on the proud folds below the bottom rail.
        for j in range(37):
            if rng.random() < 0.48:
                continue
            x = -side*(-5.911+(j+0.66)*11.822/37)
            face.wear(RUST, rng, x, 0.23, rng.uniform(0.06, 0.145),
                      rng.uniform(0.08, 0.24), vertices=5)
            if j % 3 == 1:
                face.wear(RUST, rng, x, 2.298, 0.067, 0.34, vertices=7)
        x = -side*4.912
        box(LABEL, (4.912, side*1.199, 1.952), (1.32, 0.013, 0.44))
        face.stencil(BLACK, (x, 1.955), "42", 0.282, depth=0.013)
        for k in range(3):
            face.stripe(LABEL, x+0.14, 1.65-k*0.095, 0.874-0.158*k, 0.043)
    box(BLACK, (0., 0., 0.136), (11.972, 2.327, 0.061))
    box(SHELL, (0., 0., 2.484), (11.914, 2.324, 0.057))
    back = None
    for x, height in fold(-5.92, 5.92, 25, 0.047):
        pair = [(x, y, 2.512+height) for y in [-1.104, 1.104]]
        if back:
            parts[SHELL].face((back[0], pair[0], pair[1], back[1]))
        back = pair
    back = None
    for y, depth in fold(-1.121, 1.121, 7, 0.078):
        pair = [(-5.986-depth, y, z) for z in (0.114, 2.489)]
        if back:
            parts[SHELL].face((back[0], back[1], pair[1], pair[0]))
        back = pair


def doors():
    for x in (-5.987, 5.916):
        box(SHELL, (x, 0, 0.07), (0.171, 2.325, 0.14))
        box(SHELL, (x, 0, 2.518), (0.17, 2.316, 0.125))
    box(BLACK, (5.919, 0., 1.299), (0.042, 2.271, 2.391))
    for sign in (-1, 1):
        y = 0.556*sign
        box(SHELL, (5.95, y, 1.291), (0.058, 1.069, 2.276))
        for k in range(6):
            z = 0.315 + 0.382*k
            box(SHELL, (5.995, y, z), (0.037, 0.973, 0.214))
        for k in range(4):
            z = 0.262 + k*0.684
            box(EDGE, (6.012, 1.007*sign, z), (0.059, 0.201, 0.079))
            cylinder(EDGE, (6.035, 1.109*sign, z), Z, 0.042, 0.178, 8)
        for dy in [-0.276, 0.276]:
            latch = (6.049, y+dy, 1.288)
            cylinder(EDGE, latch, Z, 0.025, 2.378, 7)
            for z in [0.205, 0.662, 1.554, 2.341]:
                box(EDGE, (6.033, y+dy, z), (0.106, 0.087, 0.073))
            p = (6.064, y+dy, 0.814)
            rod(EDGE, p, add(p, (0.012, -0.29*sign, -0.052)), 0.017, 6)
        face = Decals((6.028, y, 0), Y, Z)
        if sign > 0:
            face.stripe(BLACK, 0., 0.511, 0.429, 0.344)
            face.stencil(LABEL, (0., 0.508), "20", 0.175, depth=0.014)
        else:
            for i in range(5):
                face.stripe(LABEL, 0., 1.956-0.091*i, 0.341-0.051*(i%3), 0.036)
            face.patch(STRIPE, ((-0.164,1.271), (0.,1.107), (0.164,1.271), (0.,1.435)))


if __name__ == "__main__":
    corrugation()
    doors()
    proxy((0., 0., 1.2955), (12.19, 2.438, 2.591))
    output = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("target/container.glb")
    export(output, PAINT, "Tiny Throttle dry freight container")
