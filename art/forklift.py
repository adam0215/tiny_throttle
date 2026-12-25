#!/usr/bin/env python3
"""A counterbalanced yard truck. The forks point down local +X.

The lower lift rails are fixed to the front axle. The reeved chains and
inner carriage slide together. Fork height is measured at the heel.
"""
from math import cos, sin, tau, pi
from pathlib import Path
from random import Random
import sys

from finish import Decals
from scenery import (
    X, Y, Z, add, beam, bezier, box, cylinder, export, frame, loft, mul,
    plate, proxy, rod, shell, tube, unit,
)
from yard import fit

BODY = "Golden ochre@4"
TRIM = "Edge primer@19"
CAB = "Green black@4"
RUBBER = "Elastomer@7"
VINYL = "Seat and hoses@7"
RIM = "Wheel paint@0"
IRON = "Forged tines@10"
ROD = "Piston rod@5"
IVORY = "Transfer@4"
RED = "Stop lens@4"
AMBER = "Beacon@2"
PAINT = {
    BODY: (248, 167, 41), TRIM: (140, 72, 32), CAB: (57, 78, 76),
    RUBBER: (47, 45, 43), VINYL: (78, 75, 67), RIM: (208, 181, 119),
    IRON: (116, 113, 109), ROD: (178, 181, 172), IVORY: (234, 229, 205),
    RED: (189, 41, 28), AMBER: (235, 119, 21),
}
rng = Random(592)


def wheel(x, side, radius, depth):
    y = side * (0.735 - depth/2)
    mid = (x, y, radius)
    axis = mul(Y, side)
    shoulder = depth/2
    shell(RUBBER, mid, axis, [
        (-shoulder, 0), (-shoulder, radius*0.81), (0.05-shoulder, radius-0.017),
        (shoulder-0.05, radius-0.017), (shoulder, radius*0.86),
        (shoulder, radius*0.806), (shoulder+0.009, radius*0.783),
        (shoulder+0.006, radius*0.671), (shoulder-0.021, radius*0.533),
    ], 24)
    for i in range(24):
        t = i*tau/24
        out = (cos(t), 0, sin(t))
        along = (-sin(t), 0, cos(t))
        center = add(mid, mul(out, radius-0.022))
        u = add(mul(Y, 0.966), mul(along, 0.259))
        v = add(mul(Y, -0.259), mul(along, 0.966))
        box(RUBBER, center, (depth-0.084, radius*0.191, 0.037), (u, v, out))
    shell(RIM, mid, axis, [
        (-0.098, 0.), (-0.098, 0.603*radius), (shoulder-0.019, radius*0.603),
        (shoulder, radius*0.567), (shoulder, 0.498*radius), (shoulder-0.04, radius*0.438),
        (shoulder-0.028, 0.273*radius), (shoulder-0.028, 0.),
    ], 18)
    cylinder(CAB, add(mid, mul(axis, shoulder-0.02)), Y, 0.234*radius, 0.087, 16)
    cylinder(BODY, add(mid, mul(axis, shoulder+0.021)), Y, 0.145*radius, 0.019, 8)
    for i in range(6):
        t = tau*i/6
        stud = add(mid, mul(axis, shoulder-0.021),
                   mul((cos(t), 0, sin(t)), radius*0.342))
        cylinder(ROD, stud, axis, 0.021, 0.056, 6)
    proxy(mid, (2*radius, 2*radius, depth), axis, True)


def counterweight(side):
    # Riveted fleet number. Scuffs collect on the rocker below the plate.
    u = mul(X, -side)
    at = (-0.955, side*0.658, 0.902)
    outline = [(-0.317, -0.076), (-0.284, -0.115), (0.28, -0.115), (0.317, -0.079),
               (0.317, 0.083), (0.286, 0.115), (-0.29, 0.115), (-0.317, 0.079)]
    plate(CAB, at, outline, 0.023, (u, Z, mul(Y, side)), bevel=0.006, lip=RIM)
    face = Decals((-0.955, side*0.675, 0.902), u, Z)
    face.stencil(IVORY, (0., 0.), "24", 0.158)
    for sign in (-1, 1):
        face.stripe(BODY, 0.19*sign, 0., 0.059, 0.144, slant=0.053)
        face.stripe(ROD, 0.279*sign, 0., 0.023, 0.023)
    wear = Decals((-0.937, side*0.654, 0.776), u, Z)
    for _ in range(14):
        wear.wear(TRIM, rng, rng.uniform(-0.3, 0.3), rng.uniform(-0.079, 0.017),
                  rng.uniform(0.01, 0.086), rng.uniform(0.006, 0.021), vertices=5)


