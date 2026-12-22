#!/usr/bin/env python3
"""A reeved bridge-crane hook block. Local origin on the hook's seat axis.

Two independent sheaves run on a common bearing. Match the four rope
centres in Varvet to the groove exits at x=±0.15, y=±0.5, z=1.555 m.
"""
from math import cos, sin, pi, tau
from pathlib import Path
from random import Random
import sys

from finish import Decals
from scenery import (
    X, Y, Z, add, beam, bezier, box, cylinder, export, loft, mul, plate,
    proxy, rod, shell, tube,
)

SAFETY = "Safety yellow@4"
LIP = "Faded edge@4"
BEARING = "Spindle@5"
ROPE = "Cable@10"
CAST = "Gunmetal@10"
GREASE = "Grease@7"
CHIP = "Cut through@19"
VERMILION = "Lock paint@4"
IVORY = "Transfer@4"
PAINT = {
    SAFETY: (254, 184, 46),
    LIP: (255, 195, 89),
    BEARING: (218, 210, 183),
    ROPE: (126, 128, 132),
    CAST: (91, 94, 93),
    GREASE: (34, 33, 38),
    CHIP: (157, 73, 36),
    VERMILION: (197, 50, 23),
    IVORY: (234, 224, 199),
}


def hook():
    # Forge tapers into the point. The near-elliptical cross section is
    # broader under the load than on the neck and narrows at the bill.
    curve = bezier(
        (0, 0, 0.854, 0.094),
        ((0, 0, 0.61, 0.101), (0, 0.192, 0.66, 0.128), (0, 0.226, 0.388, 0.136), 10),
        ((0, 0.252, 0.063, 0.132), (0, -0.084, 0.033, 0.136), (0, -0.185, 0.239, 0.087), 13),
        ((0, -0.227, 0.319, 0.067), (0, -0.191, 0.4, 0.046), (0, -0.256, 0.469, 0.023), 7),
    )
    tube(CAST, curve, 18, aspect=1.21)
    # Greased swivel, retaining nut, dust seal and safety catch.
    shell(CAST, (0, 0, 0.8), Z, [
        (-0.134, 0.095), (-0.134, 0.166), (-0.119, 0.181), (-0.055, 0.181),
        (-0.043, 0.155), (0., 0.155), (0., 0.196), (0.05, 0.196), (0.05, 0.),
    ], 24)
    cylinder(BEARING, (0, 0, 0.767), Z, 0.166, 0.019, 24)
    cylinder(GREASE, (0, 0, 0.788), Z, 0.163, 0.014, 24)
    cylinder(VERMILION, (0, 0, 0.705), Z, 0.183, 0.025, 24)
    beam(BEARING, (0, 0.002, 0.633), (0, -0.222, 0.433), 0.035, 0.073)
    for sign in (-1, 1):
        p = (sign*0.075, 0.023, 0.639)
        beam(BEARING, p, (sign*0.026, -0.178, 0.461), 0.023, 0.047)
        cylinder(BEARING, p, X, 0.051, 0.079, 16)
        cylinder(GREASE, (sign*0.116, p[1], p[2]), X, 0.031, 0.012, 6)
    for y, z, width, length in [
        (0.034, 0.817, 0.31, 0.415), (0.18, 0.434, 0.277, 0.373),
        (0., 0.144, 0.476, 0.28), (-0.192, 0.353, 0.124, 0.196),
    ]:
        proxy((0, y, z), (0.202, width, length))


def pulley(x):
    center = (x, 0, 1.555)
    shell(CAST, center, X, [
        (-0.126, 0.116), (-0.126, 0.213), (-0.092, 0.236), (-0.056, 0.247),
        (-0.046, 0.401), (-0.086, 0.475), (-0.086, 0.52), (-0.07, 0.536),
        (-0.049, 0.536), (-0.022, 0.484), (0., 0.475), (0.022, 0.484),
        (0.049, 0.536), (0.07, 0.536), (0.086, 0.52), (0.086, 0.475),
        (0.046, 0.401), (0.056, 0.247), (0.092, 0.236), (0.126, 0.213),
        (0.126, 0.116),
    ], 40)
    for sign in (-1, 1):
        shell(BEARING, center, mul(X, sign),
              [(0.064, 0.5365), (0.071, 0.5365), (0.0875, 0.521)], 40)
    rope = [(x, 0.5*cos(phi), 1.555-0.5*sin(phi), 0.025)
            for phi in (pi*j/30 for j in range(31))]
    tube(ROPE, rope, 9)
    proxy(center, (1.072, 1.072, 0.213), X, True)


def bolt(p, axis, radius, enamel=False):
    cylinder(CAST, p, axis, radius*1.35, radius*0.437, 12)
    cylinder(SAFETY if enamel else BEARING, add(p, mul(axis, radius*0.4)),
             axis, radius, radius*0.822, 6)


