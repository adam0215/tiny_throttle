#!/usr/bin/env python3
"""Ship chandler in the west pier of the gatehouse. The street is +Y."""
from math import cos, sin, pi, tau

from coast import fit
from scenery import X, Y, Z, beam, box, cylinder, plate, proxy, rod, shell, tube
from skaret import save

JADE = 'Bottle green@26'
LINEN = 'Old oil paint@26'
PITCH = 'Weathered oak@17'
STRIPE = 'Dyed canvas@4'
CLOTH = 'Sailcloth@4'
BRASS = 'Ship brass@5'
IRON = 'Black iron@19'
GLASS = 'Curved panes@29'
LAMP = 'Milk glass@2'
RED = 'Port buoy@26'
PAINT = {
    JADE: (35, 83, 79), LINEN: (232, 214, 174), PITCH: (118, 72, 40),
    STRIPE: (136, 45, 37), CLOTH: (224, 206, 164), BRASS: (192, 139, 55),
    IRON: (49, 56, 55), GLASS: (66, 92, 102), LAMP: (255, 194, 109), RED: (189, 57, 34),
}


def counter():
    box(PITCH, (0, -.54, .061), (4.22, 1.15, .122))
    box(PITCH, (0, -.54, 2.92), (4.22, 1.15, .461))
    box(JADE, (0, -.999, 1.42), (4.15, .16, 2.64))
    for x in (-2.02, -.816, 2.02):
        box(JADE, (x, -.42, 1.425), (.18, 1.28, 2.85))
        box(LINEN, (x, .237, 1.383), (.123, .052, 2.51))
        for z, w in [(.202, .241), (2.561, .228), (2.674, .29)]:
            box(PITCH, (x, .151, z), (w, .261, .127))
    for z, w, d, h, finish in [
        (2.698, 4.23, .373, .101, LINEN), (2.871, 4.182, .302, .259, JADE),
        (3.027, 4.222, .382, .062, BRASS), (3.091, 4.23, .455, .099, JADE),
    ]:
        box(finish, (0, .105, z), (w, d, h))

    # Entrance recessed behind a worn oak step with a brass kick strip.
    x = -1.411
    box(JADE, (x, -.133, 1.378), (1.053, .131, 2.521))
    box(PITCH, (x, .289, .065), (1.17, .581, .13))
    box(BRASS, (x, -.048, .216), (.934, .045, .134))
    for z, h in [(.614, .511), (1.55, 1.135), (2.389, .29)]:
        box(PITCH, (x, -.029, z), (.898, .082, h+.062))
        box(JADE if z < 1 else GLASS, (x, .029, z), (.794, .044, h))
    for off in (-.166, .166):
        box(LINEN, (x+off, .058, 1.55), (.027, .036, 1.141))
    for z in (1.362, 1.748):
        box(LINEN, (x, .058, z), (.815, .034, .032))
    for z in (.934, 1.224):
        shell(BRASS, (x-.442, 0., z), Y, [(-.039, .069), (.031, .069), (.053, .037),
              (.112, .027), (.128, .039), (.153, .021)], 10, True)
    shell(BRASS, (x-.442, .129, .913), Z, [(0., .013), (.033, .031),
          (.271, .027), (.332, .04), (.349, .019)], 12, True)
    # Applied half-round mouldings and a cast anchor in the lower panel.
    for z in (0.418, 0.804):
        rod(LINEN, (x-0.321, 0.063, z), (x+0.321, 0.063, z), 0.013, 6)
    for side in (-1, 1):
        rod(LINEN, (x+side*0.321, 0.063, 0.418), (x+side*0.321, 0.063, 0.804), 0.013, 6)
        tube(BRASS, [(x+side*u, 0.079, h, 0.014)
                     for u, h in [(0., 0.49), (0.078, 0.512), (0.14, 0.576), (0.142, 0.606)]], 7)
    rod(BRASS, (x, 0.079, 0.489), (x, 0.079, 0.701), 0.017, 8)
    rod(BRASS, (x-0.107, 0.079, 0.668), (x+0.107, 0.079, 0.668), 0.013, 8)
    tube(BRASS, [(x+0.034*cos(tau*j/10), 0.081, 0.72+0.034*sin(tau*j/10), 0.01)
                 for j in range(10)], 6, closed=True)
    proxy((x, -.536, 1.34), (1.105, 1.032, 2.68))
    proxy((x, .295, .066), (1.17, .58, .132))

    # Five facets bow out from the wall. The shelf, glass and mullions
    # follow one radius, including the two returns into the recess.
    def arc(t):
        return (.601+1.79*sin(t), -1.203+1.79*cos(t))
    points = [(-.802, -.192)] + [arc(i*.161) for i in (-5, -3, -1, 1, 3, 5)] + [(2.004, -.192)]
    for a, b in zip(points, points[1:]):
        x1, y1 = a
        x2, y2 = b
        dx, dy = x2-x1, y2-y1
        length = (dx*dx+dy*dy)**.5
        u, v = (dx/length, dy/length, 0), (-dy/length, dx/length, 0)
        x, y = (x1+x2)/2, (y1+y2)/2
        for z, d, h, finish in [(.348, .142, .693, JADE), (.624, .204, .091, LINEN),
                                 (.692, .223, .076, PITCH), (1.654, .016, 1.883, GLASS),
                                 (2.234, .082, .05, LINEN), (2.603, .234, .165, JADE)]:
            box(finish, (x, y, z), (length+.01, d, h), (u, v, Z))
        if length > .4:
            for z, w, h, d, finish in [(.335, .395, .339, .089, PITCH),
                                        (.335, .355, .293, .103, JADE)]:
                box(finish, (x+d*v[0], y+d*v[1], z), (w, .02, h), (u, v, Z))
    for x, y in points[1:-1]:
        cylinder(LINEN, (x, y, 1.654), Z, .043, 1.921, 12)
        for z in (.789, 2.48):
            cylinder(BRASS, (x, y, z), Z, .057, .093, 12)
    box(PITCH, (.56, -.03, .635), (2.51, .768, .112))
    proxy((.604, -.441, 1.343), (2.937, 1.285, 2.686))
    proxy((.605, .286, 1.318), (2.151, .664, 2.636))
    proxy((0, -.322, 2.909), (4.22, 1.224, .485))


