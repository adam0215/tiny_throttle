#!/usr/bin/env python3
"""The old town bike resting by the farm gate."""
from pathlib import Path

from blender_mesh import place, read
from scenery import ZERO, export


PAINT = {
    "Petrol enamel@26": (42, 84, 89),
    "Pinstripe@4": (214, 174, 98),
    "Grips@7": (49, 44, 37),
    "Canvas wall@7": (165, 133, 87),
    "Leather@0": (117, 62, 33),
    "Chrome@5": (175, 179, 176),
    "Oxide@10": (87, 81, 69),
    "Stop lamp@4": (180, 39, 20),
    "Frosted glass@15": (216, 205, 173),
    "Brass@5": (175, 123, 51),
}


if __name__ == "__main__":
    cycle = read(Path(__file__).with_name("farm") / "cycle.obj")
    points = [p for shape in cycle.values() for _, tri in shape for p in tri]
    print("Bicycle", tuple(round((min(v)+max(v))/2, 6) for v in zip(*points)))
    for component in cycle.values():
        place(component, ZERO, tuple(PAINT), smooth=0.62)
    export(Path("target/cykel.glb"), PAINT, "Äppelbacken / cykel")
