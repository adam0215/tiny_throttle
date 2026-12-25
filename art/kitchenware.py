#!/usr/bin/env python3
"""Köket. Turned ware, appliances and small joinery drawn in millimetres.

Front is -Y. Serve each group as one palette item, with an independent
contact for each solid and a separate finish for glazing.
"""
from math import cos, sin, pi, tau
from pathlib import Path
from random import Random
import sys

from blender_mesh import place, read
from finish import Decals
import scenery as mesh
from scenery import X, Y, Z, add, sub, mul, unit, length, cross, frame, oriented

FRONT = X, Z, (0, -1, 0)
ALMOND = 'Porcelain@4'
GOLD = 'Brass@5'
COBALT = 'Cobalt glaze@4'
SAGE = 'Glazed sage@4'
OCHRE = 'Ochre enamel@4'
STEEL = 'Brushed stainless@5'
BLACK = 'Bakelite@0'
INK = 'Charcoal glaze@4'
OAK = 'Beech@17'
WALNUT = 'Oiled walnut@17'
GLASS = 'Clear glass@29'
TEA = 'Tea@4'
RUST = 'Terracotta@6'
CLAY = 'Unglazed clay@6'
PAPRIKA = 'Paprika@4'
WINE = 'Oxblood@4'
PESTO = 'Basil@6'
MINT = 'New leaves@6'
FLAX = 'Flax@6'
INDIGO = 'Indigo@6'
FLAME = 'Flame@16'
STONEWARE = 'Speckled stoneware@6'
SAND = 'Raw clay@6'
WAX = 'Wax@6'
CREMA = 'Crema@4'
GROUNDS = 'Spent grounds@6'

SWATCHES = {
    ALMOND: (244, 237, 215), GOLD: (235, 182, 98), COBALT: (39, 72, 118),
    SAGE: (136, 166, 152), OCHRE: (224, 138, 50), STEEL: (201, 202, 193),
    BLACK: (34, 36, 36), INK: (52, 60, 63), OAK: (208, 164, 112),
    WALNUT: (123, 75, 43), GLASS: (183, 199, 193), TEA: (71, 37, 19),
    RUST: (177, 82, 50), CLAY: (220, 136, 92), PAPRIKA: (183, 54, 35),
    WINE: (115, 31, 26), PESTO: (56, 106, 34), MINT: (109, 151, 59),
    FLAX: (239, 230, 207), INDIGO: (67, 87, 107), FLAME: (255, 169, 60),
    SAND: (160, 111, 73), STONEWARE: (229, 210, 178), WAX: (250, 243, 220),
    CREMA: (189, 117, 61), GROUNDS: (56, 32, 18),
}


def m(p):
    return mul(p, .001)


APPLIANCES = read(Path(__file__).with_name("home") / "appliances.obj")


def fitting(name, p, finishes, axes=None):
    place(APPLIANCES[name], m(p), finishes, axes, smooth=0.68)


def turn(paint, p, profile, n=32, *, smooth=False, axis=Z):
    mesh.shell(paint, m(p), axis, [m(pair) for pair in profile], n, smooth)


def pin(paint, p, radius, depth, axis=Z, n=24):
    mesh.cylinder(paint, m(p), axis, radius * .001, depth * .001, n)


def wire(paint, a, b, radius, n=10):
    mesh.rod(paint, m(a), m(b), radius * .001, n)


def pipe(paint, start, *spans, n=10, aspect=1.):
    mesh.tube(paint, map(m, mesh.bezier(start, *spans)), n, aspect=aspect)


def rounded(paint, p, size, r, bevel=0., axes=(X, Y, Z)):
    w, d, h = size
    points = []
    for side, (x, y) in enumerate(((1, 1), (-1, 1), (-1, -1), (1, -1))):
        for j in range(6):
            a = (side + j / 5) * pi / 2
            points.append(m(((w/2-r)*x + r*cos(a), (d/2-r)*y + r*sin(a))))
    mesh.plate(paint, m(p), points, h * .001, axes, bevel=bevel * .001)


def block(paint, p, size, axes=(X, Y, Z)):
    mesh.box(paint, m(p), m(size), axes)


def contact(p, size, axis=Z, cylinder=False):
    mesh.proxy(m(p), m(size), axis, cylinder)


def round_contact(p, diameter, height, axis=Z):
    contact(p, (diameter, diameter, height), axis, True)


def socket(x, y, z):
    # Recessed single socket, rim, plug and moulded cable strain relief.
    rounded(ALMOND, (x, y-5, z), (81, 81, 10), 8, 2, FRONT)
    for offset, r, depth, color in [(11, 26, 4, ALMOND), (13, 21, 2, INK),
                                     (26, 18, 27, ALMOND), (41, 12, 4, ALMOND)]:
        pin(color, (x, y-offset, z), r, depth, Y)
    for i in range(5):
        pin(BLACK, (x, y-44-2*i, z), 6-.35*i, 1.7, Y, 12)