def cheek(sign):
    outward = mul(X, sign)
    horizontal = mul(Y, sign)
    axes = (horizontal, Z, outward)
    # Rounded elbow of each side plate leaves the sheave grooves visible.
    outline = [(-0.232, 0.862), (0.232, 0.862), (0.291, 0.889),
               (0.604, 1.328), (0.624, 1.639), (0.521, 1.89),
               (0.4, 2.013), (0.314, 2.045)]
    outline += [(-y, z) for y, z in outline[2:][::-1]]
    plate(SAFETY, (0.3*sign, 0, 0), outline, 0.081, axes,
          bevel=0.012, edge=CHIP, lip=LIP)
    center = (0.34*sign, 0, 1.555)
    # Recessed boss, machined lips, oil-seal ring and keeper.
    shell(CHIP, center, outward, [(0., 0.29), (0.019, 0.289), (0.034, 0.261)], 32)
    shell(CAST, center, outward,
          [(0., 0.258), (0.054, 0.258), (0.075, 0.221), (0.075, 0.094)], 32)
    shell(BEARING, center, outward, [(0.074, 0.174), (0.084, 0.165), (0.084, 0.115)], 32)
    cylinder(GREASE, add(center, mul(outward, 0.078)), X, 0.119, 0.019, 32)
    cylinder(ROPE, add(center, mul(outward, 0.084)), X, 0.104, 0.043, 24)
    cylinder(BEARING, add(center, mul(outward, 0.104)), X, 0.044, 0.032, 6)
    cylinder(VERMILION, add(center, mul(outward, 0.121)), X, 0.031, 0.009, 12)
    for i in range(8):
        theta = tau*i/8 + 0.18
        bolt((0.416*sign, 0.201*cos(theta), 1.555 + 0.201*sin(theta)), outward, 0.023)
    for u, z in [(0.51, 1.39), (0.419, 1.834), (0.326, 1.144), (0.193, 0.944)]:
        for y in [-u, u]:
            bolt((sign*0.343, y, z), outward, 0.036, z < 1.2)
    # Recessed black SWL board fastened to each cheek.
    loft(GREASE, (0.351*sign, 0, 1.063),
         [(-0.011, 0.244, 0.103, 0), (0.011, 0.244, 0.103, 0)], 0.019, axes)
    board = Decals((0.366*sign, 0, 1.063), horizontal, Z)
    board.stencil(IVORY, (0., 0.), "10t", 0.149)
    decals = Decals((0.344*sign, 0, 0), horizontal, Z)
    rng = Random(231 + sign)
    for i in range(-2, 3):
        decals.stripe(GREASE, i*0.155, 1.952, 0.073, 0.107, slant=0.078)
    for u in [-0.53, 0.53]:
        decals.stripe(IVORY, u, 1.575, 0.096, 0.077)
        decals.stripe(VERMILION, u, 1.651, 0.096, 0.074)
    for i in range(76):
        y = rng.choice((-1, 1)) * rng.uniform(0.309, 0.563)
        z = rng.uniform(1.335, 1.732)
        if i < 21:
            y, z = rng.uniform(-0.29, 0.29), rng.uniform(1.865, 2.013)
        elif i < 43:
            y, z = rng.uniform(-0.329, 0.329), rng.uniform(1.18, 1.257)
        decals.wear(rng.choice((CHIP, CHIP, CAST, LIP)), rng,
                    y, z, rng.uniform(0.006, 0.077), rng.uniform(0.007, 0.021),
                    angle=rng.uniform(-1.5, 1.5), depth=0.003, vertices=6)
    # Upper and lower saddle pins bridge the cheek plates outside the rope.
    for y in [-0.282, 0.282]:
        bolt((sign*0.343, y, 1.825), outward, 0.024)
    proxy((sign*0.306, 0, 1.422), (0.093, 0.849, 1.044))


if __name__ == "__main__":
    hook()
    cylinder(CAST, (0, 0, 1.555), X, 0.196, 0.727, 22)
    loft(SAFETY, (0, 0, 0.922),
         [(-0.105, 0.283, 0.165, 0), (-0.047, 0.283, 0.254, 0),
          (0.037, 0.283, 0.254, 0), (0.081, 0.283, 0.204, 0)], 0.034)
    for sign in (-1, 1):
        pulley(sign * 0.15)
        cheek(sign)
        rod(BEARING, (-0.265, sign*0.183, 0.949), (0.265, sign*0.183, 0.949), 0.049)
        # Top rope guards sit clear of both tangencies.
        box(SAFETY, (0, sign*0.231, 2.058), (0.647, 0.086, 0.055))
    output = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("target/hoist.glb")
    export(output, PAINT, "Tiny Throttle 10-tonne hook block")