def body():
    # Curved rear counterweight with recessed towing socket, ventilation
    # grille, a ground-down lower rubbing strip and a separate engine hatch.
    loft(BODY, (-0.95, 0, 0.752), [
        (-0.478, 0.465, 0.529, 0), (-0.287, 0.563, 0.628, 0),
        (0.203, 0.625, 0.66, 0), (0.394, 0.578, 0.614, 0),
        (0.454, 0.482, 0.56, 0),
    ], 0.248)
    loft(CAB, (-0.964, 0, 1.229),
         [(-0.027, 0.473, 0.526, 0), (0.031, 0.451, 0.524, 0)], 0.185)
    aft = ((0, -1, 0), Z, (-1, 0, 0))
    loft(VINYL, (-1.574, 0., 0.92),
         [(-0.058, 0.415, 0.127, 0), (0.007, 0.397, 0.119, 0)], 0.072, aft)
    for j in range(5):
        box(CAB, (-1.589, 0., 0.824+0.042*j), (0.028, 0.716, 0.014))
    face = Decals((-1.597, 0., 0.952), mul(Y, -1), Z)
    face.stencil(IVORY, (0, -0.031), "24", 0.165)
    box(CAB, (-1.511, 0, 0.484), (0.149, 0.477, 0.17))
    cylinder(ROD, (-1.603, 0, 0.484), Z, 0.04, 0.228, 10)
    proxy((-0.994, 0, 0.789), (1.078, 1.196, 0.899))

    # Load-bearing frame and step wells.
    loft(BODY, (0.127, 0, 0.554), [
        (-0.291, 1.032, 0.522, 0), (-0.214, 1.13, 0.61, 0),
        (0.181, 1.13, 0.61, 0), (0.261, 1.014, 0.574, 0),
    ], 0.098)
    loft(CAB, (-0.098, 0., 0.918), [
        (-0.125, 0.654, 0.569, 0), (0.028, 0.634, 0.566, 0),
        (0.062, 0.584, 0.488, 0),
    ], 0.052)
    proxy((0.334, 0, 0.566), (1.823, 1.17, 0.608))
    for sign in (-1, 1):
        wheel(-0.953, sign, 0.341, 0.257)
        wheel(0.843, sign, 0.441, 0.307)
        axis = mul(Y, sign)
        u = mul(X, -sign)
        for cx, r in [(-0.953, 0.341), (0.843, 0.441)]:
            fit("fender", (cx, sign*0.614, r), (CAB, RIM),
                (mul(X, r), mul(axis, 0.416), mul(Z, r)))
        box(CAB, (-0.118, sign*0.62, 0.556), (0.672, 0.054, 0.317))
        box(IRON, (-0.125, sign*0.667, 0.419), (0.613, 0.196, 0.049))
        for j in range(6):
            box(RUBBER, (-0.367+j*0.099, sign*0.689, 0.446), (0.062, 0.163, 0.018))
        step = Decals((-0.125, sign*0.7705, 0.423), u, Z)
        for i in range(-3, 4):
            step.stripe(BODY, 0.084*i, 0., 0.045, 0.038, slant=0.023)
        counterweight(sign)
        box(CAB, (-1.491, sign*0.409, 1.074), (0.158, 0.251, 0.123))
        box(RED, (-1.574, sign*0.365, 1.074), (0.036, 0.131, 0.08))
        box(AMBER, (-1.574, sign*0.468, 1.074), (0.036, 0.055, 0.08))


