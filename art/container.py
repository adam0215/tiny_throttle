#!/usr/bin/env python3
"""A corrugated 40-foot dry-freight box. Doors face local +X.

Only the shell receives the instance colour. Recesses, locking gear, rust
trails and corner castings retain their own responses across the yard.
"""
from pathlib import Path
from random import Random
import sys

from finish import Decals
from scenery import X, Y, Z, box, cylinder, export, mul, parts, proxy
from yard import fit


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


def insignia(side, folds):
    # A prow breaking the waves. A flat transfer would float above the
    # valleys at glancing angles, so clip each stroke to every fold.
    scale = 1. if side > 0 else 0.53
    start = 2.26 if side > 0 else -3.4
    # Endpoints give (horizontal offset, lower edge, upper edge).
    strokes = [
        (LABEL, (-0.81, -0.084, -0.059), (-0.096, -0.084, 0.636)),
        (LABEL, (0.008, -0.084, 0.526), (0.631, -0.084, 0.016)),
        (STRIPE, (-1.02, -0.18, -0.159), (0.89, -0.435, -0.159)),
        (LABEL, (-0.743, -0.389, -0.293), (0.517, -0.544, -0.509)),
    ]
    for (x0, h0), (x1, h1) in zip(folds, folds[1:]):
        for paint, a, b in strokes:
            left = start - side*scale*a[0]
            right = start - side*scale*b[0]
            low = max(x0, min(left, right))
            high = min(x1, max(left, right))
            if high - low < 0.006:
                continue

            def at(x, index):
                height = h0 + (h1-h0)*(x-x0)/(x1-x0)
                z = a[index] + (b[index]-a[index])*(x-left)/(right-left)
                return (x, side*(1.154+height), 1.414 + scale*z)

            path = (at(low, 1), at(low, 2), at(high, 2), at(high, 1))
            parts[paint].face(path[::side])


def serial(side, face):
    # Cargo.rs applies the individual yard number, even on the short boxes.
    # Fold the edge of the card over a dark backing, then rivet the ends.
    x = -side*4.912
    box(BLACK, (4.912, side*1.191, 1.95), (1.375, 0.012, 0.486))
    box(LABEL, (4.912, side*1.196, 1.952), (1.32, 0.019, 0.44))
    for edge in (-1, 1):
        face.stripe(STRIPE, x+edge*0.536, 1.952, 0.086, 0.419, depth=0.012)
        for z in (1.791, 2.113):
            face.stripe(BLACK, x+edge*0.614, z, 0.024, 0.024, depth=0.012)
            face.stripe(BLACK, x+edge*0.536, z, 0.097, 0.036, slant=0.025, depth=0.012)
    # The next inspection stamp sits on a separate aluminium tab. Its
    # short bars break up specular highlights without an alpha texture.
    box(EDGE, (4.912, side*1.196, 1.55), (0.64, 0.016, 0.221))
    for i, length in enumerate([0.232, 0.176, 0.109]):
        z = 1.617 - i*0.063
        face.stripe(BLACK, x-0.155, z, 0.2, 0.026, depth=0.01)
        face.stripe(BLACK, x+0.031+length*0.5, z, length, 0.029, depth=0.01)
    for shift in (-5.58, -1.42, 1.42, 5.58):
        face.stripe(LABEL, shift, 0.087, 0.214, 0.067, depth=0.0195)
        face.stripe(STRIPE, shift+0.156, 0.087, 0.096, 0.067, depth=0.0195)


