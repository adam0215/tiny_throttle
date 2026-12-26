#!/usr/bin/env python3
"""The orchard wash line, folded over a rope on a shallow parabola."""
from pathlib import Path

from blender_mesh import place, read
from scenery import ZERO, export, proxy


PAINT = {
    "Bleached flax@24": (240, 230, 209),
    "Undyed damask@24": (224, 212, 187),
    "Indigo bath linen@24": (86, 122, 150),
    "Madder bath linen@24": (155, 64, 49),
    "Birch@17": (178, 132, 82),
    "Wire spring@5": (119, 124, 114),
    "Hemp@19": (82, 69, 48),
}

# Centre, width, drop, dye. These are also the original flight contacts.
SHEETS = [
    (-3.215, 0.947, 0.849, 2),
    (-2.154, 0.667, 0.417, 0),
    (-0.976, 1.380, 1.654, 0),
    ( 0.672, 1.504, 1.394, 1),
    ( 2.093, 0.610, 0.575, 3),
    ( 3.025, 0.895, 0.762, 2),
]


def wire(x):
    return 2.15 + 0.01375*x*x


if __name__ == "__main__":
    cloth = read(Path(__file__).with_name("farm") / "linen.obj")
    for x, w, h, dye in SHEETS:
        proxy((x, 0.094, wire(x)-h/2), (w, 0.189, h))
    points = [p for shape in cloth.values() for _, tri in shape for p in tri]
    print("WASH_LINE", tuple(round((min(v)+max(v))/2, 6) for v in zip(*points)))
    for component in cloth.values():
        place(component, ZERO, tuple(PAINT), smooth=0.56)
    export(Path("target/tvatt.glb"), PAINT, "Äppelbacken / gårdstvätt")
