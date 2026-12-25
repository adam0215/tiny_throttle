#!/usr/bin/env python3
"""Assemble the orchard tractor from the machine workbench and local fittings.

All dimensions are metres. The tractor points up the Y axis with its axle
across X. Each paint group has one indexed primitive. The separate collision
nodes are retained as named objects in Blender and excluded from rendering by
the scenery compiler.
"""

from math import cos, sin, pi, tau
from pathlib import Path
import sys

from blender_mesh import place, read
from finish import Decals
from scenery import (
    X, Y, Z, add, beam, bezier, box, cross, cylinder, export, loft, mul, parts,
    plate, proxy, rod, shell, tube,
)


BODY = "Vermilion@0"
RIM = "Cream@4"
STEEL = "Galvanized@10"
DARK = "Iron@19"
RUBBER = "Rubber@7"
GLASS = "Mirror@15"
SCREEN = "Cab@29"
VINYL = "Saddle vinyl@0"
SCUFF = "Worn shoulder@7"
LENS = "Lamp@15"
AMBER = "Signal@4"
PAINT = {
    BODY: (188, 50, 29),
    RIM: (225, 209, 171),
    STEEL: (151, 148, 139),
    DARK: (52, 53, 49),
    RUBBER: (31, 31, 30),
    GLASS: (52, 86, 93),
    LENS: (202, 219, 211),
    AMBER: (237, 128, 30), SCREEN: (44, 80, 84),
    VINYL: (115, 73, 44), SCUFF: (62, 53, 42),
}


MACHINE = read(Path(__file__).with_name("farm") / "machine.obj")


def install(name, p, paint, axes=None):
    place(MACHINE[name], p, paint, axes, smooth=0.712)


def wheel(side, rear):
    r, half, dx, dy = (0.778, 0.214, 0.907, -1.042) if rear else (0.496, 0.139, 0.828, 1.283)
    p = (dx * side, dy, r)
    out = mul(X, side)
    # Keep the original bottom contact under the loaded tyre. The tread
    # was quantised to 0.1 mm when exported from the Blender workbench.
    scale = (r+0.004876896)/(r+0.0049)
    install("rear" if rear else "front", p, (RUBBER, SCUFF), (out, Y, mul(Z, scale)))
    shell(RIM, p, out, [
        (-half * 0.83, 0.), (-half * 0.83, r * 0.585), (half * 0.85, r * 0.585),
        (half * 0.89, r * 0.551), (half * 0.85, r * 0.495), (half * 0.65, r * 0.474),
        (half * 0.43, r * 0.459), (half * 0.29, r * 0.395), (half * 0.29, 0.),
    ], 36)
    shell(BODY, p, out, [
        (half * 0.35, r * 0.09), (half * 0.24, r * 0.384),
        (half * 0.39, r * 0.388), (half * 0.62, r * 0.316),
        (half * 0.79, r * 0.264), (half * 0.79, r * 0.16),
    ], 32)
    cylinder(DARK, add(p, mul(out, half * 0.78)), out, r * 0.181, half * 0.52, 20)
    cylinder(STEEL, add(p, mul(out, half * 1.025)), out, r * 0.094, half * 0.17, 16)
    for i in range(8):
        phi = tau * i / 8
        bolt = add(p, mul(out, half * 0.77), mul((0,cos(phi),sin(phi)), r * 0.221))
        cylinder(STEEL, bolt, out, r * 0.038, half * 0.21, 6)

    cylinder(BODY, add(p, mul(out, half*1.14)), out, r*0.057, 0.014, 12)
    # A short valve stem lands just inside the folded cream flange.
    stem = add(p, mul(out, half*0.58), (0., r*0.44, 0.))
    rod(RUBBER, stem, add(stem, mul(out, 0.058)), 0.011, 7)
    proxy(p, (r * 2, r * 2, 2 * half), X, True)


