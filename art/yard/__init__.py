"""Fit Blender's hard-surface parts to the shipyard models in metres."""

from pathlib import Path

import blender_mesh
from scenery import X, Y, Z, add, cross, oriented, parts


FITTINGS = blender_mesh.read(Path(__file__).with_name("fittings.obj"))


def fit(shape, center, materials, axes=(X, Y, Z)):
    """Axes include scale. Mirror the winding on left-handed mountings."""
    hand = sum(x*y for x, y in zip(cross(axes[0], axes[1]), axes[2]))
    for slot, triangle in FITTINGS[shape]:
        if hand < 0:
            triangle = triangle[::-1]
        parts[materials[slot]].face([add(center, oriented(axes, p)) for p in triangle])
