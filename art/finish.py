"""Planar, opaque decals in local metres for any scenery model.

The compiler batches the triangles with matching surfaces. No alpha pass,
texture binding or extra render state is needed. Use a single layer for
large marks and a second one for wear. Each layer should clear the plate
by at least one near vertex cell (longest dimension / 1427).
"""
from math import cos, sin, tau

from scenery import add, cross, mul, parts, unit


class Decals:
    def __init__(self, p, right, up):
        self.p = p
        self.right, self.up = unit(right), unit(up)
        self.normal = cross(self.right, self.up)

    def point(self, x, y, depth=0):
        return add(self.p, mul(self.right, x), mul(self.up, y), mul(self.normal, depth))

    def patch(self, mat, path, depth=0):
        parts[mat].face([self.point(x, y, depth) for x, y in path])

    def stripe(self, mat, x, y, width, height, *, slant=0, depth=0):
        a, b = width/2, height/2
        k = slant/2
        self.patch(mat, ((x-a-k,y-b), (x+a-k,y-b), (x+a+k,y+b), (x-a+k,y+b)), depth)

    def wear(self, mat, rng, x, y, width, height, *, depth=0, vertices=9, angle=0):
        """A torn paint island. Independent radial triangles keep its concavities."""
        center = self.point(x, y, depth)
        outline = []
        for j in range(vertices):
            phi = tau * (j + rng.uniform(-0.31, 0.31)) / vertices
            u = width * rng.uniform(0.19, 0.51) * cos(phi)
            v = height * rng.uniform(0.19, 0.51) * sin(phi)
            outline.append(self.point(x + u*cos(angle) - v*sin(angle),
                                      y + v*cos(angle) + u*sin(angle), depth))
        for j, p in enumerate(outline):
            parts[mat].face((center, outline[j-1], p))

    def stencil(self, mat, center, text, height, *, depth=0):
        """Small machine ID stencils. Coordinates in sixths of the cap height."""
        unit = height/6
        x = center[0] - (4.8*len(text)-0.8)*unit/2
        base = center[1] - height/2
        for char in text:
            for polygon in GLYPHS[char]:
                self.patch(mat, [(x + a*unit, base + b*unit) for a, b in polygon], depth)
            x += 4.8 * unit


def bar(x1, y1, x2, y2):
    return ((x1, y1), (x2, y1), (x2, y2), (x1, y2))


GLYPHS = {
    " ": (),
    "1": (bar(1.59, 0, 2.71, 6), ((0.34, 3.9), (1.59, 4.72), (1.59, 6), (0.34, 5.12))),
    "0": (bar(0, 1, 1, 5), bar(3, 1, 4, 5),
          ((0, 1), (1, 0), (1.82, 0), (1.82, 1)),
          ((2.18, 0), (3, 0), (4, 1), (2.18, 1)),
          ((0, 5), (1.82, 5), (1.82, 6), (1, 6)),
          ((2.18, 5), (4, 5), (3, 6), (2.18, 6))),
    "2": (bar(0, 0, 4, 1), bar(0, 5, 4, 6), bar(3, 3.87, 4, 5),
          ((0, 1), (1.4, 1), (4, 3.87), (3, 4.2), (0, 1.53))),
    "4": (bar(2.34, 0, 3.39, 6), bar(0, 1.49, 2.34, 2.46), bar(3.39, 1.49, 4, 2.46),
          ((0, 2.46), (1.03, 2.46), (2.17, 6), (1.11, 6))),
    "7": (bar(0, 5, 4, 6), ((0.38, 0), (1.55, 0), (4, 5), (2.88, 5))),
    "t": (bar(1.21, 0.74, 2.3, 5.4), bar(0.32, 3.3, 1.21, 4.19),
          bar(2.3, 3.3, 3.32, 4.19), ((1.21, 0.74), (2, 0), (3.4, 0), (3.4, 0.74))),
}
