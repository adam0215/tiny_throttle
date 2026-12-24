#!/usr/bin/env python3
"""Köket. The kitchen garden, cut lilacs and fruit bowls, in millimetres."""
from math import cos, sin, tau, pi, sqrt
from random import Random
import sys

from kitchenware import (CLAY, GLASS, MINT, PESTO, RUST, SAND, STONEWARE, SWATCHES,
                         TEA, WALNUT, export, m, pin, pipe, round_contact, turn, wire)
from scenery import Z, ZERO, add, cross, frame, mul, parts, sub, unit

LIME = 'Veins@6'
IVY = 'Ivy@6'
ROSE = 'Mårbacka@6'
BLUSH = 'Rosewater@6'
CORAL = 'Coral@6'
VIOLET = 'Violet@6'
HEATHER = 'Heather@6'
MAUVE = 'Mauve@6'
LILAC = 'Lilac@6'
POLLEN = 'Pollen@6'
RUSSET = 'Russet apple@4'
RED = 'Red apple@4'
HONEY = 'Honey apple@4'
LEMON = 'Lemon@6'
CITRON = 'Citron@6'

SWATCHES.update({
    RUST: (209, 113, 72), CLAY: (228, 142, 98), MINT: (130, 173, 54),
    PESTO: (80, 129, 35), LIME: (172, 190, 79), IVY: (50, 93, 26),
    ROSE: (255, 154, 171), BLUSH: (255, 201, 202), CORAL: (242, 92, 120),
    VIOLET: (127, 69, 134), HEATHER: (184, 116, 179),
    MAUVE: (216, 159, 210), LILAC: (255, 208, 236),
    POLLEN: (255, 212, 130), RED: (189, 40, 25), HONEY: (221, 165, 65),
    RUSSET: (143, 41, 28), LEMON: (249, 198, 29), CITRON: (236, 164, 8),
})


def radial(angle):
    return cos(angle), sin(angle), 0


def thin(color, *vertices):
    # Both sides of a blade are visible, including from below the sill.
    face = list(map(m, vertices))
    parts[color].face(face)
    parts[color].face(face[::-1])


def leaf(p, direction, size, paint, heart=False):
    # Lilac blades have basal lobes. Lemon leaves narrow into the petiole.
    d = unit(direction)
    side = unit(cross(Z, d))
    normal = cross(d, side)
    sections = [(0, .015), (-.065, .18), (.13, .36), (.34, .395), (.57, .29),
                (.81, .14), (1, .003)] if heart else [
                    (0, .01), (.14, .12), (.42, .20), (.72, .15), (1, .004)]
    last = None
    for i, (f, width) in enumerate(sections):
        rise = .34*f - .61*f*f
        axis = add(p, mul(d, size*f), mul(normal, size*rise))
        def edge(sign):
            return add(axis, mul(side, sign*width*size), mul(normal, -(1+sign*f)*width*size*.34))
        row = edge(-1), (p if i == 1 and heart else axis), edge(1)
        if last:
            for j in range(2):
                thin(paint, last[j], row[j], row[j+1], last[j+1])
        last = row
    wire(LIME, p, add(p, mul(d, size*.39), mul(normal, .042*size)), .49, 4)


def flower(p, direction, size, color, petals, phase):
    # A cupped corolla, with a second, paler ring of tips in the cluster
    # provided by overlapping the next flower on the spiral.
    u, v, w = frame(direction)
    for i in range(petals):
        angle = phase + i*tau/petals
        along = add(mul(u, cos(angle)), mul(v, sin(angle)))
        side = cross(w, along)
        def at(x, y, z):
            return add(p, mul(along, size*x), mul(side, size*y), mul(w, size*z))
        thin(color, p, at(.58, -.41, .32), at(.95, -.25, .48),
             at(1, .16, .5), at(.66, .43, .32))
    eye = LILAC if petals == 4 else POLLEN
    center = add(p, mul(w, size*.125))
    tip = mul(u, size*.135)
    thin(eye, add(center, tip), add(center, mul(v, size*.155)), sub(center, tip),
         add(center, mul(v, -size*.155)))