def bryggare():
    # The aluminium boiler sits alongside a glass pot. The feed pipe rises
    # inside the reservoir, then turns into the perforated shower bar.
    tower, pot = (-95, 0, 0), (56, 0, 0)
    rounded(BLACK, (-22, 0, 10), (275, 136, 20), 27, 3)
    rounded(INK, (-22, 0, 20), (269, 131, 7), 26, 1.7)
    for x in (-123, 77):
        for y in (-47, 47):
            pin(BLACK, (x, y, 2), 10, 4)
    rounded(OCHRE, (-95, 0, 125), (121, 142, 212), 34, 3)
    rounded(BLACK, (-95, 0, 231), (124, 145, 8), 35, 1.5)
    rounded(STEEL, (-95, 0, 235), (122, 143, 3), 34, 1)
    # Two rocker switches, an inset foil badge and narrow stamped ribs.
    rounded(BLACK, (-95, -71, 44), (66, 39, 5), 6, 1, FRONT)
    for x in (-109, -82):
        rounded(INK, (x, -74, 44), (21, 29, 6), 3, 1, FRONT)
        rounded(PAPRIKA if x < -90 else BLACK, (x, -78, 44), (17, 24, 6), 2, 1, FRONT)
        block(ALMOND, (x, -81.2, 51), (2, .5, 5))
        pin(ALMOND, (x, -81, 37), 2, 1, Y, 10)
        pin(INK, (x, -81.7, 37), 1.2, .5, Y, 10)
    rounded(STEEL, (-95, -71.5, 193), (46, 16, 2), 3, .5, FRONT)
    badge = Decals(m((-95, -73.3, 193)), X, Z)
    badge.patch(BLACK, [(-0.005, -0.003), (-0.003, -0.005), (0.004, -0.004),
                        (0.007, 0.001), (0.001, 0.), (-0.002, -0.003)])
    badge.patch(BLACK, [(-0.007, -0.001), (-0.004, 0.004), (0.001, 0.005),
                        (0.006, 0.003), (0., 0.002), (-0.003, -0.001)][::-1])
    for sign in (-1, 1):
        badge.stripe(INK, 0.014*sign, 0., 0.009, 0.0018)
        block(INK, (-95+38*sign, -71., 125.), (1.42, 0.9, 185))
    for sign in (-1, 1):
        for j in range(8):
            block(BLACK, (-95+60.6*sign, -25+7*j, 30), (1.2, 3, 12))
    # Clear lid and tank with graduated half-cup marks on the face.
    mesh.loft(GLASS, m(tower), [m(k) for k in [(235, 58, 69, 0), (342, 61, 72, 0)]],
              .031, caps=False)
    rounded(BLACK, (-95, 0, 347), (128, 150, 11), 33, 2)
    rounded(INK, (-95, 0, 353), (62, 16, 6), 6, 1.5)
    pin(STEEL, (-78, 1, 295), 7, 125, n=18)
    pin(INK, (-78, 1, 239), 13, 7)
    for i in range(1, 11):
        z = 237 + i * 9.5
        w = 17 if i % 2 == 0 else 8
        block(BLACK, (-114+w/2, -69.6-.266*i, z), (w, 1.1, 1.35))
    gauge = Decals(m((-123, -70.5, 237)), X, (0., -0.028, 1.))
    for k in (2, 4, 10):
        gauge.stencil(BLACK, (0., k*0.0095), str(k), 0.008)
    rounded(STEEL, (-9, 0, 357), (151, 25, 6), 8, 1)
    rounded(STEEL, (62, 0, 355), (36, 77, 7), 10, 1)
    for i in range(9):
        pin(BLACK, (62, -30+i*7.5, 351), 1.4, 1.5, n=8)
    # Ceramic hotplate and partly filled glass carafe with an indented neck.
    turn(BLACK, pot, [(0, 0), (0, 73), (3, 81), (24, 81), (31, 76), (31, 0)], 40)
    pin(STEEL, (56, 0, 32), 71, 3, n=40)
    pin(INK, (56, 0, 33), 66, 3, n=40)
    turn(GLASS, pot, [(34, 49), (36, 60), (43, 69), (52, 72), (72, 75),
                      (109, 72), (142, 63), (156, 55), (164, 52), (180, 51)], 48, smooth=True)
    turn(TEA, pot, [(35, 0), (35, 50), (39, 60), (47, 67), (62, 71), (92, 71),
                    (94, 70), (92, 68), (92, 0)], 44)
    pin(STEEL, (56, 0, 155), 57, 7, n=40)
    turn(BLACK, pot, [(158, 53), (160, 56), (178, 56), (181, 60),
                      (184, 60), (187, 39), (185, 0)], 40)
    pipe(BLACK, (100, 0, 169, 10), ((156, 0, 169, 11), (174, 0, 160, 13), (171, 0, 131, 12), 9),
         ((166, 0, 68, 11), (160, 0, 55, 10), (126, 0, 55, 8), 10), n=14, aspect=1.12)
    fitting("hinge", pot, (GLASS, BLACK, STEEL))
    # Mark the curved wall of the pot, interrupted by longer graduations.
    for i, radius in enumerate((75., 74.2, 73., 70.9, 67.7, 64.5)):
        z = 68.+14*i
        def at(a, h):
            r = radius+1.05
            return m((56.+r*sin(a), -r*cos(a), h))
        for j in range(3 if i%2 else 1):
            a = -0.171+0.082*j
            mesh.parts[ALMOND].face((at(a, z), at(a+0.082, z),
                                     at(a+0.082, z+1.7), at(a, z+1.7)))
    # Removable filter basket, drip-stop lever and folded paper cone.
    rounded(INK, (-13, 0, 212), (104, 57, 16), 13, 3)
    turn(BLACK, pot, [(186, 0), (186, 14), (198, 14), (202, 42), (212, 46),
                      (289, 73), (319, 73), (321, 76), (327, 76), (327, 71),
                      (297, 70), (217, 43), (212, 0)], 40)
    fitting("paper", pot, (FLAX, GROUNDS, TEA))
    rounded(BLACK, (145, 0, 309), (57, 26, 22), 6, 2.4)
    rounded(INK, (155, 0, 320), (47, 19, 4), 5, 1)
    rounded(INK, (57, -42, 206), (23, 35, 7), 6, 1)
    for i in range(24):
        a = tau*i/24
        wire(INK, (56+46*cos(a), 46*sin(a), 213), (56+73*cos(a), 73*sin(a), 289), 1.1, 6)
    socket(-130, 240, 186)
    pipe(BLACK, (-97, 63, 23, 3.2), ((-124, 133, 34, 3.2), (39, 117, 5, 3.2), (49, 157, 4, 3.2), 9),
         ((62, 200, 3.5, 3.2), (-116, 167, 3.5, 3.2), (-142, 151, 44, 3.2), 11),
         ((-161, 130, 90, 3.2), (-124, 113, 179, 3.2), (-130, 187, 186, 3.2), 11))
    contact((-95, 0, 177), (121, 142, 354))
    round_contact((56, 0, 16), 161, 32)
    round_contact((56, 0, 94), 147, 121)
    round_contact((56, 0, 184), 109, 58)
    round_contact((56, 0, 268), 142, 115)
    contact((0, 0, 353), (147, 27, 14))
    contact((164, 0, 111), (23, 23, 109))
    contact((132, 0, 166), (65, 24, 19))
    contact((144, 0, 307), (57, 25, 25))
    contact((-130, 215, 186), (48, 47, 48))


