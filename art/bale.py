#!/usr/bin/env python3
"""The Äppelbacken round bale. Blender source in baler.py, spindle along Z."""
from collections import defaultdict
from pathlib import Path
import sys

from blender_mesh import read
from scenery import ZERO, Z, add, cross, export, parts, proxy, shell, sub, unit


FINISHES = ("Stubble@27", "Binding@27")
PAINT = {FINISHES[0]: (193, 152, 78), FINISHES[1]: (142, 107, 57)}


def roll():
    faces = read(Path(__file__).with_suffix(".obj"))["Bale"]
    adjacent = defaultdict(list)
    normals = []
    for _, triangle in faces:
        a, b, c = triangle
        n = unit(cross(sub(b, a), sub(c, a)))
        normals.append(n)
        for p in triangle:
            adjacent[p].append(n)

    # Soften the winding and shoulders across the finish seams, while
    # retaining hard edges at the fibres and the crease under each turn.
    def smooth(p, n):
        def similar(other):
            return sum(a*b for a, b in zip(n, other)) > 0.6
        return unit(add(*filter(similar, adjacent[p])))

    for (slot, triangle), n in zip(faces, normals):
        parts[FINISHES[slot]].face(triangle, [smooth(p, n) for p in triangle])


def horizon():
    # At roughly 20 px across, keep both its rounded shoulders and the
    # twin bindings. The compressed fibres are finer than one pixel.
    half = [(0.335, 0.713), (0.587, 0.706), (0.639, 0.651), (0.643, 0.)]
    profile = [(-z, r) for z, r in reversed(half)] + half
    shell(FINISHES[0], ZERO, Z, profile, segments=16, smooth=True)
    for z in (-0.338, 0.338):
        shell(FINISHES[1], (0., 0., z), Z, [(-0.013, 0.717), (0.013, 0.717)], segments=16)


if __name__ == "__main__":
    if "--horizon" in sys.argv:
        horizon()
    else:
        roll()
    proxy(ZERO, (1.45, 1.45, 1.31), round_body=True)
    output = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("target/bale.glb")
    export(output, PAINT, "Tiny Throttle round bale")
