"""Table spacing and local material slot order for each fitting workbench."""
from typing import NamedTuple

import cykel
import kokbok
import tvatt
from inspection import placement


class Table(NamedTuple):
    site: str
    pitch: float
    colors: list

    def layout(self, name, i):
        if self.colors:
            return placement((i%3 * self.pitch, i//3 * self.pitch, 0.)), self.colors
        for book in kokbok.BOOKS:
            if book.name == name:
                _, _, base, axes, labels = book.binding()
                colors = [(label, tuple(x/255 for x in kokbok.PAINT[label])) for label in labels]
                return placement(base, axes), colors
        raise ValueError(f"Unknown book {name}")


def palette(paints):
    return [(name, tuple((v/255)**2.2 for v in rgb)) for name, rgb in paints.items()]


TABLES = {
    "bale": Table("Äppelbacken", 0., [
        ("Stubble@27", (.54, .31, .077)), ("Binding@27", (.229, .122, .032)),
    ]),
    "farm/cycle": Table("Äppelbacken", 1.91, palette(cykel.PAINT)),
    "farm/linen": Table("Äppelbacken", 8.5, palette(tvatt.PAINT)),
    "yard/fittings": Table("Varvet", 2.35, [
        ("Body", (.831, .42, .045)), ("Trim", (.076, .094, .104)),
    ]),
    "home/books": Table("Köket", 0., []),
    "farm/machine": Table("Äppelbacken", 1.6, [
        ("Cast", (0.088, 0.099, 0.107)), ("Detail", (0.153, 0.137, 0.114)),
        ("Rim", (0.411, 0.209, 0.104)), ("Light", (0.62, 0.572, 0.426)),
        ("Bulb", (0.951, 0.841, 0.632)),
    ]),
    "coast/craft": Table("Skäret", 4.7, [
        ("Enamel", (0.17, 0.224, 0.273)), ("Trim", (0.029, 0.032, 0.044)),
        ("Rope", (0.624, 0.486, 0.38)), ("Alloy", (0.504, 0.511, 0.519)),
        ("Canvas", (0.018, 0.06, 0.139)),
    ]),
    "coast/fittings": Table("Skäret", 1.25, [
        ("Enamel", (0.73, 0.138, 0.033)), ("Trim", (0.784, 0.726, 0.597)),
        ("Rope", (0.148, 0.146, 0.118)), ("Marker", (0.817, 0.146, 0.026)),
        ("Stripe", (0.851, 0.783, 0.639)), ("Lead", (0.47, 0.35, 0.211)),
    ]),
    "coast/store": Table("Skäret", 0.94, [
        ("Enamel", (0.208, 0.282, 0.237)), ("Red", (0.636, 0.076, 0.044)),
        ("Brass", (0.667, 0.352, 0.116)), ("Canvas", (0.806, 0.714, 0.526)),
    ]),
    "home/appliances": Table("Köket", 0.27, [
        ("Nickel", (0.58, 0.62, 0.65)), ("Coffee", (0.046, 0.02, 0.01)),
        ("Cork", (0.512, 0.256, 0.131)),
    ]),
}