def gryta():
    # Low, flared foot. The lid's concentric steps catch a window reflection.
    p = (0, 0, 0)
    turn(WINE, p, [(0, 0), (0, 92), (2, 100), (7, 108), (14, 113), (29, 116)], 48)
    turn(PAPRIKA, p, [(28, 115.9), (57, 119), (93, 121), (98, 125), (103, 125),
                       (104, 122), (104, 0)], 48)
    pin(INK, (0, 0, 104), 123, 2, n=48)
    profile = [(105, 117), (106, 125), (109, 126), (114, 125), (116, 121)]
    for r, z in [(115, 117), (104, 119), (92, 121), (80, 123)]:
        profile.extend([(z, r), (z+2, r-2), (z+2, r-5), (z+1, r-7)])
    turn(PAPRIKA, p, profile + [(129, 50), (132, 27), (132, 0)], 48)
    fitting("knob", p, (GOLD, INK))
    for side in (-1, 1):
        fitting("ears", p, (PAPRIKA,), (mul(X, side), Y, Z))
        pipe(PAPRIKA, (113*side, -43, 91, 8),
             ((150*side, -44, 96, 7), (156*side, -44, 98, 6), (156*side, -24, 98, 6), 8),
             ((156*side, -8, 98, 6), (156*side, 8, 98, 6), (156*side, 24, 98, 6), 4),
             ((156*side, 44, 98, 6), (150*side, 44, 96, 7), (113*side, 43, 91, 8), 8),
             n=12, aspect=1.27)
        contact((137*side, 0, 96), (51, 97, 13))
    round_contact((0, 0, 58), 238, 116)
    round_contact((0, 0, 122), 162, 16)
    round_contact((0, 0, 148), 43, 34)