def fender(side):
    p = (0.916 * side, -1.042, 0.778)
    # The swept steel arch turns down at its edges, clearing the lugs.
    section = [(-0.253, 0.8), (-0.25, 0.847), (-0.214, 0.879),
               (0.214, 0.879), (0.25, 0.847), (0.253, 0.802)]
    # A spun steel skin encloses the arch. Give the soiled underside
    # a real thickness so the darker surface never fights the enamel.
    outer, inner = [], []
    for i in range(25):
        phi = 0.32 + (pi-0.61)*i/24
        for layer, inset in ((outer, 0.), (inner, 0.012)):
            profile = [(x*(1.-inset*1.6), r-inset) for x, r in section]
            layer.append([add(p, (x, cos(phi)*r, sin(phi)*r)) for x, r in profile])
    for layer, finish, winding in ((outer, BODY, 1), (inner, DARK, -1)):
        for a, b in zip(layer, layer[1:]):
            for i in range(1, len(a)):
                parts[finish].face([a[i-1], b[i-1], b[i], a[i]][::winding])
    for k in (0, -1):
        for i in range(1, len(section)):
            parts[DARK].face([outer[k][i-1], outer[k][i],
                              inner[k][i], inner[k][i-1]][::1 if k==0 else -1])
    for lane in (-1, 1):
        index = 0 if lane < 0 else -1
        for i in range(24):
            parts[BODY].face([outer[i][index], inner[i][index],
                              inner[i+1][index], outer[i+1][index]][::lane])
        rail = []
        for i in range(21):
            a = 0.461+(pi-0.872)*i/20
            rail.append((*add(p, (0.157*lane, 0.877*cos(a), 0.877*sin(a))), 0.012))
        tube(BODY, rail, 5)
    lamp = (0.943*side, -1.864, 1.129)
    face = (X, Z, mul(Y, -1))
    loft(RUBBER, lamp, [(-0.049, 0.113, 0.056, 0.), (0.03, 0.149, 0.076, 0.),
                         (0.047, 0.14, 0.072, 0.)], 0.022, face)
    for offset, finish in ((0.062, AMBER), (-0.062, BODY)):
        pos = add(lamp, (side*offset, -0.052, 0.))
        loft(finish, pos, [(-0.013, 0.059, 0.057, 0.), (0.012, 0.057, 0.053, 0.),
                          (0.019, 0.051, 0.048, 0.)], 0.021, face)
        for k in (-1, 0, 1):
            box(finish, add(pos, (0., -0.019, 0.022*k)), (0.083, 0.009, 0.01))
    # Oil-softened splash guard with a steel clamp and three bolts.
    flap = (0.929*side, -1.882, 0.857)
    loft(RUBBER, flap, [(-0.239, 0.199, 0.014, -0.017), (-0.212, 0.217, 0.014, -0.018),
                        (-0.132, 0.219, 0.017, -0.011), (0.117, 0.219, 0.021, 0.012),
                        (0.239, 0.209, 0.018, 0.)], 0.011)
    box(STEEL, add(flap, (0., -0.019, 0.161)), (0.414, 0.021, 0.044))
    for k in (-1, 0, 1):
        cylinder(DARK, add(flap, (0.168*k, -0.032, 0.161)), Y, 0.015, 0.018, 6)
    for k in range(-3, 4):
        x = 0.052*k
        points = [(x, -0.029, -0.184), (x, -0.022, -0.082), (x, -0.01, 0.119)]
        tube(RUBBER, [(*add(flap, a), 0.009) for a in points], 5)


def chassis():
    box(DARK, (0., 0., 0.652), (0.693,3.54,0.41))
    box(DARK, (0.,-0.98,0.997), (1.238,1.56,0.591))
    proxy((0.,-0.91,0.923), (1.294,1.629,0.948))
    proxy((0., 0.831,0.97), (1.002,2.035,1.048))
    for y,z,r in [(-1.042,0.778,0.129), (1.283,0.496,0.093)]:
        cylinder(DARK, (0,y,z), X, r, 1.71, 16)
        cylinder(STEEL, (0,y,z), X, r*1.12, 1.434, 16)
    rod(DARK, (-0.784,1.16,0.456), (0.784,1.16,0.456), 0.034)
    for side in (-1,1):
        beam(DARK, (0.281*side,-1.63,0.6), (0.431*side,-2.16,0.463), 0.091)
        rod(STEEL, (0.352*side,-1.58,1.12), (0.407*side,-2.01,0.49), 0.032)
        for i in range(3):
            y = 0.39 + 0.235*i
            cylinder(DARK, (0.365*side,y,0.939), X, 0.095, 0.18)
            cylinder(STEEL, (0.456*side,y,0.939), X, 0.069, 0.014)
        rod(STEEL, (0.459*side,0.281,0.796), (0.459*side,1.411,0.796),0.018)
    cylinder(STEEL, (0.,-1.829,0.591),Y,0.079,0.356)
    box(DARK, (0.,1.875,0.568),(1.386,0.226,0.206))
    for i in range(-4,5):
        install("ballast", (0.089*i, 1.969, 0.615), (DARK, RUBBER))
    cylinder(STEEL, (0., 1.995, 0.578), X, 0.037, 0.843, 10)
    for side in (-1, 1):
        cap = (0.428*side, 1.995, 0.578)
        cylinder(STEEL, cap, X, 0.055, 0.034, 6)
    for side in (-1,1):
        cylinder(STEEL,(side*0.596,1.989,0.568),Y,0.043,0.032,6)
    proxy((0.,1.971,0.603), (1.31,0.32,0.33))