def provisions():
    # A model sloop on a brass pedestal, between two coils of tarred line.
    box(PITCH, (.59, .183, .721), (.594, .26, .059))
    for x in (.438, .741):
        shell(BRASS, (x, .183, .749), Z,
              [(0., .067), (.024, .053), (.061, .031), (.109, .047)], 10)
    fit("sloop", (.59, .183, .831), (PITCH, STRIPE, BRASS, CLOTH))

    box(PITCH, (.59, -.611, 1.426), (2.676, .563, .079))
    for j in range(7):
        x = -.441+j*.354
        for z in (1.49, 1.983):
            if j in (0, 2, 5) and z < 1.5:
                fit("beacon", (x, -0.481, 1.466), (STRIPE if j == 2 else IRON, CLOTH, BRASS))
                continue
            if j in (2, 3) and z > 1.5:
                continue
            r = .083+.043*(.5+.5*cos(j*3.707+z))
            shell(RED if j % 3 == 2 else LINEN, (x, -.443, z), Z,
                  [(0, .06), (.056, r), (.224, .8*r), (.272, .042), (.31, .035)], 10)
            cylinder(BRASS, (x, -.443, z+.139), Z, .98*r, .041, 10)
    box(PITCH, (.59, -.611, 1.933), (2.676, .563, .054))
    for i, x in enumerate((-.182, 1.411)):
        for j in range(4+i):
            cylinder(PITCH, (x, -.024, .758+j*.113), Z, .231-.011*(j%3), .119, 18)
        for z in (1.314, 1.349):
            cylinder(BRASS, (x, -.024, z-.114*(1-i)), Z, .239, .035, 18)
    for x in (-.16, 1.305):
        rod(IRON, (x, -.131, 2.77), (x, -.131, 2.389), .015)
        shell(BRASS, (x, -.131, 2.277), Z, [(0, .171), (.108, .074), (.161, .044)], 16)
        cylinder(LAMP, (x, -.131, 2.26), Z, .122, .036, 16)


