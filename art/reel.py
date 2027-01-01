#!/usr/bin/env python3
"""Ship cable on a stave-built drum with steel-rimmed flanges and chocks."""
from math import cos, sin, sqrt, tau
from pathlib import Path
from random import Random
import sys

from finish import Decals
from scenery import X, Y, Z, add, beam, bezier, box, cylinder, export, mul, proxy, shell, tube

CABLE = "Jacket@7"
BOARD = "Wood slats@17"
STAVE = "New pine@17"
BLACK = "Axle and joints@7"
RIM = "Hoops@19"
HUB = "Hub@10"
TAG = "Delivery note@4"
PAINT = {
    CABLE: (49, 51, 52), BOARD: (145, 105, 78), STAVE: (177, 139, 94),
    BLACK: (49, 42, 38), RIM: (84, 87, 85), HUB: (141, 147, 146),
    TAG: (218, 198, 155),
}
CENTER = (0., 0., 0.961)


def winding():
    cylinder(BLACK, CENTER, Y, 0.561, 1.174, 24)
    profile = []
    for j in range(13):
        t = -0.573 + j*0.088
        profile.extend([(t, 0.568), (t+0.009, 0.604), (t+0.043, 0.617), (t+0.075, 0.604)])
    profile.append((0.572, 0.568))
    shell(CABLE, CENTER, Y, profile, 20, smooth=True)
    tube(CABLE, bezier(
        (0.569, 0.51, 1.022, 0.043),
        ((0.71, 0.3, 0.63, 0.043), (0.652, -0.167, 0.418, 0.043),
         (0.379, -0.44, 0.423, 0.043), 9),
    ), 8)
    proxy(CENTER, (1.24, 1.24, 1.144), Y, True)


def flange(side):
    rng = Random(495+side)
    axis = mul(Y, side)
    p = add(CENTER, mul(axis, 0.669))
    shell(BOARD, p, axis,
          [(-0.097, 0.), (-0.097, 0.937), (0.084, 0.937), (0.091, 0.883), (0.091, 0.)], 32)
    shell(RIM, p, axis, [(-0.101, 0.917), (-0.101, 0.949), (-0.085, 0.961),
                          (0.078, 0.961), (0.101, 0.941), (0.101, 0.883)], 32)
    face = Decals(add(p, mul(axis, 0.099)), mul(X, -side), Z)
    for k in range(-5, 6):
        x = k*0.164
        z = sqrt(0.879**2 - x*x)
        face.stripe(BLACK, x, 0., 0.009, 2*z)
        if k in (-4, -2, 1, 3):
            a = sqrt(0.873**2 - (x+0.155)**2)
            face.patch(STAVE, [(x+0.005, -z), (x+0.157, -a), (x+0.157, a), (x+0.005, z)])
    # Battered end grain, bruises left by a fork, flush nails.
    for k in range(-5,5):
        x = (k+.5)*.164
        z = sqrt(.855**2-x*x)
        for end in (-1,1):
            face.wear(BLACK,rng,x,end*z,.024,.026,depth=.009,vertices=5)
        for _ in range(5):
            dx = rng.uniform(-.064,.064)
            face.wear(STAVE if k not in (-4,-2,1,3) else BOARD,rng,x+dx,
                      rng.uniform(-z*.88,z*.88),rng.uniform(.009,.051),
                      rng.uniform(.033,.227),depth=.005,vertices=6)
    face.stencil(BLACK, (0., 0.644), "07", 0.183, depth=0.005)
    if side < 0:
        # A delivery tally hangs slightly off square on two staples.
        a = -.097
        note = Decals(face.point(-.046,-.513,.014),(cos(a),0,sin(a)),(-sin(a),0,cos(a)))
        note.stripe(TAG,0,0,.379,.186)
        note.stripe(BLACK,0,.052,.341,.019,depth=.004)
        note.stencil(BLACK,(-.085,-.016),"420",.069,depth=.005)
        for j in range(13):
            note.stripe(BLACK,.023+j*.011,-.021,rng.uniform(.003,.008),.062,depth=.005)
        for dx in (-.166,.164):
            note.stripe(HUB,dx,.069,.021,.009,depth=.008)
    shell(HUB, p, axis, [(0.081, 0.277), (0.114, 0.277), (0.139, 0.231),
                          (0.139, 0.108), (0.105, 0.104)], 24)
    cylinder(BLACK, add(p, mul(axis, 0.107)), Y, 0.108, 0.014)
    for j in range(6):
        a = tau*j/6
        for radius, lift in [(0.188, 0.147), (0.709, 0.104)]:
            center = add(p, (radius*cos(a), side*lift, radius*sin(a)))
            if radius > .5:
                cylinder(RIM,center,Y,.053,.019,9)
            cylinder(HUB if radius > 0.5 else RIM, center, Y, 0.036, 0.038, 6)
    for sign in (-1, 1):
        a = (0.397*sign, side*0.661, 0.048)
        b = (0.615*sign, side*0.661, 0.179)
        box(STAVE, (b[0], b[1], 0.087), (0.257, 0.246, 0.174))
        proxy((b[0],b[1],.087),(.257,.246,.174))
        box(RIM,(b[0],b[1],.092),(.041,.252,.183))
        cylinder(HUB,(b[0],b[1],.186),Z,.018,.009,6)
        beam(BOARD, a, b, 0.076, 0.244)
    proxy(p, (1.922, 1.922, 0.196), Y, True)


if __name__ == "__main__":
    winding()
    for side in (-1, 1):
        flange(side)
    output = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("target/reel.glb")
    export(output, PAINT, "Tiny Throttle timber cable reel")
