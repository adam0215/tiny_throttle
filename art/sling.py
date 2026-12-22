#!/usr/bin/env python3
"""Two-leg lifting chain. Its master link hangs in the forged hook seat."""
from math import cos, sin, pi
from pathlib import Path
import sys

from scenery import X, Y, Z, add, beam, bezier, cylinder, export, mul, proxy, tube

LINK = "Heat-treated chain@10"
RED = "Signal enamel@4"
ORANGE = "Safety catch@0"
SHACKLE = "Sling hook@3"
PAINT = {
    LINK: (104, 109, 111), RED: (212, 64, 32),
    ORANGE: (252, 162, 46), SHACKLE: (144, 146, 132),
}


def link(mat, center, heading, radius, length, gauge, steps=6):
    profile = []
    for side in (-1, 1):
        for j in range(steps+1):
            t = pi*j/steps
            p = add(center, mul(heading, radius*side*cos(t)),
                    mul(Z, side*(length + radius*sin(t))))
            profile.append((*p, gauge))
    tube(mat, profile, 7, closed=True)


def leg(side):
    axis = (0.734*side, 0.679, 0)
    across = (-axis[1], axis[0], 0)
    x, y = 0.076*side, 0.014*side
    length = 6 if side == 1 else 8
    for i in range(length):
        angle = pi/2 * (i+1) + 0.24*side*i
        center = (x, y, -0.119 - i*0.115)
        link(RED if i == 0 else LINK, center, (cos(angle), sin(angle), 0), 0.046, 0.03, 0.018)
    p = (x, y, -0.119 - length*0.115)
    link(ORANGE, p, axis, 0.049, 0.023, 0.021)
    cylinder(SHACKLE, add(p, mul(Z, -0.061)), across, 0.031, 0.117, 8)
    def point(dx, z, width):
        return (*add(p, mul(axis, dx), mul(Z, z)), width)

    curve = bezier(
        point(0., -0.079, 0.036),
        (point(0., -0.143, 0.039), point(0.082, -0.139, 0.042),
         point(0.08, -0.222, 0.047), 5),
        (point(0.068, -0.32, 0.049), point(-0.104, -0.326, 0.037),
         point(-0.076, -0.167, 0.013), 8),
    )
    tube(RED, curve, 9)
    beam(SHACKLE, point(0, -0.119, 0)[:3], point(-0.069, -0.186, 0)[:3], 0.021)
    lowest = p[2]-0.31
    proxy((x, y, lowest/2), (0.105, 0.105, -lowest), Z, True)


if __name__ == "__main__":
    link(RED, (0, 0., 0.153), X, 0.166, 0.053, 0.034, 12)
    proxy((0, 0, 0.153), (0.362, 0.065, 0.474))
    for side in (-1, 1):
        leg(side)
    output = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("target/sling.glb")
    export(output, PAINT, "Tiny Throttle two-leg lifting chain")