def vattenkokare():
    p = (0, 0, 0)
    turn(INK, p, [(0, 0), (0, 77), (4, 82), (16, 82), (18, 79), (18, 0)], 40)
    turn(GOLD, p, [(18, 78), (20, 84), (23, 86), (28, 86), (31, 84)], 40)
    turn(ALMOND, p, [(29, 83), (33, 88), (44, 91), (65, 92), (93, 89), (147, 74),
                     (164, 64), (170, 53), (173, 47), (173, 0)], 48, smooth=True)
    turn(STEEL, p, [(170, 48), (174, 52), (177, 52), (179, 49), (189, 30),
                    (191, 19), (191, 0)], 36)
    turn(WALNUT, p, [(190, 8), (195, 10), (200, 17), (205, 18), (209, 14),
                     (210, 0)], 24, smooth=True)
    # A rolled lip and a hollow tapered spout emerge from the shoulder.
    throat = (-75, 0, 104)
    axis = unit((-51, 0, 70))
    turn(STEEL, throat, [(-15, 30), (0, 30), (43, 18), (74, 16), (87, 18),
                         (89, 18), (89, 16), (87, 16), (74, 14), (26, 19)], 28, axis=axis)
    pin(INK, add(throat, mul(axis, 40)), 16, 3, axis)
    round_contact(add(throat, mul(axis, 40)), 38, 90, axis)
    pipe(WALNUT, (60, 0, 156, 13),
         ((112, 0, 175, 13), (137, 0, 155, 11), (132, 0, 124, 11), 9),
         ((125, 0, 64, 11), (115, 0, 51, 10), (88, 0, 52, 9), 10), n=14, aspect=1.1)
    for x, z in [(76, 161), (97, 52)]:
        pin(GOLD, (x, 0, z), 14, 14, X, 16)
    # Front dial. The tiny black marks follow a 240 degree arc.
    pin(GOLD, (0, -89, 93), 21, 10, Y, 32)
    pin(ALMOND, (0, -95, 93), 18, 2, Y, 32)
    for i in range(-4, 5):
        a = i * pi/6
        wire(INK, (14*sin(a), -96.5, 93+14*cos(a)), (17*sin(a), -96.5, 93+17*cos(a)), .7, 5)
    wire(WINE, (0, -97, 93), (-11, -97, 98), 1.2)
    pin(GOLD, (0, -98, 93), 2.8, 3, Y, 12)
    rounded(WALNUT, (92, 0, 13), (35, 18, 7), 7, 1)
    socket(-73, 240, 179)
    pipe(BLACK, (12, 72, 10, 3),
         ((20, 95, 7, 3), (111, 95, 3, 3), (91, 145, 3, 3), 9),
         ((64, 213, 3, 3), (-80, 183, 3, 3), (-90, 150, 73, 3), 10),
         ((-93, 130, 110, 3), (-79, 131, 173, 3), (-73, 188, 179, 3), 9))
    round_contact((0, 0, 54), 178, 108)
    round_contact((0, 0, 130), 150, 50)
    round_contact((0, 0, 171), 108, 34)
    round_contact((0, 0, 199), 35, 20)
    contact((122, 0, 117), (26, 25, 82))
    contact((98, 0, 154), (64, 26, 25))
    contact((-73, 215, 179), (47, 47, 47))


def redskap():
    # Wheel thrown crock with an iron-blue slip stripe and an exposed foot.
    p = (0, 0, 0)
    pin(CLAY, (0, 0, 3), 52, 6, n=36)
    turn(ALMOND, p, [(6, 48), (8, 57), (12, 60), (143, 64), (148, 66), (152, 64),
                     (152, 60), (149, 59), (15, 54), (12, 51), (12, 0)], 40)
    for z, h in [(18, 3), (130, 1.5), (136, 4)]:
        radius = 60.6 + (z-12)*4/131
        turn(COBALT, p, [(z, radius), (z+h, radius)], 40)
    round_contact((0, 0, 76), 125, 152)
    for x, y, h, roll, color in [(20, 14, 303, 0.7, WALNUT), (-31, 2, 279, -0.5, OAK)]:
        axis = unit((x, y, 120))
        stem = (x*.35, y*.6, 24)
        handle = add(stem, mul(axis, h-90))
        wire(color, stem, handle, 6.7, 14)
        # A dished wooden spoon, wider and flatter at its tip.
        u, v, w = frame(axis)
        x_axis = add(mul(u, cos(roll)), mul(v, sin(roll)))
        y_axis = cross(w, x_axis)
        # A narrower beech bowl keeps the original left edge of the crock
        # at −96.53191 mm, including the tilt of the spoon.
        width = 0.86992404 if x < 0 else 1.
        fitting("spoon", handle, (color, WALNUT, GOLD), (mul(x_axis, width), y_axis, w))
        round_contact(add(handle, mul(axis, 41)), 39, 78, axis)
    # Steel whisk with individually looped wires in a turned ferrule.
    axis = unit((.02, -.24, 1))
    u, v, w = frame(axis)
    hub = (2, -48, 210)
    turn(OAK, hub, [(-173, 7), (-167, 10), (-50, 9), (-14, 10), (-11, 10)], 18, axis=axis)
    pin(STEEL, add(hub, mul(w, -6)), 11, 14, axis)
    for i in range(6):
        a = i*pi/6
        radial = add(mul(u, cos(a)), mul(v, sin(a)))
        def loop(r, height):
            return (*add(hub, mul(radial, r), mul(w, height)), .91)
        pipe(STEEL, loop(5, 0),
             (loop(19, 53), loop(68, 87), loop(0, 103+i*1.25), 14),
             (loop(-68, 87), loop(-19, 53), loop(-5, 0), 14), n=6)
    round_contact(add(hub, mul(w, 60)), 44, 92, axis)
    # Broad silicone spatula and the end of a brass ladle.
    axis = unit((.26, -.12, 1))
    head = (76, -26, 235)
    wire(OAK, sub(head, mul(axis, 184)), head, 6)
    u, v, w = frame(axis)
    rounded(SAGE, add(head, mul(w, 31)), (44, 83, 10), 14, 2, (u, w, mul(v, -1)))
    contact(add(head, mul(w, 31)), (44, 11, 83), axis)
    wire(GOLD, (-5, 11, 32), (-25, 49, 307), 4.7)
    turn(GOLD, (-25, 50, 310), [(0, 0), (2, 10), (7, 21), (15, 30), (27, 35),
                                (29, 34), (19, 30), (11, 23), (4, 8), (3, 0)],
         24, smooth=True, axis=(0, -1, .14))
    round_contact((-25, 36, 310), 67, 29, Y)


