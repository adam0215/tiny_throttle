"""Fair curves for the three West Coast boats. X points forward, Z=0 at rest.

Sample the stem, bilge and sheer from the same cubic station lines. Clinker
laps, cap rails, frames and the tapered collision runs all follow this line.
"""
from math import cos, sin, tau
from pathlib import Path

from coast import fit
from scenery import (
    X, Y, Z, add, beam, bezier, box, cross, cylinder, export, loft, mul, parts,
    plate, proxy, rod, shell, sub, tube, unit,
)

HULL, CREAM, BLACK, COPPER = "Hull@26", "Linen@4", "Tar@7", "Copper oxide@19"
TEAK, OAK, SEA, RAIL = "Teak@17", "Oak@17", "Aquamarine@4", "Alloy@10"
GLASS, ROPE, RED, LAMP = "Glass@15", "Hemp@17", "Safety@4", "Lantern@2"
NAVY, NET = "Canvas@4", "Twine@7"
WINDOW = "Bridge@29"
PAINT = {
    HULL: (29, 89, 92), CREAM: (238, 226, 203), BLACK: (30, 30, 32),
    COPPER: (145, 53, 32), TEAK: (145, 79, 45), OAK: (204, 157, 96),
    SEA: (67, 144, 145), RAIL: (179, 179, 168), GLASS: (35, 83, 96),
    ROPE: (186, 152, 108), RED: (238, 82, 28), LAMP: (243, 204, 129),
    NAVY: (30, 56, 84), NET: (45, 99, 78),
    WINDOW: (31, 78, 88),
}


def breadths(length, beam_, transom):
    # Narrow double ender, full stern cutter or a fine sailing hull.
    rear = 0.94 if transom else 0.54
    for x, y in bezier(
        (-1., transom or 0.016),
        ((-0.987 if transom else -0.91, rear), (-0.62, 1.01), (-0.21, 1.), 11),
        ((0.24, 0.99), (0.50, 0.86), (0.76, 0.49), 9),
        ((0.87, 0.324), (0.99, 0.043), (1., 0.012), 7),
    ):
        yield x * length / 2, y * beam_ / 2


