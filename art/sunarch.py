"""Solgapet. The underside and both abutments share a continuous stone skin."""
from math import cos, sin, tau
from pathlib import Path

from scenery import X, add, bezier, cross, export, length, mul, parts, proxy, sub, unit

ROCK = "Aeolian bed@21"
PAINT = {ROCK: (210, 105, 61)}
POINTS = []


def stratum(path, phase):
    rings = []
    sides = 48
    for i, (*p, radius) in enumerate(path):
        a, b = path[max(i-1, 0)], path[min(i+1, len(path)-1)]
        forward = unit(sub(b[:3], a[:3]))
        across = unit(cross(forward, X))
        along = cross(across, forward)
        ring = []
        for j in range(sides):
            angle = tau*j/sides
            ray = add(mul(along, cos(angle)), mul(across, sin(angle)))
            x, y, z = add(p, mul(ray, radius))
            flutes = sin(5*angle + .073*i + phase) + .5*cos(11*angle - .126*i)
            bedding = .83*z + .089*x - .031*y + .11*sin(.4*y)
            shelf = .068*sin(bedding) + .027*sin(3*bedding + phase)
            breakage = .052*sin(.89*x + .37*y)*cos(.6*y - .78*z)
            chip = .033*sin(2.42*x + 1.82*y + .27*z + phase)
            r = radius*(1 + .057*flutes) + shelf + breakage + chip
            ring.append(add(p, mul(ray, r)))
        rings.append(ring)
        POINTS.extend(ring)

    # Blend averaged normals with the facet normal to keep shallow chisel marks.
    normals = []
    for i, ring in enumerate(rings):
        prev, after = rings[max(0, i-1)], rings[min(i+1, len(rings)-1)]
        normals.append([unit(cross(sub(ring[(j+1) % sides], ring[j-1]),
                                   sub(after[j], prev[j]))) for j in range(sides)])
    for i in range(1, len(rings)):
        for j in range(sides):
            ids = ((i-1,j-1), (i-1,j), (i,j), (i,j-1))
            a, b, c, d = [rings[h][k] for h, k in ids]
            facet = unit(cross(sub(b,a), sub(d,a)))
            ns = [unit(add(normals[h][k], mul(facet,.32))) for h, k in ids]
            parts[ROCK].face([a,b,c,d], ns)
    parts[ROCK].face(rings[0][::-1])
    parts[ROCK].face(rings[-1])

    # The same centreline defines short overlapping cylindrical contacts.
    for a, b in zip(path[::3], path[3::3]):
        axis = sub(b[:3], a[:3])
        diameter = a[3] + b[3]
        proxy(mul(add(a[:3], b[:3]), .5), (diameter, diameter, length(axis)+.17),
              axis, True)


if __name__ == "__main__":
    stratum(list(bezier((.7,-14,-7,7.8),
        ((-1,-12,1,7.1),(-1.6,-12.1,6.1,4.2),(-.2,-8.8,10.7,4.4),30),
        ((1.2,-5.5,15.3,4.6),(2.3,-1.7,14.4,2.4),(1.6,2.1,15.8,3.2),27),
        ((.9,5.9,17.2,4.),(-1,11.8,16.9,4.6),(-1.2,12.7,11.7,5.6),27),
        ((-1.4,10.4,6.5,6.6),(.6,14.,1,5.3),(.8,14.,-7,7.6),30))), 0.)
    stratum(list(bezier((-1.4,18.3,-7,8.2),
        ((-2,18.4,3,7.7),(-3.9,18.1,8.4,5.2),(-3.1,18.,13,5.6),21),
        ((-2.3,17.9,17.6,6),(-2.2,18.3,21,3.8),(-1.9,18.7,22.7,3.9),15),
        ((-1.7,18.9,24.4,4),(-1.2,19.1,24.5,1.9),(-.8,19.1,24.8,.34),6))), 1.)
    stratum(list(bezier((1,-19,-6,9.),
        ((-4.1,-19,1,6.),(-3.2,-14,8,6.),(-2.8,-14.,11.4,4.2),24),
        ((-2.5,-14.,14.1,2.8),(-2.,-15.,14.6,2.),(-1.2,-15.,14.8,.4),9))), 3.)
    print("Local centre", [(min(c)+max(c))/2 for c in zip(*POINTS)])
    export(Path("target/sunarch.glb"), PAINT, "Tiny Throttle Solgapet sandstone")