def kvarnar():
    for x, y, scale, paint in [(-41, 12, 1., WALNUT), (38, -11, .77, ALMOND)]:
        p = (x, y, 0)
        profile = [(0, 0), (0, 29), (3, 31), (7, 31), (9, 27), (12, 27), (15, 31),
                   (21, 32), (25, 29), (47, 22), (94, 15), (118, 17), (134, 24),
                   (139, 29), (146, 28), (149, 21), (151, 24), (154, 25), (157, 21),
                   (158, 16), (161, 17), (166, 25), (173, 30), (181, 32), (192, 31),
                   (200, 26), (207, 16), (210, 8), (211, 0)]
        turn(paint, p, [mul(k, scale) for k in profile], smooth=True)
        for z, radius, h in [(11, 28, 2), (159, 20, 2), (211, 9, 4), (216, 6, 7)]:
            pin(GOLD, (x, y, z*scale), radius*scale, h*scale)
        for z, radius, height in [(25, 30, 50), (86, 19, 75), (167, 30, 89)]:
            round_contact((x, y, z*scale), 2*radius*scale, height*scale)


def brador():
    # Two laminated oak boards against the backsplash with a knotted leather loop.
    for x, y, angle, width, height, paint in [
            (-41, 0, .14, 226, 318, OAK), (83, -65, .24, 159, 223, WALNUT)]:
        u, v, w = frame((0, sin(angle), cos(angle)))
        side = (u, w, mul(v, -1))
        def local(dx, dy, dz):
            return add((x, y, 12*sin(angle)), oriented((u, v, w), (dx, dy, dz)))
        rounded(paint, local(0, 0, height/2), (width, height, 24), 37, 3.4, side)
        for f in (-.34, -.31, .31, .34):
            block(WALNUT if paint == OAK else OAK, local(f*width, -12.1, height/2),
                  (2.1, height-28, .5), side)
        contact(local(0, 0, height/2), (width, 23, height), w)
        fitting("board", local(0, 0, height+60), (paint, TEA), (u, v, w))
        contact(local(0, 0, height+40), (41, 23, 81), w)
        pipe(WALNUT, (*local(0, -15, height+60), 2.3),
             ((*local(-36, -22, height+98), 2.3), (*local(4, -2, height+131), 2.3),
              (*local(6, 15, height+67), 2.3), 18), n=7)