def controls():
    # The window band is open to the full interior. The cab floor, pedals,
    # sprung seat, column and instrument binnacle share the same centreline.
    floor = (0., -0.864, 1.553)
    box(RUBBER, floor, (1.239, 1.412, 0.021))
    box(RUBBER, (0., -0.889, 2.579), (1.304, 1.351, 0.043))
    install("seat", (0., -1.076, 1.556), (DARK, RUBBER, VINYL, RIM))
    install("fob", (0.418, -0.752, 1.564), (STEEL, RUBBER, AMBER))
    for sign in (-1, 1):
        for y in (-1.47, -0.224):
            rod(RIM, (0.313*sign, y, 2.569), (0.584*sign, y, 2.569), 0.027, 7)
        edge = (0.574*sign, -0.851, 1.59)
        box(VINYL, edge, (0.112, 1.218, 0.062))
        for y in (-0.37, -1.326):
            rod(STEEL, (0.584*sign, y, 1.604), (0.622*sign, y, 1.79), 0.016, 6)
        rod(STEEL, (0.622*sign, -0.37, 1.79), (0.622*sign, -1.326, 1.79), 0.016, 6)

    # Raked steering column and rubber steering wheel.
    hub = (0., -0.577, 1.991)
    axis = (0., -0.8, 0.6)
    up = cross(axis, X)
    cylinder(RUBBER, hub, axis, 0.047, 0.079, 12)
    cylinder(STEEL, add(hub, mul(axis, 0.044)), axis, 0.032, 0.014, 12)
    rod(STEEL, add(hub, mul(axis, -0.472)), hub, 0.034, 12)
    rim = []
    for i in range(24):
        phi = tau*i/24
        edge = add(hub, mul(X, 0.188*cos(phi)), mul(up, 0.188*sin(phi)))
        rim.append((*edge, 0.017))
        if i%8 == 3:
            beam(RUBBER, hub, edge, 0.034, 0.018)
    tube(RUBBER, rim, 7, closed=True)

    loft(DARK, (0., -0.241, 0.), [(1.56, 0.264, 0.121, 0.), (1.764, 0.329, 0.148, 0.),
                                 (1.866, 0.328, 0.118, 0.), (1.901, 0.283, 0.084, 0.)], 0.054)
    for i in (-2, -1, 1, 2):
        center = (i*0.132, -0.387, 1.822)
        radius = 0.058 if abs(i) == 1 else 0.039
        cylinder(STEEL, center, axis, radius, 0.048, 12)
        cylinder(RIM, add(center, mul(axis, 0.026)), axis, radius*0.831, 0.009, 12)
        spindle = add(center, mul(axis, 0.034))
        rod(BODY, spindle, add(spindle, mul(X, -0.016), mul(up, i*0.013)), 0.005, 5)
    for x in (-0.251, 0.138, 0.253):
        rod(DARK, (x, -0.311, 1.578), (x, -0.481, 1.635), 0.019, 6)
        box(RUBBER, (x, -0.482, 1.638), (0.089, 0.067, 0.022))


def rear_marking():
    # Prismatic slow-vehicle plate, folded bracket and work light.
    plate = Decals((0., -1.727, 1.332), X, Z)
    box(DARK, (0., -1.677, 1.317), (0.036, 0.111, 0.324))
    for stock, extent, depth in [(DARK, 0.228, 0.), (BODY, 0.214, 0.009), (AMBER, 0.163, 0.019)]:
        corners = [(x*extent, y*extent) for x, y in [(-0.967, -0.674), (0.967, -0.674),
                   (1., -0.563), (0.074, 1.041), (-0.074, 1.041), (-1., -0.563)]]
        plate.patch(stock, corners, depth)
    for sign in (-1, 1):
        grip = (0.412*sign, -1.781, 0.934)
        cylinder(BODY, grip, Y, 0.066, 0.156, 9)
        cylinder(RUBBER, add(grip, (0., -0.083, 0.)), Y, 0.042, 0.039, 10)
        tube(RUBBER, [(*point, 0.024) for point in bezier(
            grip, ((0.392*sign, -1.939, 0.946), (0.132*sign, -1.953, 0.682),
                   (0.223*sign, -1.712, 0.624), 6))], 6)


