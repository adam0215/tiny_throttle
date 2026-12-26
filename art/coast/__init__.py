"""Fittings for the west coast craft and the people working the dock."""
from pathlib import Path

from blender_mesh import place, read
from scenery import ZERO


TOOLS = read(Path(__file__).with_name("fittings.obj"))
TOOLS.update(read(Path(__file__).with_name("craft.obj")))
TOOLS.update(read(Path(__file__).with_name("store.obj")))
ZINC = "Dull galvanising@19"
POLISH = "Worn nickel@10"
TAR = "Tarred line@7"
WOOD = "Bleached ash@17"
PITCH = "Oiled oak@17"
RED = "Rescue orange@0"
WHITE = "Reflective stripe@0"
ROPE = "Sisal@17"
NET = "Treated hemp@7"
PALETTE = {
    ZINC: (108, 108, 99), POLISH: (181, 185, 184), TAR: (48, 47, 42),
    WOOD: (184, 146, 98), PITCH: (92, 63, 45), RED: (239, 77, 29),
    WHITE: (231, 228, 213), ROPE: (189, 154, 117), NET: (81, 80, 63),
}


def fit(name, center, materials, axes=None, *, smooth=0.68):
    place(TOOLS[name], center, materials, axes, smooth=smooth)


def knap(horizon=False):
    fit("knap_far" if horizon else "knap", ZERO, (ZINC, TAR, POLISH))
    return PALETTE


def tina(horizon=False):
    fit("tina_far" if horizon else "tina", ZERO, (WOOD, PITCH, NET, RED, WHITE, ROPE))
    return PALETTE


def krans(horizon=False):
    fit("krans_far" if horizon else "krans", ZERO, (RED, WHITE, ROPE))
    return PALETTE