def syren():
    # Cut stems cross below the water line inside a waisted blown-glass jar.
    turn(GLASS, ZERO, [(0, 0), (0, 52), (2, 60), (6, 65), (15, 67), (118, 67),
                       (130, 65), (146, 54), (152, 49), (161, 47), (178, 52),
                       (181, 54), (184, 54), (185, 51), (181, 49)], 48, smooth=True)
    turn(GLASS, ZERO, [(12, 0), (12, 61), (16, 63), (103, 63), (106, 62),
                       (104, 59), (104, 0)], 40)
    round_contact((0, 0, 69), 133, 138)
    round_contact((0, 0, 161), 101, 46)
    rng = Random(237)
    # A couple of new shoots stand above the flowers, still in leaf.
    for x, y, z in [(76, -71, 441), (-78, 42, 402)]:
        stem = x*.25, y*.25, 173
        top = x, y, z
        wire(MINT, (-x*.49, -y*.49, 17), stem, 2.8, 7)
        wire(PESTO, stem, top, 2.4, 7)
        for i in range(5):
            p = add(top, mul(sub(stem, top), i*.157))
            for sign in (-1, 1):
                d = add(mul(radial(i*2.39), sign), (0, 0, .6-.17*i))
                leaf(p, d, 54+6*i, MINT if i < 2 else PESTO, True)
    for i, (x, y, z, size) in enumerate([
            (-126, -21, 331, 107), (93, -96, 330, 123), (-62, 92, 337, 128),
            (-36, -106, 285, 114), (138, 12, 277, 111), (92, 93, 311, 100),
            (18, 19, 389, 122), (-108, 48, 263, 95)]):
        p = x, y, z
        root = (-.34*x, -.34*y, rng.uniform(11, 31))
        neck = (.218*x, .218*y, 172)
        start = add(mul(neck, .65), mul(p, .35))
        pipe(MINT if i % 2 else PESTO, (*root, 2.8),
             ((*neck, 2.7), (*neck, 2.6), (*start, 2.3), 5),
             ((*start, 2.3), (*p, 2.1), (*p, 2), 3), n=6)
        # Alternate pairs of heart-shaped leaves and a terminal panicle.
        for j in range(4):
            t = (j+1) * .19
            branch = add(neck, mul(sub(p, neck), t))
            for sign in (-1, 1):
                d = add(mul(unit((x, y, 0)), .6),
                        mul(radial(i*2.4+j*1.77), sign), (0, 0, rng.uniform(-.45, .49)))
                petiole = add(branch, mul(d, 18))
                wire(MINT, branch, petiole, 1.1, 5)
                leaf(petiole, d, rng.uniform(58, 89), rng.choice([MINT, PESTO, IVY, PESTO]), True)
        u, v, w = frame((x, y, (z-206)*.67))
        turn(VIOLET, p, [(0, 3), (.13*size, 24), (.37*size, 25), (.82*size, 15),
                         (size, 1)], 10, smooth=True, axis=w)
        for j in range(66):
            f = j/66
            a = j*2.4 + rng.uniform(-.22, .22)
            along = add(mul(u, cos(a)), mul(v, sin(a)))
            width = (26 + 6*sin(pi*f) - 25*f**2)*rng.uniform(.82, 1.16)
            bud = add(p, mul(w, size*f), mul(along, width))
            color = rng.choice([HEATHER, MAUVE, MAUVE, LILAC, LILAC if i % 2 else VIOLET])
            flower(bud, add(along, mul(w, f+.1)), rng.uniform(8.5, 12.5), color, 4, a)
    # The loose outer leaves yield to the prop guards. The woody centre
    # above the mouth of the jar remains solid.
    round_contact((0, 0, 238), 103, 110)