def basilika():
    p = (0, 0, 0)
    turn(CLAY, p, [(0, 0), (0, 62), (2, 67), (17, 74), (20, 72), (19, 68),
                   (8, 63), (5, 58), (5, 0)], 32)
    turn(RUST, p, [(5, 48), (9, 52), (93, 66), (96, 71), (117, 71), (118, 68), (118, 64),
                   (115, 63), (96, 60)], 32)
    pin(TEA, (0, 0, 102), 62, 6, n=30)
    round_contact((0, 0, 57), 128, 113)
    rng = Random(21)
    for i in range(13):
        angle = i * 2.4
        reach = 18 + i * 5
        h = 339 - i * 11 + rng.uniform(-12, 12)
        top = (reach*cos(angle), reach*sin(angle), h)
        bottom = (reach*.49*cos(angle), reach*.49*sin(angle), 104)
        wire(PESTO, bottom, top, 1.65, 6)
        for j in range(4):
            t = 1 - .176*j
            root = add(bottom, mul(sub(top, bottom), t))
            direction = angle + j * 1.88
            size = 40 + j*7 + rng.uniform(-6, 8)
            for sign in (-1, 1):
                a = direction + sign*pi/2
                out, side = (cos(a), sin(a), 0), (-sin(a), cos(a), 0)
                color = MINT if j == 0 or rng.random() < .22 else PESTO
                slope = rng.uniform(.26, .68) - .1*j
                fall = rng.uniform(.31, .75)
                last = None
                for k in range(7):
                    f = k / 6
                    rise = f*slope - f*f*fall
                    middle = add(root, mul(out, f*size), (0, 0, rise*size))
                    width = size*max(.016, .39*sin(pi*f)**.83*(1.12-.29*f))
                    def edge(d):
                        return m(add(middle, mul(side, d*width), (0, 0, -.33*width)))
                    row = (edge(-1), m(middle), edge(1))
                    if last is not None:
                        for col in range(2):
                            face = (last[col], row[col], row[col+1], last[col+1])
                            mesh.parts[color].face(face)
                            mesh.parts[color].face(face[::-1])
                    last = row


def kopp(x=0, y=0, angle=0, *, filled=False):
    p = (x, y, 0)
    turn(ALMOND, p, [(0, 0), (0, 24), (2, 26), (4, 26), (6, 30), (8, 33),
                     (19, 36), (81, 41), (85, 40), (85, 38), (81, 37), (17, 32),
                     (11, 26), (10, 0)], 28)
    for z, h in [(13, 1.4), (70, 2.6), (76, 1.4)]:
        radius = 36.3+(z-19)*.081
        turn(COBALT, p, [(z, radius), (z+h, radius+h*.081)], 28)
    # A hand-painted row of paired blue leaves below the rim.
    for i in range(16):
        a = i*tau/16
        side = (-sin(a), cos(a), 0)
        radial = (cos(a), sin(a), 0)
        def brush(d, z):
            return m(add(p, mul(side, d), mul(radial, 36.4 + (z-19)*.081), (0, 0, z)))
        for sign in (-1, 1):
            leaf = [brush(0, 43), brush(5*sign, 48), brush(6*sign, 59), brush(1*sign, 54)]
            mesh.parts[COBALT].face(leaf if sign == 1 else leaf[::-1])
    def at(offset, z, r):
        return x+offset*cos(angle), y+offset*sin(angle), z, r
    pipe(ALMOND, at(36, 67, 6),
         (at(74, 81, 6), at(75, 35, 5), at(35, 22, 6), 15), n=10)
    if filled:
        fitting("crema", p, (TEA, CREMA, ALMOND))
    round_contact((x, y, 42), 78, 84)
    contact(at(50, 48, 0)[:3], (24, 16, 43))


def burk(x, y, radius, h, color):
    p = (x, y, 0)
    turn(color, p, [(0, 0), (0, radius-8), (2, radius-4), (7, radius), (h-15, radius),
                    (h-12, radius-3), (h-12, 0)], 28)
    turn(OAK, p, [(h-12, radius-3), (h-10, radius+1), (h-4, radius+1),
                  (h, radius-2), (h, 0)], 28)
    turn(GOLD, p, [(h, 8), (h+5, 6), (h+11, 12), (h+14, 11), (h+14, 0)], 16)
    angle = -0.51 if h > 160 else 0.714 if h < 130 else 0.128
    along = (cos(angle), sin(angle), 0.)
    back = (-sin(angle), cos(angle), 0.)
    fitting("clasp", add((x, y, h), mul(back, 1.-radius)), (GOLD, WALNUT), (along, back, Z))
    rim = COBALT if color == ALMOND else ALMOND
    turn(rim, p, [(11, radius+0.58), (14, radius+0.58)], 28)
    turn(rim, p, [(h-21, radius+0.42), (h-19, radius+0.42)], 28)

    # Each house mark follows the cylindrical wall. The tall tin bears a
    # sheaf, the medium tin a striped seed pod and the small one a sprig.
    marks = Decals(m((x, y-radius-0.94, h*0.426)), X, Z)
    count = 4 if h > 160 else 2 if h < 130 else 3
    for step in range(count):
        z = (step-count*0.5)*0.008
        width = 0.013 + 0.004*cos(step-1)
        for sign in (-1, 1):
            points = [(sign*0.001, z), (sign*width*0.83, z+0.004),
                      (sign*width, z+0.011), (sign*0.005, z+0.007)]
            for j in range(1, 3):
                path = (points[0], points[j], points[j+1])[::sign]
                mesh.parts[rim].face([marks.point(a, b, -a*a/(0.002*radius)) for a, b in path])
    round_contact((x, y, h/2), 2*radius, h)