def guard():
    for side in (-1, 1):
        y = side*0.577
        for sign in (-1, 1):
            foot = (sign*0.777+0.015, y, 0.888)
            head = (sign*0.617-0.039, y*0.923, 2.402)
            beam(CAB, foot, head, 0.093, 0.075)
            proxy(tuple((a+b)/2 for a, b in zip(foot, head)),
                  (0.093, 0.075, 1.52), tuple(b-a for a, b in zip(foot, head)))
        box(CAB, (0, y, 2.405), (1.512, 0.134, 0.091))
        box(CAB, (0.652, y, 2.311), (0.235, 0.198, 0.146))
        box(IVORY, (0.777, y, 2.311), (0.014, 0.147, 0.096))
        cylinder(IRON, (0.686, y, 2.081), Z, 0.026, 0.306)
        beam(IRON, (0.686, y, 2.218), (0.591, y*1.231, 2.224), 0.021)
        box(CAB, (0.583, y*1.232, 2.155), (0.065, 0.118, 0.152))
        box(ROD, (0.546, y*1.232, 2.155), (0.01, 0.086, 0.122))
        # Form a grab handle around the entry pillar, leaving the grip clear.
        tube(BODY, bezier(
            (0.706, y, 1.137, 0.019),
            ((0.559, y*1.124, 1.124, 0.022), (0.526, y*1.173, 1.108, 0.021),
             (0.512, y*1.173, 1.249, 0.022), 4),
            ((0.472, y*1.173, 1.663, 0.021), (0.424, y*1.173, 1.763, 0.021),
             (0.661, y, 1.782, 0.019), 6),
        ), 7)
        box(BODY, (0., y*1.09, 2.411), (1.182, 0.045, 0.149))
        band = Decals((0., y*1.09+side*0.026, 2.411), mul(X, -side), Z)
        for i in range(-3, 4):
            band.stripe(CAB, 0.147*i, 0., 0.07, 0.142, slant=0.092)
    for j in range(8):
        box(CAB, (-0.69+j*0.199, 0, 2.409), (0.105, 1.136, 0.093))
    proxy((0, 0, 2.405), (1.512, 1.273, 0.103))
    cylinder(CAB, (-0.441, -0.391, 2.482), Z, 0.109, 0.059)
    shell(AMBER, (-0.441, -0.391, 2.511), Z,
          [(0., 0.089), (0.123, 0.089), (0.154, 0.069), (0.154, 0.)], 14)
    # Horizontal gas bottle on the engine deck. Rubber strap over the valve
    # and a flexible fuel line to the manifold.
    tank = (-1.011, 0., 1.466)
    shell(IVORY, tank, Y, [
        (-0.481, 0.), (-0.481, 0.079), (-0.449, 0.144), (-0.392, 0.18),
        (0.329, 0.18), (0.381, 0.148), (0.428, 0.068), (0.428, 0.),
    ], 18, smooth=True)
    for side in (-1, 1):
        shell(ROD, tank, mul(Y, side),
              [(0.188, 0.182), (0.194, 0.188), (0.239, 0.188), (0.245, 0.182)], 18)
        box(CAB, (-1.01, side*0.227, 1.299), (0.329, 0.134, 0.098))
    shell(RED, tank, Y, [(-0.424, 0.171), (-0.357, 0.182)], 18)
    cap = Decals((-1.011, -0.486, 1.466), X, Z)
    cap.patch(RED, ((-0.071, 0.), (0., -0.071), (0.071, 0.), (0., 0.071)))
    cap.stripe(IVORY, 0., 0.013, 0.013, 0.048, depth=0.004)
    cap.stripe(IVORY, 0., -0.026, 0.013, 0.013, depth=0.004)
    cylinder(RED, (-1.011, 0.475, 1.466), Y, 0.057, 0.103)
    tube(VINYL, bezier(
        (-1.011, 0.52, 1.466, 0.018),
        ((-1.026, 0.748, 1.466, 0.018), (-0.769, 0.549, 1.207, 0.018),
         (-0.656, 0.464, 1.176, 0.018), 9),
    ), 7)
    proxy(tank, (0.368, 0.368, 0.892), Y, True)


def panel():
    axis = unit((-0.87, 0., 0.49))
    u = mul(Y, -1)
    v = (axis[2], 0., -axis[0])
    center = (0.621, 0., 1.298)
    box(CAB, center, (0.913, 0.227, 0.109), (u, v, axis))
    base = add(center, mul(axis, 0.058))
    face = Decals(base, u, v)
    for j in range(3):
        p = face.point(-0.312+j*0.15, 0.)
        shell(ROD, p, axis, [(0., 0.067), (0.019, 0.061), (0.019, 0.053)], 12)
        shell(RUBBER, p, axis, [(0.014, 0.055), (0.014, 0.)], 12)
        dial = Decals(add(p, mul(axis, 0.02)), u, v)
        dial.stripe(RED, 0., 0.011, 0.009, 0.047, slant=0.029-j*0.024)
        for t in range(5):
            dial.stripe(IVORY, 0.042*cos(t*pi/4), 0.042*sin(t*pi/4), 0.008, 0.008)
    for j in range(4):
        x = 0.156+j*0.064
        face.stripe(VINYL, x, 0., 0.049, 0.139)
        face.stripe(RED if j==0 else IVORY, x, 0.045, 0.033, 0.034, depth=0.005)