def hull(length, beam_, draft, freeboard, transom, sheer, deck, clinker=False):
    stations = list(breadths(length, beam_, transom))

    def section(x, half, side):
        t = 2*x/length
        z = freeboard + sheer * (t*t + 0.46*t**3)
        flare = (max(0., t)**3 - 0.69*max(0., -t)**4) * beam_
        # Close up the keel at both ends. The painted boot line stays level.
        def at(h, k, dx):
            return x + dx * flare, side * half * k, h

        yield at(-draft, 0.12, -0.309), COPPER
        yield at(-draft * 0.89, 0.47, -0.271), COPPER
        yield at(-draft * 0.64, 0.737, -0.202), COPPER
        yield at(-draft * 0.29, 0.88, -0.141), COPPER
        yield at(0.049, 0.934, -0.095), COPPER
        yield at(0.079, 0.943, -0.088), CREAM
        for n in range(1, 5 if clinker else 3):
            v = n / (4 if clinker else 2)
            h = 0.079 + (z - 0.12)*v
            k = 0.943 + 0.057 * (1-(1-v)**2)
            yield at(h, k, -0.088*(1-v)), HULL
            if clinker:
                yield at(h + 0.008, k-0.024, -0.088*(1-v)), TEAK
        w = 0.044 if clinker else 0.033
        yield at(z, 1.01, 0.), HULL
        yield at(z+0.009, 1.017, 0.), TEAK if clinker else CREAM
        yield at(z+w, 1.017, 0.), TEAK if clinker else CREAM
        yield at(z+w, 0.936, 0.), OAK if clinker else CREAM
        yield at(z-0.027, 0.936, 0.), TEAK
        yield at(deck, 0.866, -0.039), OAK if clinker else SEA

    halves = []
    for side in (-1, 1):
        strips = [list(section(x,y,side)) for x,y in stations]
        halves.append(strips)
        for i, (a,b) in enumerate(zip(strips,strips[1:])):
            for j in range(1,len(a)):
                def normal(k):
                    left, right = strips[max(0,k-1)], strips[min(len(strips)-1,k+1)]
                    v = sub(strips[k][j][0], strips[k][j-1][0])
                    return mul(unit(cross(v,sub(right[j][0],left[j][0]))),side)
                u,v = normal(i), normal(i+1)
                corners = (a[j-1][0], a[j][0], b[j][0], b[j-1][0])
                parts[a[j][1]].face(corners[::side], (u,u,v,v)[::side])
        # Each bent rib sits on the floor and turns up under the gunwale.
        for seg in strips[2:-2:2]:
            a,b = seg[-1][0],seg[-2][0]
            if not clinker and abs(a[1]) < 0.21 * beam_:
                continue
            rod(TEAK if clinker else SEA, a, b, beam_*0.011, 6)
        if not clinker:
            tube(BLACK, [(*add(seg[-6][0], (0., side*0.024,-0.076)), 0.053) for seg in strips], 8)
    port, starboard = halves
    for i in range(1,len(stations)):
        for j,mat,sign in [(-1,OAK if clinker else TEAK,1),(0,COPPER,-1)]:
            parts[mat].face([port[i-1][j][0],port[i][j][0],starboard[i][j][0],starboard[i-1][j][0]][::sign])
    for end, sign in [(0,-1),(-1,1)]:
        a,b = port[end],starboard[end]
        for j in range(1,len(a)):
            parts[a[j][1]].face([a[j-1][0], b[j-1][0], b[j][0], a[j][0]][::sign])
    # Taper the crash volume along the bulb, maintaining an open cockpit.
    for i,j in [(0,2),(2,5),(5,8),(8,15),(15,18),(18,21),(21,24),(24,27)]:
        x = (stations[i][0]+stations[j][0])*0.5
        width = stations[(i+j)//2][1]+stations[(i+j+1)//2][1]
        run = stations[j][0]-stations[i][0]
        proxy((x,0.,0.5*(deck-draft)),(run,width*0.953,draft+deck))
        h = freeboard + sheer * (2*x/length)**2
        for sign in (-1,1):
            proxy((x,sign*0.464*width,(deck+h)*0.5),(run,0.091*beam_,h-deck))
    return stations


def ring(p, axis, radius, thickness, mat, count=20):
    curve = [(thickness*sin(tau*i/8),radius+thickness*cos(tau*i/8)) for i in range(9)]
    shell(mat,p,axis,curve,count,True)


def line(a,b,sag,radius,mat=ROPE):
    tube(mat,[(*add(mul(a,1-t),mul(b,t),(0.,0.,-4*sag*t*(1-t))),radius)
              for t in (0., 0.2, 0.4, 0.6, 0.8, 1.)],6)


def thwarts():
    stations = hull(4.5, 1.678, 0.31, 0.395, 0., 0.16, 0.086, True)
    for x,w in [(-1.11,1.12),(-0.15,1.414),(0.936,1.148)]:
        plate(OAK,(x,0,0.324),[(-0.14,-w/2),(0.14,-w/2),(0.14,w/2),(-0.14,w/2)],
              0.052,bevel=0.012,edge=TEAK)
        for sign in (-1,1):
            beam(TEAK,(x,sign*w*0.466,0.096),(x,sign*w*0.48,0.31),0.056,0.088)
            for dx in (-0.079, 0.079):
                cylinder(RAIL, (x+dx, sign*w*0.46, 0.354), Z, 0.014, 0.012, 6)
        proxy((x,0.,0.32),(0.279,w,0.06))
    for i in range(-3,4):
        box(TEAK,(0.,0.131*i,0.091),(3.25-0.24*abs(i),0.01,0.013))
    for side in (-1,1):
        direction = unit((2.617, -0.273*side, 0.028))
        across = unit(cross(Z, direction))
        fit("oar", (-1.044, side*0.417, 0.374), (OAK, TEAK, NAVY),
            (direction, across, cross(direction, across)))
        # Copper roves lock the strakes to their ribs. Follow the actual
        # flared plank edges instead of nailing through an imaginary box.
        for x, half in stations[4:-4:3]:
            t = x/2.25
            sheer = 0.395 + 0.16*(t*t + 0.46*t**3)
            flare = (max(0., t)**3 - 0.69*max(0., -t)**4) * 1.678
            for v in (0.25, 0.5, 0.75):
                y = half*(0.943+0.057*(1.-(1.-v)**2))
                p = (x-0.088*(1.-v)*flare, (y+0.002)*side, 0.068+(sheer-0.12)*v)
                cylinder(COPPER, p, Y, 0.009, 0.008, 5)
        ring((-0.41,side*0.839,0.482),Y,0.054,0.012,RAIL,12)
        rod(RAIL,(-0.41,side*0.839,0.421),(-0.41,side*0.839,0.462),0.011,6)
        p = (-0.77,side*0.925,0.202)
        shell(CREAM,p,Z,[(-0.164,0.012),(-0.123,0.077),(0.092,0.077),(0.154,0.025)],10,True)
        shell(NAVY, p, Z, [(-0.165, 0.), (-0.163, 0.025), (-0.138, 0.061)], 10)
        shell(NAVY, p, Z, [(0.113, 0.065), (0.152, 0.037), (0.176, 0.023), (0.176, 0.)], 10)
        rod(NAVY,add(p,(0.,0.,0.133)),(-0.81,side*0.795,0.461),0.017,6)
    # One continuous laid line with a loose tail over the bottom boards.
    coil = [(-0.949, -0.076, 0.121, 0.017), (-0.821, 0.207, 0.129, 0.017)]
    for j in range(51):
        a = 0.391*tau-j*tau/15
        r = 0.214-0.001*j+0.017*cos(2*a)
        coil.append((-0.582+r*cos(a), 0.021+r*sin(a), 0.117+j*0.0022, 0.017))
    tube(ROPE, coil, 5)
    plate(OAK, (1.953, 0., 0.572), [(-0.181, -0.23), (0.218, -0.036),
          (0.218, 0.036), (-0.181, 0.23)], 0.041, bevel=0.009, edge=TEAK)
    fit("knap", (1.893, 0., 0.589), (RAIL, NAVY, RAIL),
        (mul(X, 0.526), mul(Y, 0.526), mul(Z, 0.526)))
    ring((2.196,0.,0.618),Y,0.05,0.014,RAIL,12)


def save(name):
    used = {k:v for k,v in PAINT.items() if parts[k].indices}
    export(Path('target') / (name+'.glb'),used,'Frottle / '+name)


if __name__ == '__main__':
    thwarts()
    save('snipa')
