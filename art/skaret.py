#!/usr/bin/env python3
"""Build a single coastal object, in metres relative to its surveyed datum."""
from pathlib import Path
import sys

from scenery import export, parts

OBJECTS = {
    'fyr': 'seamarks.lighthouse', 'kummel': 'seamarks.kummel',
    'bastu': 'baths.sauna', 'badhus': 'baths.bathhouse', 'hopptorn': 'baths.tower',
    'kiosk': 'pier.kiosk', 'slip': 'pier.slip',
    'bank': 'promenade.bench', 'bord': 'promenade.table',
    'lykta': 'promenade.lantern',
    'knap': 'coast.knap', 'tina': 'coast.tina', 'krans': 'coast.krans',
}


def save(name, palette, output=None):
    # The packer normalizes mesh bounds. Print the unscaled offset needed
    # to recover the authored foundation point on uneven ground or a deck.
    xyz = [(x,-ny,z) for part in parts.values() for x,z,ny,*_ in part.vertices]
    xs,ys,zs = zip(*xyz)
    anchor = [(min(xs)+max(xs))/2, (min(ys)+max(ys))/2, min(zs)]
    print(name, 'base offset', [round(a,6) for a in anchor])
    used = {key: value for key,value in palette.items() if key in parts}
    assert set(used) == set(parts)
    export(output or Path('target') / (name + '.glb'), used, 'Skaret / ' + name)


if __name__ == '__main__':
    from importlib import import_module
    name = sys.argv[1]
    module, part = OBJECTS[name].split('.')
    build = getattr(import_module(module), part)
    if "--horizon" in sys.argv:
        save(name, build(horizon=True), Path(sys.argv[2]))
    else:
        save(name, build())
