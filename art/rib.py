#!/usr/bin/env python3
"""A rolled and drilled 13 m half-frame for the open hull in the graving dock.

The four lofting marks are the turn of the bilge, first and second stringers
and the sheer. A feed distance along the curve controls lightening cuts,
welds and the doubler plates that carry the temporary upper cross-brace.
"""
from bisect import bisect_right
from math import cos, sin, pi
from pathlib import Path
from random import Random
import sys

from finish import Decals
from scenery import (
    X, Y, Z, add, bezier, cross, cylinder, export, length, mul, parts,
    plate, proxy, sub, tube, unit,
)

OXIDE = "Red lead@19"
BACK = "Inner flange@19"
SCAR = "Hot edge@10"
WEB = "Sweep-blasted web@19"
IRON = "Cut edge@10"
BURN = "Weld heat@19"
LIP = "Top coat@4"
CHALK = "Soapstone@4"
PAINT = {
    OXIDE: (173, 74, 43), BACK: (123, 61, 43), SCAR: (153, 138, 108),
    WEB: (152, 72, 48), IRON: (49, 48, 47), BURN: (91, 51, 35),
    LIP: (236, 154, 72), CHALK: (218, 204, 174),
}
RNG = Random(749)

# Coordinates in the mould loft, before narrowing the frames at the ends.
CURVE = tuple(bezier(
    (0, 5.981, 2.52),
    ((0, 7.041, 2.809), (0, 8.035, 3.43), (0, 8.651, 4.36), 12),
    ((0, 9.519, 5.661), (0, 9.991, 6.787), (0, 10.253, 8.35), 16),
    ((0, 10.572, 10.232), (0, 10.649, 13.214), (0, 10.68, 15.46), 15),
))
DIST = [0.]
for a, b in zip(CURVE, CURVE[1:]):
    DIST.append(DIST[-1] + length(sub(a, b)))
FULL = DIST[-1]


def at(d):
    i = max(0, min(len(CURVE)-2, bisect_right(DIST, d)-1))
    s = (d-DIST[i]) / (DIST[i+1]-DIST[i])
    p = add(mul(CURVE[i], 1-s), mul(CURVE[i+1], s))
    a = unit(sub(CURVE[i+1], CURVE[max(0, i-1)]))
    b = unit(sub(CURVE[min(len(CURVE)-1, i+2)], CURVE[i]))
    tangent = unit(add(mul(a, 1-s), mul(b, s)))
    return p, tangent, cross(X, tangent)


def section(d, shape):
    p, _, n = at(d)
    return [add(p, mul(X, x), mul(n, r)) for x, r in shape]


def sweep(mat, rings, edges=None):
    """Extrude a profile along the rolling direction, including changing cuts."""
    for a, b in zip(rings, rings[1:]):
        for i in range(len(a)):
            surface = edges[i] if edges else mat
            parts[surface].face((a[i-1], b[i-1], b[i], a[i]))
    parts[mat].face(rings[0])
    parts[mat].face(rings[-1][::-1])


def web():
    # Keep full web depth at the keel, hard points and cap. Each rounded
    # cut goes all the way through and has real dark, machined inner walls.
    start = 0.
    cuts = [(1.33, 1.33), (4.38, 1.25), (6.19, 1.54),
            (8.64, 1.32), (10.56, 1.69), (12.31, 1.32)]

    def solid(a, b):
        outline = [(-.041, -.354), (.041, -.354), (.041, .354), (-.041, .354)]
        sweep(WEB, [section(d, outline) for d in [a, *(u for u in DIST if a < u < b), b]])

    for mid, extent in cuts:
        lo, hi = mid-extent/2, mid+extent/2
        solid(start, lo)
        start = hi
        arc = [(0.221 * (1.-cos(i*pi/10)), 0.194*sin(i*pi/10)) for i in range(6)]
        opening = [(lo+d, r) for d, r in arc] + [(hi-d, r) for d, r in reversed(arc)]
        for sign in (-1, 1):
            rows = []
            for d, r in opening:
                bottom, top = sorted((sign*r, sign*.354))
                rows.append(section(d, [(-.041,bottom), (.041,bottom), (.041,top), (-.041,top)]))
            sweep(WEB, rows, [WEB, IRON, WEB, IRON])
    solid(start, FULL)


