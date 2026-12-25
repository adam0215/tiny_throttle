#!/usr/bin/env python3
"""The eleven volumes of the island bookcase, measured in millimetres."""
from math import sin
from pathlib import Path
from typing import NamedTuple

from blender_mesh import place, read
from scenery import X, Y, Z, add, export, mul, parts, proxy


MARINE = "Indigo buckram@7"
MUSTARD = "Ochre linen@7"
TOMATO = "Lacquered poppy@4"
LINEN = "Cloth of flax@7"
BAY = "Sage buckram@7"
GILT = "Stamped foil@5"
IVORY = "Velin@6"
PULP = "Wood pulp@6"
BROWN = "Exposed signatures@6"
INK = "Indigo ink@4"
PAINT = {
    MARINE: (40, 66, 83), MUSTARD: (206, 154, 79), TOMATO: (166, 57, 34),
    LINEN: (232, 220, 187), BAY: (89, 123, 108), GILT: (244, 191, 102),
    IVORY: (244, 235, 211), PULP: (218, 198, 161), BROWN: (184, 155, 110),
    INK: (43, 61, 69),
}


class Book(NamedTuple):
    name: str
    x: float
    height: int
    width: int
    depth: int
    cloth: str
    print: str
    paper: str
    edge: str
    ribbon: str
    shelf: int = 0


BOOKS = [
    Book("HAV", -285, 299, 55, 212, MARINE, GILT, PULP, BROWN, TOMATO),
    Book("BRÖD", -231, 282, 47, 223, MUSTARD, INK, PULP, BROWN, MARINE),
    Book("MAT", -185, 275, 41, 201, TOMATO, IVORY, IVORY, PULP, LINEN),
    Book("KÖK", -134, 298, 55, 246, LINEN, TOMATO, PULP, BROWN, TOMATO),
    Book("ÖRT", -78, 246, 48, 186, BAY, IVORY, IVORY, PULP, MARINE),
    Book("FIKA", -32, 241, 38, 191, MARINE, IVORY, IVORY, PULP, TOMATO),
    Book("SALT", 6, 236, 31, 186, LINEN, INK, PULP, BROWN, BAY),
]
for layer, finish in enumerate([
    ("BÄR", TOMATO, GILT, PULP, BROWN, BAY),
    ("SMÖR", LINEN, INK, IVORY, PULP, MUSTARD),
    ("RÖK", MARINE, TOMATO, PULP, BROWN, TOMATO),
    ("MUST", MUSTARD, INK, IVORY, PULP, BAY),
]):
    name, *palette = finish
    x = -137 + 13*sin(layer*2.5)
    BOOKS.append(Book(name, x, 301, 42, 217, *palette, layer+1))


def library():
    bindings = read(Path(__file__).with_name("home") / "books.obj")
    for book in BOOKS:
        if book.shelf:
            # Turn the front cover up so that the titles read left to right.
            size = book.height, book.depth, book.width
            center = book.x, 172, 543 + 42*(book.shelf-1)
            base = add(center, (book.height/2, -book.depth/2, 0.))
            axes = Z, Y, mul(X, -1.)
        else:
            size = book.width, book.depth, book.height
            center = book.x, 281-book.depth/2, 180+book.height/2
            base = book.x, 281-book.depth, 180
            axes = X, Y, Z
        proxy(mul(center, 0.001), mul(size, 0.001))
        finishes = (book.cloth, book.print, book.paper, book.edge, book.ribbon, GILT, TOMATO, BAY)
        place(bindings[book.name], mul(base, 0.001), finishes, axes, smooth=0.73)


if __name__ == "__main__":
    library()
    swatches = {finish: rgb for finish, rgb in PAINT.items() if finish in parts}
    export(Path("target/kokbok.glb"), swatches, "Köket / kokböcker")