def fika():
    burk(-326, 16, 66, 185, SAGE)
    burk(-193, 13, 57, 153, ALMOND)
    burk(-84, -19, 46, 118, SAGE)
    for i, angle in enumerate([.17, -.66, -.18, .4]):
        kopp(39+i*126, 5*sin(i*3.6), angle)


def servering():
    # Nest the dishes on tall foot rings. Their top faces remain visible.
    for x, count, h, radius, layer, paint in [
            (-379, 3, 73, 82, 25, SAGE), (-180, 5, 26, 101, 12, ALMOND),
            (305, 4, 63, 76, 23, ALMOND)]:
        for i in range(count):
            z = layer*i
            turn(paint, (x, 0, z), [(0, 0), (0, .42*radius), (6, .43*radius),
                                    (.36*h, .74*radius), (.95*h, radius),
                                    (h, radius), (h, radius-4), (.44*h, .72*radius),
                                    (.22*h, .43*radius), (.22*h, 0)], 28)
            if paint == ALMOND:
                turn(COBALT, (x, 0, z), [(h-2, radius+.4), (h, radius+.4)], 28)
        top = (count-1)*layer+h
        round_contact((x, 0, top/2), radius*2, top)
    # A glazed water jug with a low shoulder and dark interior.
    p = (77, 0, 0)
    turn(ALMOND, p, [(0, 0), (0, 51), (4, 55), (11, 59), (41, 71), (75, 73),
                     (111, 66), (160, 47), (179, 44), (191, 47), (194, 48),
                     (195, 44), (184, 41), (163, 42), (108, 61), (94, 0)], 36, smooth=True)
    turn(COBALT, p, [(183, 46), (192, 48.5), (195, 48), (195.5, 43)], 36)
    pipe(ALMOND, (122, 0, 164, 8), ((211, 0, 174, 9), (195, 0, 84, 7), (139, 0, 53, 12), 19), n=12)
    mesh.loft(ALMOND, m((26, 0, 179)), [m(k) for k in [(-8, 6, 12, 0), (4, 9, 19, 0),
              (15, 19, 16, 0), (19, 21, 14, 0)]], .004)
    round_contact((77, 0, 61), 141, 122)
    round_contact((77, 0, 159), 96, 73)
    contact((168, 0, 115), (21, 19, 88))


def dressing():
    for x, y, h, radius, paint in [(-38, 13, 223, 32, PESTO), (27, -13, 177, 28, TEA)]:
        p = (x, y, 0)
        turn(paint, p, [(0, 0), (0, radius-5), (2, radius-2), (7, radius), (h-77, radius),
                        (h-66, radius-5), (h-60, 17), (h-53, 11), (h-12, 10), (h-12, 0)],
             28, smooth=True)
        turn(GLASS, p, [(3, radius), (8, radius+1), (h-77, radius+1), (h-66, radius-4),
                        (h-59, 18), (h-52, 12), (h-12, 11)], 28)
        pin(GOLD, (x, y, h-11), 13, 17)
        pin(OAK, (x, y, h+2), 11, 9)
        turn(ALMOND, p, [(29, radius+2), (h-99, radius+2)], 28)
        for z in [35, h-107]:
            turn(WINE, p, [(z, radius+2.6), (z+2, radius+2.6)], 28)
        pin(PESTO, (x, y-radius-2, h/2-35), 9, 3, Y, 14)
        round_contact((x, y, h*.35), 2*radius, h*.7)
        round_contact((x, y, h*.84), 26, h*.32)


def handduk():
    # Woven bands turn over the stone edge with the fabric. The two
    # thicknesses fold differently, exposing the narrow return at the hem.
    # Gather the loose end to one side where the cloth lies on the stone.
    path = [(-12, -145), (-10, -139), (-9, -132), (-8, -90), (-6, -32),
            (-6, -12), (-5, -4), (0, 3), (6, 6), (19, 5), (42, 4), (75, 4),
            (106, 5), (146, 6), (189, 4), (225, 4), (267, 6), (294, 4), (302, 4)]
    for layer in range(2):
        rows = []
        for y, z in path:
            row = []
            for i in range(39):
                u = (i-19)/19
                v = max(0., y/302)
                drape = min(1., max(0., (5-z)/13))
                drop = max(0., -z/145)
                x = u*(122-17*v) + 38*v + layer*8 + 5*sin(u+v*5)
                fold = (1+sin(u*8.6+v*6+.5*drop))*6 + (1+sin(u*16.5+v*3))*2.4
                fold += 16*sin(u*8+v*4)**6*v + layer*(5+4*v)
                hem = drop*(u*27 + layer*17 + cos(u*9)*7)
                skew = v*v*(19*cos(u*3) - 48*layer + 17*u)
                row.append(m((x, y-drape*fold+skew, z+(1-drape)*fold+hem)))
            rows.append(row)
        for i, (a, b) in enumerate(zip(rows, rows[1:])):
            for j in range(len(a)-1):
                color = INDIGO if j in (2, 4, 5, 32, 33, 35) or i == 1 else FLAX
                q = (a[j], a[j+1], b[j+1], b[j])
                mesh.parts[color].face(q)
                mesh.parts[color].face(q[::-1])
    contact((4, 149, 5), (231, 298, 10))