def round_leaf(p, a, slope, radius, paint):
    # A pelargonium's blades cup around the petiole. The dark horseshoe
    # marking follows the scalloped outline across the top of each leaf.
    d = radial(a)
    u = cross(Z, d)
    v = unit(add(d, mul(Z, slope)))
    normal = cross(v, u)
    last = None
    for i in range(25):
        phi = (i/24-.5)*5.35
        ray = add(mul(u, sin(phi)), mul(v, cos(phi)))
        r = radius*(1 + .21*cos(phi) + .075*cos(7*phi) + .03*cos(13*phi))
        def point(f):
            h = (.44*f - .75*f*f + .06*cos(7*phi)*f) * radius
            return add(p, mul(ray, r*f), mul(normal, h))
        row = point(.57), point(.71), point(1.)
        if last:
            thin(paint, p, last[0], row[0])
            thin(IVY, last[0], last[1], row[1], row[0])
            thin(paint, last[1], last[2], row[2], row[1])
        last = row


def pelargon():
    turn(CLAY, ZERO, [(0, 0), (0, 68), (2, 72), (19, 82), (22, 81), (22, 76),
                      (8, 67), (6, 60), (6, 0)], 36)
    turn(RUST, ZERO, [(6, 48), (9, 54), (10, 58), (98, 76), (102, 80),
                      (104, 86), (131, 87), (134, 83), (134, 77), (116, 74)], 36)
    turn(CLAY, ZERO, [(100, 79), (102, 85), (104, 85), (106, 86)], 36)
    pin(TEA, (0, 0, 119), 75, 5, n=36)
    round_contact((0, 0, 68), 146, 133)
    rng = Random(21)
    for i in range(29):
        a = i*2.4
        reach = 33 + 3.2*i
        z = 267 - i*3.47 + rng.uniform(-22, 16)
        tip = add(mul(radial(a), reach), (0, 0, z))
        root = add(mul(radial(a+.12), 21), (0, 0, 119))
        elbow = add(mul(radial(a-.26), .51*reach), (0, 0, z+13))
        pipe(PESTO, (*root, 3), ((*elbow, 2.8), (*elbow, 2), (*tip, 1.8), 6), n=5)
        round_leaf(tip, a, rng.uniform(.12, 1.1)-i*.029,
                   rng.uniform(34, 49), MINT if i < 13 and i % 2 == 0 else PESTO)
    # Upright flower trusses, small asymmetrical umbels of five-petal florets.
    for x, y, z, radius in [(-74, -41, 318, 35), (70, -5, 352, 41),
                            (-27, 55, 295, 33), (36, -88, 271, 28)]:
        p = x, y, z
        u, v, w = frame((x, y, 150))
        pipe(MINT, (0, 0, 118, 3),
             ((x*.35, y*.7, 188, 3), (x, y, z-47, 2.4), (*p, 1.8), 7), n=6)
        turn(CORAL, p, [(-15, 11), (-8, radius*.77), (12, radius*.7), (22, 0)], 10, axis=w)
        for j in range(23):
            a = 2.4*j
            height = 1 - j/17
            d = add(mul(w, height), mul(add(mul(u, cos(a)), mul(v, sin(a))), sqrt(1-height**2)))
            bud = add(p, mul(d, radius*rng.uniform(.72, 1.)))
            color = rng.choice([BLUSH, ROSE, ROSE, BLUSH if j < 15 else CORAL])
            flower(bud, d, rng.uniform(13, 17), color, 5, a)


