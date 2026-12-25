#!/usr/bin/env python3
"""Ship cable on a stave-built drum with steel-rimmed flanges and chocks."""
from math import cos, sin, tau
from pathlib import Path
from random import Random
import sys

from finish import Decals
from scenery import X, Y, Z, add, bezier, export, mul, parts, plate, proxy, shell, tube
from yard import fit

CABLE = "Jacket@7"
BOARD = "Wood slats@17"
STAVE = "New pine@17"
BLACK = "Axle and joints@7"
RIM = "Hoops@19"
HUB = "Hub@5"
INK = "Roll markings@4"
PAINT = {
    CABLE: (49, 51, 52), BOARD: (155, 114, 81), STAVE: (199, 157, 107),
    BLACK: (40, 35, 29), RIM: (178, 57, 25), HUB: (157, 155, 139),
    INK: (242, 222, 171),
}
CENTER = (0., 0., 0.961)


def winding():
    # One helical jacket with a continuous pitch. Only the exposed half
    # of each turn needs a surface. The buried winding closes the grooves.
    shell(BLACK, CENTER, Y, [(-0.585, 0.568), (0.585, 0.568)], 20)
    before = None
    for j in range(12*20+1):
        angle = tau*j/20
        out = (cos(angle), 0., -sin(angle))
        p = add(CENTER, (0., -0.528+0.088*j/20, 0.), mul(out, 0.575))
        strip = []
        for i in range(-2, 3):
            alpha = i*tau/8
            n = add(mul(out, cos(alpha)), mul(Y, sin(alpha)))
            strip.append((add(p, mul(n, 0.044)), n))
        if before:
            for i in range(4):
                points, normals = zip(before[i], strip[i], strip[i+1], before[i+1])
                parts[CABLE].face(points, normals)
        before = strip
    tube(CABLE, bezier(
        (0.575, 0.528, 0.961, 0.044),
        ((0.638, 0.523, 0.549, 0.044), (0.558, -0.221, 0.411, 0.044),
         (0.269, -0.556, 0.303, 0.044), 11),
    ), 8)
    # Two webbing bands cinch the winding against the drum.
    for y in (-0.406, 0.389):
        shell(RIM, add(CENTER, (0., y, 0.)), Y, [(-0.031, 0.622), (0.031, 0.622)], 20)
    proxy(CENTER, (1.24, 1.24, 1.144), Y, True)


def stamp(face, side):
    # A roll arrow follows the direction in which the jacket tightens.
    # The two faces carry different inspection and load markings.
    def arc(radius, angle):
        return (radius*cos(angle), radius*sin(angle))

    for i in range(17):
        if i in (4, 12):
            continue
        a = 0.478+0.121*i
        b = a+0.121
        face.patch(INK, [arc(0.527, a), arc(0.622, a), arc(0.622, b), arc(0.527, b)])
    if side > 0:
        face.patch(INK, ((0.398, 0.205), (0.59, 0.034), (0.634, 0.318)))
        face.stripe(BLACK, 0., -0.519, 0.471, 0.251)
        face.stencil(INK, (0., -0.517), "2t", 0.16, depth=0.004)
        for x in (-0.181, 0.181):
            face.stripe(HUB, x, -0.519, 0.021, 0.022, depth=0.004)
    else:
        face.patch(INK, ((-0.64, 0.413), (-0.576, 0.135), (-0.351, 0.264)))
        face.stripe(INK, 0., -0.535, 0.46, 0.244)
        for i in range(8):
            face.stripe(BLACK, -0.175+i*0.049, -0.543, 0.031 if i%3 else 0.017,
                        0.144 if i%4 else 0.172, depth=0.004)
    rng = Random(432+side)
    for i in range(19):
        x, y = arc(rng.uniform(0.506, 0.624), rng.uniform(0.457, 2.52))
        face.wear(BOARD, rng, x, y, rng.uniform(0.012, 0.044),
                  rng.uniform(0.017, 0.099), depth=0.004, vertices=5)


def chock(sign, side):
    # The cut face touches the rolling ring on a tangent. Hold the wedge
    # down with an iron strap across the heel.
    profile = [(0.245, 0.), (0.763, 0.), (0.763, 0.224), (0.661, 0.224), (0.245, 0.011)]
    axes = (mul(X, sign), Z, mul(Y, -sign))
    plate(STAVE, (0., side*0.669, 0.), profile, 0.247, axes, bevel=0.004)
    face = Decals((0., side*0.797, 0.), mul(X, -side), Z)
    face.stripe(BLACK, -side*sign*0.704, 0.109, 0.061, 0.218)
    face.stripe(HUB, -side*sign*0.704, 0.116, 0.034, 0.039, depth=0.004)


def flange(side):
    axis = mul(Y, side)
    right = mul(X, -side)
    p = add(CENTER, mul(axis, 0.669))
    shell(BOARD, p, axis,
          [(-0.097, 0.), (-0.097, 0.937), (0.067, 0.937)], 32)
    shell(BLACK, p, axis, [(0.074, 0.89), (0.074, 0.)], 32)
    shell(RIM, p, axis, [(-0.101, 0.917), (-0.101, 0.949), (-0.085, 0.961),
                          (0.078, 0.961), (0.101, 0.941), (0.101, 0.883)], 32)
    fit("timber", add(p, mul(axis, 0.083)), (BOARD, STAVE), (right, Z, axis))
    fit("boss", add(p, mul(axis, 0.093)), (HUB, BLACK), (right, Z, axis))
    shell(BLACK, p, axis, [(0.1, 0.118), (0.1, 0.)], 20)
    stamp(Decals(add(p, mul(axis, 0.099)), right, Z), side)
    for j in range(6):
        a = tau*j/6
        for radius, lift in [(0.197, 0.116), (0.733, 0.092)]:
            stud = add(p, (radius*cos(a), side*lift, radius*sin(a)))
            shell(BLACK, stud, axis, [(0.006, 0.06), (0.006, 0.)], 8)
            shell(HUB, stud, axis, [(0., 0.037), (0.05, 0.037), (0.05, 0.)], 6)
    for sign in (-1, 1):
        chock(sign, side)
    proxy(p, (1.922, 1.922, 0.196), Y, True)


if __name__ == "__main__":
    winding()
    for side in (-1, 1):
        flange(side)
    output = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("target/reel.glb")
    export(output, PAINT, "Tiny Throttle timber cable reel")