def ljusstakar():
    # Turned brass candlesticks with rolled drip pans. Emitters stay
    # disconnected so the lamp bake sees the two individual flames.
    for x, y, z in [(-44, 14, 203), (44, -14, 186)]:
        p = x, y, 0
        turn(GOLD, p, [(0, 0), (0, 36), (1, 38), (5, 38), (8, 36), (9, 29),
                       (10, 25), (14, 17), (18, 14), (22, 10), (26, 10),
                       (28, 13), (31, 12), (34, 8), (39, 8), (45, 13),
                       (47, 21), (48, 24), (51, 24), (52, 23), (49, 18),
                       (49, 14), (54, 14), (63, 17), (66, 17), (66, 0)], smooth=True)
        turn(WAX, p, [(65, 11), (z-22, 10.8), (z-6, 10), (z-2, 9.6), (z, 8),
                      (z-2, 5), (z-4, 0)], 24, smooth=True)
        pipe(WAX, (x, y-9, z-3, 1.6),
             ((x+1, y-11, z-8, 1.8), (x+3, y-11, z-14, 1.2), (x+4, y-11, z-18, 2.2), 8))
        wire(BLACK, (x, y, z-4), (x+1, y, z+5), 1.1, 8)
        turn(FLAME, (x, y, z+2), [(0, 0), (2, 3), (6, 4), (12, 3), (23, 0)], 14,
             axis=(.08, .03, 1), smooth=True)
        round_contact((x, y, 5), 73, 10)
        round_contact((x, y, 37), 25, 55)
        round_contact((x, y, (z+65)/2), 22, z-65)


def diskmedel():
    # A refillable amber bottle and black soap pump on an oiled oak saucer.
    p = 0, 0, 0
    turn(OAK, p, [(0, 0), (0, 53), (2, 61), (10, 64), (14, 63), (15, 59),
                  (11, 55), (9, 50), (9, 0)], 40, smooth=True)
    turn(TEA, p, [(9, 0), (9, 27), (10, 30), (13, 33), (17, 34), (121, 34),
                  (130, 32), (138, 25), (142, 17), (146, 12), (152, 12)], smooth=True)
    turn(GLASS, p, [(12, 33), (17, 35), (121, 35), (130, 33), (139, 25), (143, 17)],
         smooth=True)
    turn(FLAX, p, [(32, 35.4), (107, 35.4)])
    for z, h, width in [(47, 2, 32), (52, 1, 28), (57, 1, 34), (66, 2, 16), (90, 2, 13)]:
        # Follow the label around the bottle.
        for i in range(-4, 4):
            def at(j, height):
                a = width*j/284
                return m((36*sin(a), -36*cos(a), height))
            mesh.parts[INK].face((at(i, z), at(i+1, z), at(i+1, z+h), at(i, z+h)))
    turn(PESTO, (0, -36, 78), [(-6, 0), (-4, 3), (0, 4), (6, 0)], 12, axis=(.48, 0, 1))
    turn(BLACK, p, [(145, 0), (145, 13), (147, 16), (163, 16), (165, 14),
                    (165, 6), (178, 6), (178, 10), (187, 10), (188, 0)], 24)
    pin(GOLD, (0, 0, 149), 16.3, 2)
    pipe(BLACK, (-5, 0, 183, 5), ((19, 0, 184, 4), (35, 0, 185, 3), (38, 0, 176, 3), 9))
    round_contact((0, 0, 6), 122, 12)
    round_contact((0, 0, 69), 69, 122)
    round_contact((0, 0, 158), 31, 56)


PARTS = {
    'bryggare': bryggare,
    'vattenkokare': vattenkokare,
    'gryta': gryta,
    'redskap': redskap,
    'kvarnar': kvarnar,
    'brador': brador,
    'basilika': basilika,
    'fika': fika,
    'servering': servering,
    'dressing': dressing,
    'handduk': handduk,
    'kopp': lambda: kopp(filled=True),
    'ljusstakar': ljusstakar,
    'diskmedel': diskmedel,
}


def export(name):
    points = [(x, -nz, y) for part in mesh.parts.values() for x, y, nz, *_ in part.vertices]
    lo = tuple(map(min, zip(*points)))
    hi = tuple(map(max, zip(*points)))
    print('base offset', mul(add(lo, hi), .5)[:2], lo[2], 'size', sub(hi, lo))
    palette = {key: SWATCHES[key] for key in mesh.parts}
    mesh.export(Path('target') / (name+'.glb'), palette, 'Köket · '+name)


if __name__ == '__main__':
    model = sys.argv[1]
    PARTS[model]()
    export(model)