def corrugation():
    folds = list(fold(-5.911, 5.911, 37, 0.051))
    for side in (-1, 1):
        # The folded side replaces vertical strips on top of a solid slab.
        back = None
        for x, depth in folds:
            y = side*(1.145 + depth)
            pair = [(x, y, 0.166), (x, y, 2.463)]
            if back:
                parts[SHELL].face((back[0], back[1], pair[1], pair[0])[::side])
            back = pair
        for z, h in [(0.081, 0.163), (2.513, 0.121)]:
            box(SHELL, (0, side*1.152, z), (11.796, 0.124, h))
        for x in [-5.996, 5.947]:
            box(SHELL, (x, side*1.146, 1.295), (0.172, 0.143, 2.255))
            end = 1 if x > 0 else -1
            for top in [-1, 1]:
                p = (end*5.996, side*1.136, 1.295+top*1.212)
                fit("casting", p, (EDGE, BLACK), (mul(X, end), mul(Y, side), mul(Z, top)))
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
        serial(side, face)
        insignia(side, folds)
        # Recessed inlet with a folded rain hood on the opposite end.
        box(BLACK, (-4.882, side*1.196, 2.237), (0.312, 0.014, 0.196))
        for k in range(4):
            z = 2.295-0.042*k
            box(SHELL, (-4.882, side*1.211, z), (0.33, 0.013, 0.027),
                (X, (0, 0.928, side*0.373), (0, -side*0.373, 0.928)))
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
        box(SHELL, (x, 0, 0.07), (0.171, 2.105, 0.14))
        box(SHELL, (x, 0, 2.518), (0.17, 2.105, 0.125))
    box(BLACK, (5.919, 0., 1.299), (0.042, 2.271, 2.391))
    for sign in (-1, 1):
        y = 0.556*sign
        box(SHELL, (5.95, y, 1.291), (0.058, 1.069, 2.276))
        for k in range(5):
            fit("pressing", (5.958, y, 0.431+0.432*k), (SHELL,), (Y, mul(Z, 1.255), X))
        for k in range(4):
            z = 0.262 + k*0.684
            box(EDGE, (6.012, 1.007*sign, z), (0.059, 0.201, 0.079))
            cylinder(EDGE, (6.035, 1.109*sign, z), Z, 0.042, 0.178, 8)
        for dy in [-0.276, 0.276]:
            latch = (6.049, y+dy, 1.288)
            cylinder(EDGE, latch, Z, 0.025, 2.378, 7)
            for z in [0.205, 0.662, 1.554, 2.341]:
                box(EDGE, (6.033, y+dy, z), (0.106, 0.087, 0.073))
            box(BLACK, (6.019, y+dy-0.189*sign, 0.841), (0.044, 0.112, 0.164))
            fit("latch", (6.087, y+dy, 0.854), (EDGE, STRIPE),
                ((0., -sign, -0.092), Z, X))
            box(EDGE, (6.077, y+dy-0.186*sign, 0.837), (0.031, 0.038, 0.138))
        face = Decals((6.028, y, 0), Y, Z)
        if sign > 0:
            face.stripe(BLACK, 0., 0.426, 0.465, 0.264)
            face.stencil(LABEL, (0., 0.426), "24t", 0.159, depth=0.014)
            face.stripe(LABEL, 0., 2.16, 0.432, 0.222)
            for j in range(11):
                face.stripe(BLACK, -0.173+0.034*j, 2.161, 0.024 if j%3 else 0.012,
                            0.166, depth=0.011)
        else:
            for i in range(4):
                face.stripe(LABEL, -0.143, 1.842-0.073*i, 0.134, 0.039)
                face.stripe(LABEL, 0.109, 1.842-0.073*i, 0.197-0.018*(i%3), 0.039)
            face.patch(STRIPE, ((-0.199, 1.286), (0., 1.087), (0.199, 1.286), (0., 1.485)))
            face.stripe(BLACK, 0., 1.319, 0.041, 0.132, depth=0.011)
            face.stripe(BLACK, 0., 1.2, 0.041, 0.045, depth=0.011)
        header = Decals((6.013, y, 2.52), Y, Z)
        for i in range(-2, 3):
            header.stripe(STRIPE, i*0.151, 0., 0.082, 0.094, slant=0.087)


if __name__ == "__main__":
    corrugation()
    doors()
    proxy((0., 0., 1.2955), (12.19, 2.438, 2.591))
    output = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("target/container.glb")
    export(output, PAINT, "Tiny Throttle dry freight container")