def flanges():
    # A shallow radius on both sides catches low sun. The free edge runs
    # continuously around the turn of the bilge rather than meeting at mitres.
    for sign, width in ((1, .251), (-1, .229)):
        a, b = sorted((.342*sign, .414*sign))
        section_xy = [(-width+.018,a), (width-.018,a), (width,a+.018),
                      (width,b-.018), (width-.018,b), (-width+.018,b),
                      (-width,b-.018), (-width,a+.018)]
        layers = [SCAR, OXIDE, SCAR, BACK, SCAR, OXIDE, SCAR, BACK]
        sweep(IRON, [section(d, section_xy) for d in DIST], layers)
        for side in (-1, 1):
            bead = [(*section(d, [(side*.049, sign*.344)])[0], .022) for d in DIST[::2]]
            tube(BURN, bead, 5)
    # Tack marks and cut-throughs live on the inside where pilots can see them.
    for j in range(22):
        d = RNG.uniform(.43, FULL-.55)
        p, tangent, n = at(d)
        mark = Decals(add(p, mul(n,.430)), X, tangent)
        side = -1 if j % 3 else 1
        mark.wear(BURN, RNG, side*.188, 0, .108, RNG.uniform(.168,.61), vertices=7)
    for d in [2.91, 7.57, FULL-.84]:
        p, tangent, n = at(d)
        mark = Decals(add(p,mul(n,.431)), X, tangent)
        mark.stripe(CHALK, 0, .255, .397, .026)
        mark.stencil(CHALK, (0,0), "12", .248)


def brackets():
    # Cross-beam cleats are deliberately different from the bilge shoes.
    for i, d in enumerate([.19, DIST[12], DIST[28], FULL-.379]):
        p, tangent, n = at(d)
        half = .335 if i != 3 else .405
        corners = [(-.31,-half+.094),(-.215,-half),(.224,-half),(.31,-half+.08),
                   (.31,half-.1),(.24,half),(-.22,half),(-.31,half-.137)]
        for sign in (-1, 1):
            outward = mul(X, sign)
            axis = (tangent, mul(n,sign), outward)
            plate(BACK, add(p,mul(outward,.074)), corners, .077, axis,
                  bevel=.019, edge=IRON, lip=SCAR)
            for x in (-.188,.188):
                for h in (-.149,.149):
                    tip = add(p,mul(outward,.141),mul(tangent,x),mul(n,h))
                    cylinder(SCAR, tip, outward, .058, .081, 6)
        for direction in (-1,1):
            width = .188 if i != 3 else .305
            patch = Decals(add(p, mul(n,.431)), X, tangent)
            patch.stripe(LIP, 0., direction*width, .489, .032)

    # Economical oriented contact patches follow the curved outer profile.
    for a, b in [(0,4),(4,8),(8,12),(12,17),(17,22),(22,28),(28,35),(35,43)]:
        delta = sub(CURVE[b],CURVE[a])
        proxy(mul(add(CURVE[a],CURVE[b]),.5), (.485,.824,length(delta)+.041),delta)


if __name__ == "__main__":
    web()
    flanges()
    brackets()
    vertices = [v for part in parts.values() for v in part.vertices]
    print("Source centre xyz", [(min(c)+max(c))/2*s for c,s in zip(zip(*vertices), (1,1,-1))])
    dest = Path(sys.argv[1]) if len(sys.argv)>1 else Path("target/rib.glb")
    export(dest, PAINT, "Tiny Throttle hull frame 12")