def canvas():
    # Quarter-elliptical canopy. The hanging valance is cut to each stripe.
    n, width = 17, 3.03
    start, stripe = -1.037, width/n
    for i in range(n):
        paint = STRIPE if i % 2 == 0 else CLOTH
        x = start + (i+.5)*stripe
        for j in range(8):
            u, v = j*pi/16, (j+1)*pi/16
            p = (x, .163+1.109*sin(u), 2.361+.611*cos(u))
            q = (x, .163+1.109*sin(v), 2.361+.611*cos(v))
            length = ((q[1]-p[1])**2+(q[2]-p[2])**2)**.5
            c, s = (q[1]-p[1])/length, (p[2]-q[2])/length
            box(paint, (x, (p[1]+q[1])/2, (p[2]+q[2])/2), (stripe, length+.006, .021),
                (X, (0,c,-s), (0,s,c)))
        r = stripe/2
        arc = [(r*cos(j*pi/8), -.095-r*sin(j*pi/8)) for j in range(9)]
        plate(paint, (x, 1.27, 2.362), arc[::-1] + [(r, 0), (-r, 0)], .022, (X, Z, (0,-1,0)))
    for x in (start, start+width):
        tube(IRON, [(x, .163+1.109*sin(i*pi/20), 2.361+.611*cos(i*pi/20), .022)
                    for i in range(11)], 8)
        rod(IRON, (x, .234, 2.142), (x, 1.27, 2.357), .018)
    proxy((.477, .914, 2.483), (width, .744, .465))
    proxy((.477, .536, 2.851), (width, .716, .272))


def wheel():
    # Hung perpendicular to the window so it reads coming up the lane.
    x, y, z = -1.83, .913, 2.417
    beam(IRON, (x,.171,3.027), (x,1.399,3.027), .048)
    rod(IRON, (x,.197,2.664), (x,.635,3.029), .024)
    for side in (-1, 1):
        rod(BRASS, (x,y+side*.189,3.036), (x,y+side*.189,2.666), .014)
    for dx, r, finish in [(0, .045, PITCH), (-.034, .009, BRASS), (.034, .009, BRASS)]:
        tube(finish, [(x+dx, y+.314*cos(i*tau/32), z+.314*sin(i*tau/32), r)
                      for i in range(32)], 8, closed=True)
    cylinder(PITCH, (x,y,z), X, .088, .102)
    cylinder(BRASS, (x,y,z), X, .062, .119)
    for i in range(8):
        d = (0, cos(i*pi/4+.181), sin(i*pi/4+.181))
        shell(PITCH, (x,y,z), d, [(.062,.031), (.127,.029), (.196,.017), (.313,.025),
                                   (.374,.017), (.404,.025), (.453,.02), (.462,.005)], 8)
        rod(BRASS, (x,y+.36*d[1],z+.36*d[2]), (x,y+.38*d[1],z+.38*d[2]), .027)
    proxy((x, y, z), (.113, .868, .874))


def lantern():
    # Copper cowl, tapered milk glass and cage, hung from the end pilaster.
    x, y = -2.037, .451
    rod(IRON, (x, .11, 2.45), (x, .521, 2.45), .025)
    rod(IRON, (x, .171, 2.251), (x, .421, 2.45), .019)
    rod(IRON, (x, y, 2.301), (x, y, 2.49), .025)
    shell(BRASS, (x, y, 2.181), Z, [(0, .188), (.036, .199), (.15, .043)], 8)
    shell(LAMP, (x, y, 1.86), Z, [(0, .089), (.31, .144)], 8)
    for i in range(4):
        a = i*pi/2 + pi/4
        rod(IRON, (x+.099*cos(a), y+.099*sin(a), 1.849),
            (x+.152*cos(a), y+.152*sin(a), 2.188), .014)
    shell(IRON, (x, y, 1.812), Z, [(-.041, .026), (.028, .102), (.062, .118)], 8)


if __name__ == '__main__':
    counter()
    provisions()
    canvas()
    wheel()
    lantern()
    save('handel', PAINT)