def radiator():
    # Set the shutter vanes behind a rolled lip. Two tie bars keep the
    # grille rigid on the radiator. A perforated badge is riveted on top.
    face = (X, mul(Z, -1), Y)
    loft(RUBBER, (0., 1.824, 1.277),
         [(0., 0.412, 0.263, 0.), (0.038, 0.412, 0.263, 0.)], 0.049, face)
    loft(STEEL, (0., 1.848, 1.277),
         [(0., 0.417, 0.269, 0.), (0.027, 0.418, 0.269, 0.),
          (0.033, 0.406, 0.257, 0.), (0.024, 0.388, 0.241, 0.)], 0.051, face, caps=False)
    for z in (1.174, 1.37):
        rod(DARK, (-0.393, 1.873, z), (0.393, 1.873, z), 0.014, 6)
    for j in range(-9, 10):
        x = j*0.04
        path = [(-0.006, -0.214), (-0.008, 0.229), (0., 0.239),
                (0.007, 0.229), (0.007, -0.226)]
        plate(STEEL, (x, 1.879, 1.278), path[::-1], 0.022, face, bevel=0.004)
    cylinder(RUBBER, (0., 1.886, 1.392), Y, 0.113, 0.037, 24)
    cylinder(RIM, (0., 1.903, 1.392), Y, 0.104, 0.022, 24)
    cylinder(BODY, (0., 1.914, 1.392), Y, 0.091, 0.014, 24)
    badge = Decals((0., 1.929, 1.392), mul(X, -1), Z)
    for sign in (-1, 1):
        badge.patch(RIM, [(sign*x, z) for x, z in
                    [(0.007, -0.044), (0.058, -0.017), (0.07, 0.018), (0.024, -0.001)][::sign]])
    badge.patch(RIM, [(0., 0.002), (0.022, 0.04), (0., 0.068), (-0.022, 0.04)])


def bonnet():
    loft(BODY, (0.,0.888,0.), [
        (0.937,0.475,0.934,0.), (0.982,0.502,0.934,0.),
        (1.473,0.521,0.937,0.), (1.579,0.478,0.935,0.),
        (1.638,0.359,0.895,-0.01), (1.662,0.173,0.873,-0.012),
    ], 0.068)
    radiator()
    for side in (-1,1):
        box(RIM,(0.519*side,0.87,1.413),(0.018,1.749,0.143))
        box(DARK,(0.531*side,1.294,1.424),(0.019,0.382,0.082))
        for j in range(9):
            y = 0.109 + j*0.082
            root = (0.518*side, y, 1.292)
            toe = (0.507*side, y+0.084, 1.058)
            beam(RUBBER, root, toe, 0.031, 0.027)
            # Louvers stand proud of the bonnet and face the rear.
            lip = (0.024*side, 0.019, 0.)
            points = (root, add(root, lip), add(toe, lip), toe)
            parts[BODY].face(points[::side])
            rod(BODY, add(root, lip), add(toe, lip), 0.008, 5)
        mark = Decals((side*0.548, 1.294, 1.424), mul(Y, side), Z)
        mark.stencil(RIM, (-0.083, 0.), "74", 0.064)
        mark.stripe(BODY, 0.074, 0., 0.143, 0.017)
        for y in (0.313, 1.612):
            cylinder(DARK, (0.524*side, y, 1.409), X, 0.019, 0.028, 6)
        lamp = (0.559*side,1.627,1.231)
        rod(DARK, (0.436*side,1.627,1.204), lamp, 0.073)
        install("lamp", lamp, (RIM, RUBBER, STEEL, SCREEN, LENS))
    # A narrow stack, a heat shield with bands and a weighted rain flap.
    shell(DARK,(0.358,0.489,0.),Z,[
        (1.42,0.061),(1.71,0.061),(1.759,0.093),(2.209,0.093),
        (2.26,0.055),(2.617,0.055),(2.617,0.044),(2.53,0.044),
    ],20)
    for z in (1.823,2.145,2.597):
        cylinder(STEEL,(0.358,0.489,z),Z,0.099 if z<2.5 else 0.061,0.031,20)
    box(DARK,(0.358,0.48,2.636),(0.116,0.157,0.016))
    cylinder(DARK,(-0.282,0.825,1.742),Z,0.054,0.374)
    cylinder(DARK,(-0.282,0.825,1.931),Z,0.103,0.066)
    proxy((0.358,0.489,2.071), (0.175,0.175,1.09), Z, True)