def cockpit():
    p = (-0.157, -0.031, 1.193)
    fit("seat", p, (VINYL, CAB))
    box(IRON, (-0.157, -0.031, 1.192), (0.55, 0.524, 0.075))
    box(RUBBER, (-0.157, -0.031, 1.064), (0.36, 0.422, 0.188))
    for j in range(3):
        box(VINYL, (-0.157, -0.031, 0.996+0.058*j), (0.398, 0.467, 0.035))
    rod(RUBBER, (-0.293, 0.21, 1.176), (-0.215, 0.271, 1.295), 0.026)
    box(RED, (-0.215, 0.271, 1.295), (0.074, 0.052, 0.048))
    proxy((-0.152, -0.031, 1.178), (0.704, 0.569, 0.428))
    box(CAB, (0.738, 0., 1.066), (0.371, 1.036, 0.372))
    panel()
    p = (0.325, 0.099, 1.557)
    axis = unit((-0.434, 0., 0.74))
    u, v, _ = frame(axis)
    rod(CAB, (0.712, 0.099, 0.831), p, 0.071)
    def rim(t):
        return add(p, mul(u, 0.194*cos(t)), mul(v, 0.194*sin(t)))
    tube(VINYL, [(*rim(tau*j/24), 0.021) for j in range(24)], 7, closed=True)
    for j in range(3):
        rod(CAB, p, rim(tau*j/3), 0.016)
        rod(IRON, (0.597, -0.376+j*0.091, 1.141), (0.476, -0.376+j*0.091, 1.462), 0.014)
        cylinder(RUBBER, (0.476, -0.376+j*0.091, 1.462), Z, 0.034, 0.078, 8)


def mast(heel):
    for side in (-1, 1):
        y = side*0.481
        # Three faces of each load channel. The piston sits in the reveal.
        box(CAB, (1.286, y, 1.56), (0.195, 0.066, 2.81))
        for x in [1.207, 1.368]:
            box(CAB, (x, y, 1.56), (0.055, 0.179, 2.817))
        box(IRON, (1.311, y*0.812, 1.572), (0.106, 0.065, 2.691))
        proxy((1.286, y, 1.56), (0.195, 0.176, 2.814))
        cylinder(CAB, (1.191, y*0.638, 0.969), Z, 0.072, 1.41)
        cylinder(ROD, (1.191, y*0.638, 2.189), Z, 0.046, 1.193)
        cylinder(CAB, (1.279, y*0.431, 2.738), Y, 0.114, 0.113)
        box(IRON, (1.375, y*0.431, (2.753+heel)/2), (0.028, 0.063, 2.753-heel))
        rod(ROD, (1.183, y*0.431, 0.61), (1.183, y*0.431, 2.739), 0.018)
        tube(VINYL, bezier(
            (0.894, y*0.807, 0.663, 0.025),
            ((1.002, y, 0.994, 0.025), (1.079, y, 1.13, 0.025), (1.136, y, 1.626, 0.025), 6),
            ((1.143, y, 1.804, 0.025), (1.186, y, 1.808, 0.025), (1.299, y, 1.739, 0.025), 5),
        ), 7)
        # Tapered tine. The 12 mm leading edge can slide below a pallet.
        outline = [(0., 0.), (0.302, 0.), (1.538, 0.062), (1.538, 0.074),
                   (0.078, 0.094), (0., 0.094)]
        plate(IRON, (1.504, y*0.79, heel), outline, 0.134,
              (X, Z, mul(Y, -1)), bevel=0.005, lip=ROD)
        tip = Decals((2.891, y*0.79, heel+0.081), (1., 0., -0.0137), Y)
        for shift in (-0.035, 0.035):
            tip.stripe(BODY, shift, 0., 0.039, 0.125, slant=-0.018)
        box(IRON, (1.548, y*0.79, heel+0.398), (0.088, 0.134, 0.728))
        proxy((2.245, y*0.79, heel+0.05), (1.483, 0.135, 0.071))
    for z in [0.307, 2.882]:
        box(CAB, (1.264, 0, z), (0.174, 0.941, 0.151))
        proxy((1.264, 0, z), (0.174, 0.941, 0.151))
    crossbar = Decals((1.356, 0., 2.882), Y, Z)
    for j in range(-2, 3):
        crossbar.stripe(BODY, j*0.15, 0., 0.072, 0.123, slant=0.082)
    for z in [0.15, 0.638, 1.031]:
        box(CAB, (1.454, 0, heel+z), (0.124, 1.295, 0.106))
    for j in range(-4, 5):
        box(CAB, (1.467, j*0.151, heel+0.591), (0.068, 0.041, 0.863))
    proxy((1.454, 0, heel+0.592), (0.116, 1.291, 0.951))


if __name__ == "__main__":
    body()
    guard()
    cockpit()
    mast(0.109)
    output = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("target/forklift.glb")
    export(output, PAINT, "Tiny Throttle counterbalance truck")