def bowl(radius, high):
    # A hand-thrown stoneware bowl. Scatter iron speckles on the outer
    # wall only, and leave the foot and top bead unglazed.
    contour = [(0, .39), (.055, .39), (.11, .43), (.16, .55), (.23, .66),
               (.34, .78), (.49, .88), (.74, .96), (.965, 1.)]
    turn(STONEWARE, ZERO, [(z*high, r*radius) for z, r in contour] + [
        (high, radius-1), (high, radius-6), (high-3, radius-8),
        (.76*high, .9*radius), (.54*high, .80*radius), (.39*high, .70*radius),
        (.27*high, .52*radius), (.22*high, .4*radius), (.22*high, 0)], 48, smooth=True)
    pin(SAND, (0, 0, 3), radius*.405, 6, n=48)
    turn(SAND, ZERO, [(high-4, radius), (high-2, radius+1), (high, radius),
                      (high+.5, radius-4), (high-1, radius-7)], 48)
    rng = Random(107)
    for _ in range(255):
        j = rng.randrange(3, len(contour)-1)
        z, r = contour[j]
        z1, r1 = contour[j+1]
        t = rng.random()
        n = radial(tau*rng.random())
        p = add(mul(n, (r+(r1-r)*t)*radius+.42), mul(Z, (z+(z1-z)*t)*high))
        along = mul(cross(Z, n), rng.uniform(.46, 1.26))
        up = mul(unit(add(mul(n, (r1-r)*radius), mul(Z, (z1-z)*high))), rng.uniform(.45, 1.1))
        parts[SAND].face([m(q) for q in (sub(p, along), sub(p, up), add(p, along), add(p, up))])
    round_contact((0, 0, high*.24), radius*1.52, high*.48)
    round_contact((0, 0, high*.74), radius*1.92, high*.52)


def citroner():
    bowl(141, 92)
    # Tangential lemons around a centre fruit support the top layer.
    for i, (x, y, z, direction) in enumerate([
            (0, 0, 53, (1, .2, .28)), (-71, 2, 73, (.1, 1, .43)),
            (-18, 74, 77, (1, .13, -.2)), (63, 49, 74, (.31, -.72, .6)),
            (66, -41, 71, (.35, .9, .18)), (-18, -74, 78, (1, .06, -.24)),
            (-26, 22, 126, (.6, .9, .08)), (35, -20, 127, (.5, .82, -.21))]):
        p = x, y, z
        axis = unit(direction)
        turn(LEMON if i % 3 else CITRON, p,
             [(-47, 0), (-45, 5), (-40, 8), (-35, 18), (-26, 26),
              (-14, 31), (1, 33), (17, 30), (29, 24), (37, 14), (39, 5), (38, 0)],
             24, smooth=True, axis=axis)
        pin(PESTO, add(p, mul(axis, 40)), 4.7, 4, axis, 8)
    for i, (base, d) in enumerate([((-61, 32, 99), (-1, -.02, .87)),
                                   ((-54, 41, 105), (-.4, .62, 1.5)),
                                   ((18, 36, 112), (.25, .6, .55)),
                                   ((42, 3, 104), (.9, .18, .66)),
                                   ((-51, -38, 115), (-.84, -.32, .3))]):
        leaf(base, d, 81, MINT if i % 2 else PESTO)
    round_contact((0, 0, 120), 148, 57)


def applen():
    bowl(127, 55)
    # The shoulders curl back into a dimple around the stem.
    for x, y, z, color, axis in [(-41, -38, 53, RUSSET, (-.34, .13, 1)),
                                 (43, -30, 52, HONEY, (.27, -.19, 1)),
                                 (-5, 37, 51, RED, (.08, .27, 1))]:
        p = x, y, z
        turn(color, p, [(-26, 0), (-31, 10), (-32, 18), (-26, 25), (-17, 31),
                        (-5, 36), (8, 39), (16, 38), (25, 34), (31, 27),
                        (33, 18), (32, 12), (28, 8), (24, 4), (24, 0)],
             28, smooth=True, axis=axis)
        stem = add(p, mul(axis, 23))
        tip = add(p, mul(axis, 42), (5, 1, 0))
        wire(WALNUT, stem, tip, 1.5, 7)
        round_contact(p, 73, 58, axis)
        if color == RED:
            leaf(tip, (.7, .8, -.3), 49, MINT)


if __name__ == '__main__':
    model = sys.argv[1]
    {'pelargon': pelargon, 'syren': syren, 'citroner': citroner, 'applen': applen}[model]()
    export(model)