def cabin():
    # The swept windscreen and side glazing meet under the cream rain lip.
    loft(BODY,(0.,-0.862,0.),[
        (0.986,0.596,0.689,0.), (1.316,0.668,0.824,0.),
        (1.545,0.66,0.826,0.),
    ],0.051)
    controls()
    rear_marking()
    loft(SCREEN,(0.,-0.86,0.),[
        (1.537,0.643,0.809,0.),(2.59,0.692,0.703,-0.034)
    ],0.042, caps=False)
    loft(RIM,(0.,-0.89,0.),[
        (2.566,0.741,0.792,0.), (2.633,0.778,0.819,0.),
        (2.697,0.749,0.808,0.), (2.738,0.61,0.687,0.),
    ],0.09)
    proxy((0.,-0.877,2.04), (1.429,1.572,1.369))
    for sign in (-1,1):
        for side in (-1,1):
            beam(DARK,(0.637*side,-0.86+sign*0.769,1.455),
                 (0.688*side,-0.894+sign*0.686,2.607),0.063)
            cylinder(DARK,(0.565*side,-0.911+sign*0.809,2.653),Y,0.081,0.083,20)
            cylinder(LENS,(0.565*side,-0.911+sign*0.856,2.653),Y,0.066,0.019,20)
        box(RUBBER,(0.,-0.86+sign*0.796,1.537),(1.32,0.067,0.064))
        beam(RUBBER,(0.,-0.86+sign*0.817,1.541),
             (0.,-0.894+sign*0.707,2.57),0.026)
    beam(DARK,(-0.35,-0.13,2.528),(0.211,-0.029,1.856),0.017)
    beam(RUBBER,(-0.021,-0.056,1.754),(0.451,-0.077,1.957),0.023)
    for side in (-1,1):
        beam(RUBBER,(0.647*side,-1.14,1.541),(0.692*side,-1.15,2.584),0.049)
        install("latch", (0.669*side, -1.019, 1.477), (BODY, STEEL, RUBBER), (mul(X, side), Y, Z))
        for z in (1.581, 2.394):
            cylinder(DARK, (0.657*side, -0.228, z), Z, 0.036, 0.079, 8)
            cylinder(STEEL, (0.657*side, -0.228, z), Z, 0.018, 0.109, 8)
        beam(DARK,(0.637*side,-0.18,2.453),(0.952*side,-0.094,2.51),0.026)
        beam(DARK,(0.952*side,-0.094,2.51),(0.952*side,-0.094,2.268),0.026)
        box(DARK,(0.952*side,-0.094,2.363),(0.15,0.062,0.232))
        box(GLASS,(0.952*side,-0.131,2.363),(0.139,0.029,0.216))
        for step in (0,1,2):
            x = side*(0.814-step*0.092)
            install("step", (x, 0.027, 0.489+step*0.222), (DARK, STEEL, AMBER), (mul(X, side), Y, Z))
        for y in (-0.131, 0.179):
            beam(DARK, (0.811*side, y, 0.477), (0.587*side, y, 1.119), 0.062)
        rod(STEEL,(0.731*side,-0.177,1.053),(0.735*side,-0.211,1.933),0.02)
        rod(STEEL,(0.735*side,-0.211,1.933),(0.63*side,-0.211,1.933),0.019)
        box(AMBER,(0.725*side,-0.21,2.638),(0.123,0.19,0.091))
    for i in range(-3, 4):
        rod(RIM, (0.141*i, -1.475, 2.737), (0.141*i, -0.413, 2.737), 0.013, 6)
    cylinder(DARK,(0.463,-1.09,2.772),Z,0.114,0.113)
    shell(AMBER,(0.463,-1.09,2.8),Z,[
        (0.,0.097),(0.106,0.084),(0.135,0.068),(0.144,0.)
    ],20)


if __name__ == "__main__":
    chassis()
    for side in (-1,1):
        wheel(side,False)
        wheel(side,True)
        fender(side)
    bonnet()
    cabin()
    output = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("target/tractor.glb")
    export(output, PAINT, "Tiny Throttle orchard model")
