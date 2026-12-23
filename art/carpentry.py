#!/usr/bin/env python3
"""Painted pine joinery for Äppelbacken. The finished wall face is y=0."""
from math import cos, sin, tau, pi
from pathlib import Path
import sys

from scenery import (
    X, Y, Z, add, beam, bezier, box, cylinder, export, mul, parts, plate,
    proxy, rod, shell, tube,
)

OCHRE = "Yellow ochre@26"
WHITE = "Linseed@26"
SHADE = "Old lime@26"
SAGE = "Green earth@26"
BRASS = "Latch@10"
TAR = "Forged steel@19"
GLASS = "Blown glass@15"
WOOD = "Oiled pine@17"
ROOF = "Standing seam@19"
PALETTE = {
    OCHRE: (208, 154, 76), WHITE: (231, 220, 187), SHADE: (186, 168, 130), SAGE: (62, 94, 72),
    BRASS: (178, 131, 56), TAR: (60, 53, 43), GLASS: (31, 57, 78),
    WOOD: (137, 106, 73), ROOF: (77, 99, 81),
}
SIDES = (-1, 1)
FACADE = (X, Z, mul(Y, -1))
CROSS = (Y, Z, X)


def moulding(p, profile, finish=WHITE):
    """Mitred casing. Sections run from the reveal out to the weatherboards."""
    def rectangle(x, z, y):
        return [add(p, (x*u, y, z*v)) for u, v in ((-1,-1), (-1,1), (1,1), (1,-1))]

    a = rectangle(*profile[0])
    for section in profile[1:]:
        b = rectangle(*section)
        for i in range(4):
            parts[finish].face((b[i-1], b[i], a[i], a[i-1]))
        a = b


def sash():
    # Nominal rough opening 1150 x 1570. The panes sit 138 mm behind the face.
    moulding((0,0,0), [
        (0.532,0.738,-0.202), (0.532,0.738,-0.077),
        (0.553,0.759,0.022), (0.575,0.785,0.058),
        (0.614,0.824,0.058), (0.622,0.832,0.048),
        (0.684,0.894,0.048), (0.692,0.902,0.067),
        (0.722,0.932,0.067), (0.732,0.942,0.054),
        (0.732,0.942,-0.014),
    ])
    box(SHADE, (0,-0.185,0), (1.147,0.038,1.56))
    proxy((0,-0.138,0),(1.15,0.052,1.57))
    proxy((0,-0.048,0),(0.068,0.117,1.492))
    proxy((0,0.031,0.931),(1.529,0.182,0.144))
    for sign in SIDES:
        proxy((0.623*sign,-0.036,0.),(0.169,0.181,1.632))
        x = sign*0.266
        box(SAGE, (x,-0.148,0), (0.525,0.045,1.482))
        for j in range(-1,2):
            z = j * 0.471
            box(GLASS, (x,-0.121,z), (0.472,0.018,0.441))
            moulding((x,0,z), [
                (0.222,0.209,-0.112), (0.231,0.218,-0.093),
                (0.242,0.229,-0.091), (0.25,0.235,-0.086),
                (0.263,0.235,-0.086), (0.263,0.235,-0.149),
            ])
        for z in (-0.571,0.578):
            pin = (0.531*sign,-0.06,z)
            shell(TAR, pin, Z, [(-0.078,0.),(-0.069,0.013),(0.059,0.013),
                               (0.062,0.018),(0.077,0.013),(0.082,0.)], 8)
            box(TAR, (0.493*sign,-0.08,z), (0.084,0.01,0.035))
        # Tapered carved corbels hold up the projecting head.
        plate(SHADE, (0.664*sign,0.,0.88),
              [(0.04,-0.173),(0.082,-0.173),(0.197,-0.014),
               (0.197,0.032),(0.04,0.032)], 0.074, CROSS, bevel=0.008)
    box(WHITE, (0,-0.048,0), (0.068,0.117,1.492))
    box(SHADE, (0,0.031,0.898), (1.529,0.182,0.079))
    plate(WHITE, (0,0.,0.), [(-0.018,0.916),(0.151,0.916),(0.224,0.976),
        (0.224,1.002),(-0.018,1.002)], 1.59, CROSS, bevel=0.009)
    plate(TAR, (0,0.,0.), [(-0.029,1.005),(0.236,0.998),
        (0.236,1.011),(-0.029,1.031)], 1.626, CROSS)
    plate(WHITE, (0,0.,0.), [(-0.148,-0.891),(0.251,-0.891),
        (0.271,-0.848),(-0.148,-0.753)], 1.559, CROSS, bevel=0.009)
    proxy((0,0.116,-0.837),(1.549,0.276,0.063))


def turned_post(x):
    foot = (x, 3.064, 0)
    proxy((x,3.064,1.66),(0.155,0.155,2.4))
    box(WHITE, add(foot,(0.,0.,0.888)), (0.157,0.157,0.881))
    box(SHADE, add(foot,(0.,0.,0.525)), (0.204,0.204,0.155))
    box(WHITE, add(foot,(0.,0.,2.619)), (0.16,0.16,0.439))
    box(WHITE, add(foot,(0.,0.,2.71)), (0.217,0.217,0.084))
    shell(WHITE, foot, Z, [(1.289,0.108),(1.322,0.112),(1.349,0.076),
        (1.376,0.083),(1.407,0.079),(1.423,0.065),(1.579,0.05),
        (1.956,0.056),(2.109,0.077),(2.154,0.092),(2.197,0.092),
        (2.221,0.071),(2.245,0.074),(2.289,0.095),(2.344,0.088),
        (2.374,0.077),(2.433,0.109)], 12, True)
    for z in [1.341,2.249,2.413]:
        cylinder(SAGE,add(foot,(0.,0.,z)),Z,0.096,0.024,12)


def porch_rail(sign):
    midpoint = sign*2.72
    for z, width in [(0.549,0.112), (1.268,0.11)]:
        box(WHITE,(midpoint,3.064,z),(2.842,0.084,width))
    box(SAGE,(midpoint,3.064,1.328),(2.844,0.133,0.038))
    proxy((midpoint,3.064,0.934),(2.847,0.109,0.814))
    for j in range(13):
        x = sign*(1.493+0.203*j)
        shell(WHITE,(x,3.064,0.),Z,[
            (0.595,0.036),(0.663,0.036),(0.693,0.048),(0.717,0.043),
            (0.734,0.028),(0.821,0.034),(0.906,0.049),(0.943,0.049),
            (1.047,0.023),(1.126,0.019),(1.171,0.036),(1.237,0.036),
        ], 8, True)


def fret(x, side, depth=3.065):
    """Paired pierced brackets. The winding alternates at each half bay."""
    # A bent lower chord carries the load out from the post to the beam.
    def k(dx, z, r):
        return (x + side*dx, depth, z, r)
    tube(WHITE, bezier(k(0.048,2.074,0.043),
        (k(0.209,2.494,0.035), k(0.24,2.573,0.036), k(0.787,2.681,0.042), 12),
    ), 8)
    # Smaller curl with an open centre. The terminal bead reads against the sky.
    tube(WHITE, bezier(k(0.079,2.342,0.039),
        (k(0.214,2.43,0.027), k(0.418,2.612,0.021), k(0.187,2.632,0.029), 9),
        (k(0.116,2.639,0.024), k(0.092,2.517,0.021), k(0.181,2.526,0.018), 6),
    ), 6)
    cylinder(SAGE, (x + side*0.176,depth,2.529), Y, 0.044,0.091,9)


def fan():
    # A sunburst of narrow spindles over the central opening. The negative
    # spaces between them and the inside arc are open all the way through.
    point = (0.,3.372,2.825)
    cylinder(WHITE, point,Y,0.173,0.177,24)
    cylinder(SAGE, add(point,(0.,0.086,0.)),Y,0.128,0.028,24)
    shell(BRASS, add(point,(0.,0.106,0.)),Y,[(0.,0.067),(0.019,0.059),
        (0.034,0.036),(0.041,0.)], 12,True)
    for i in range(-5,6):
        x = i * 0.223
        z = 0.723 - abs(x)*0.43
        tip = add(point,(x,0.,z))
        beam(WHITE, point, tip, 0.039,0.037)
    for r in [0.285,0.385]:
        tube(WHITE, [(r*cos(i*pi/20),point[1]+0.021,point[2]+r*sin(i*pi/20),0.023)
                     for i in range(21)],6)
    top = (0.,3.41,3.648)
    for sign in SIDES:
        edge=(sign*1.623,3.41,2.845)
        beam(WHITE, edge, top,0.154,0.146)
        beam(SAGE, add(edge,(0.,0.081,0.)),add(top,(0.,0.081,0.)),0.052,0.047)
        # Standing-seam return into the main pitched porch roof.
        end = (0.,0.02,3.416)
        near = (0.,3.576,3.732)
        corner = (1.682*sign,3.576,2.902)
        row = [near, corner, end]
        parts[ROOF].face(row)
        parts[SHADE].face([add(p,(0.,0.,-0.032)) for p in row[::-1]])
        rod(ROOF, near, corner, 0.031,9)
        rod(ROOF, end, corner, 0.027,8)
    shell(WHITE,top,Z,[(-0.15,0.026),(-0.084,0.053),(0.031,0.069),
        (0.182,0.022),(0.204,0.051),(0.251,0.041),(0.322,0.)],10)
    proxy((0.,3.411,3.038),(2.201,0.213,0.522))
    proxy((0.,3.411,3.412),(0.791,0.213,0.416))


def door():
    moulding((0.,0.,1.623),[
        (0.763,1.172,-0.139),(0.763,1.172,0.066),(0.789,1.204,0.091),
        (0.813,1.228,0.091),(0.818,1.233,0.072),(0.911,1.311,0.072),
        (0.925,1.327,0.101),(0.952,1.361,0.089),(0.952,1.361,-0.042),
    ])
    box(SAGE, (0.,0.013,1.582),(1.541,0.056,2.367))
    box(SHADE, (0.,0.047,2.46),(1.519,0.073,0.078))
    for j in range(-2,3):
        box(GLASS,(j*0.29,0.043,2.627),(0.246,0.019,0.223))
    for sign in SIDES:
        x = sign*0.369
        for z,h in [(0.821,0.229),(1.387,0.185),(2.019,0.311)]:
            if z > 1.8:
                box(GLASS, (x,0.048,z),(0.556,0.036,2*h))
                for i in SIDES:
                    beam(SAGE,(x-i*0.266,0.082,z-h),(x+i*0.266,0.082,z+h),0.029,0.037)
            else:
                plate(SAGE,(x,0.064,z),[(-0.254,-h+0.04),(0.254,-h+0.04),
                    (0.254,h-0.04),(-0.254,h-0.04)],0.07,FACADE,bevel=0.024)
            moulding((x,0.,z),[(0.265,h-0.026,0.059),(0.287,h,0.089),
                               (0.31,h+0.021,0.084),(0.31,h+0.021,0.038)],SAGE)
        for z in [0.756,1.776,2.287]:
            cylinder(TAR, (0.733*sign,0.076,z), Z, 0.013,0.103,8)
    box(WHITE,(0.,0.064,1.458),(0.043,0.063,2.008))
    cylinder(BRASS,(0.103,0.089,1.455),Y,0.045,0.064,12)
    rod(BRASS,(0.103,0.139,1.455),(0.223,0.139,1.442),0.014)
    proxy((0.,0.039,1.568),(1.57,0.104,2.241))


def veranda():
    # Timber on stone foundations, a worn central flight of steps and a
    # standing-seam roof, leaving the full lateral flight passage open.
    box(SHADE,(0.,1.56,0.186),(8.56,3.123,0.372))
    proxy((0.,1.598,0.22),(8.601,3.196,0.44))
    for j in range(22):
        box(WOOD,(0.,0.076+0.145*j,0.403),(8.63,0.142,0.073))
    for i in range(3):
        h = (3-i)*0.11
        c = (0.,3.375+0.35*i,h*0.5)
        box(SHADE,c,(2.533,0.347,h))
        box(WOOD,add(c,(0.,0.016,h*0.5)),(2.584,0.373,0.035))
        proxy(c,(2.535,0.352,h))
    for sign in SIDES:
        porch_rail(sign)
        for slot in [1.29,4.15]:
            x = sign*slot
            turned_post(x)
            fret(x,-sign)
            if slot < 2:
                fret(x,sign)
        for i in range(9):
            c = (sign*(1.654+0.268*i),3.431,2.735)
            shell(WHITE,c,Z,[(-0.125,0.),(-0.071,0.037),(-0.04,0.034),
                (-0.033,0.016),(0.059,0.023),(0.077,0.033)],7,True)
    box(WHITE,(0.,3.069,2.733),(9.05,0.159,0.139))
    box(WHITE,(0.,3.489,2.789),(9.25,0.125,0.121))
    box(SAGE,(0.,3.553,2.817),(9.252,0.038,0.04))
    proxy((0.,3.277,2.757),(9.239,0.436,0.158))
    slope = 0.15
    tang = (0.,cos(slope),-sin(slope))
    normal=(0.,sin(slope),cos(slope))
    axes = X,tang,normal
    center = (0.,1.76,3.108)
    box(ROOF,center,(9.27,3.68,0.14),axes)
    proxy(center,(9.27,3.68,0.14),normal)
    for x in range(-12,13):
        box(ROOF,add(center,(x*0.383,0.,0.),mul(normal,0.087)),(0.024,3.656,0.056),axes)
    for x in range(-6,7):
        box(WHITE,add(center,(x*0.738,0.,0.),mul(normal,-0.121)),(0.081,3.551,0.11),axes)
    door()
    fan()


def verge():
    # Saw each board to the pitch of the roof. Leave a real opening for the
    # pair of attic sashes. The eave stands clear of the wall and the glass.
    half = 4.5
    def top(x):
        return 2.741-abs(x)*0.607
    for side in SIDES:
        for i in range(25):
            x0,x1 = sorted((side*0.18*i, side*0.18*(i+1)))
            ranges = [(0.,0.309), (1.451,None)] if i < 3 else [(0.,None)]
            for low, high in ranges:
                a = high if high is not None else top(x0)
                b = high if high is not None else top(x1)
                plate(OCHRE,(0.,-0.032,0.), [(x0,low),(x1,low),(x1,b),(x0,a)],
                      0.065,FACADE,bevel=0.004)
                h = min(a,b)-low
                box(OCHRE,(x0,0.009,low+h/2),(0.039,0.022,h))
        # Barge, cap, beaded outer moulding and a pierced lower board.
        peak = (0.,0.591,2.822)
        tip = (side*5.126,0.591,-0.295)
        beam(WHITE,peak,tip,0.17,0.226)
        for dz, width, finish in [(0.081,0.047,SHADE),(-0.095,0.027,SAGE)]:
            off = (0.,0.096,dz)
            beam(finish,add(peak,off),add(tip,off),width,width)
        rod(TAR,add(peak,(0.,0.,0.144)),add(tip,(0.,0.,0.144)),0.026,8)
        # Repeated pendant scallops milled from the lower fascia.
        for j in range(18):
            x=0.266*j+0.134
            at=(x*side,0.592,2.697-x*0.608)
            radius=0.103
            pts=[(0.13*cos(pi+i*pi/8),radius*sin(pi+i*pi/8)) for i in range(9)]
            plate(WHITE,at,pts,0.085,FACADE)
        post = (4.456*side,0.515,0.023)
        beam(WHITE, post,(4.456*side,-0.017,-0.296),0.088)
        # The carpenter turned the lower pendant and the ridge finial on the
        # same lathe. The projecting point catches a narrow rim at sunset.
        shell(WHITE,(4.894*side,0.582,-0.21),Z,[
            (-0.411,0.),(-0.329,0.036),(-0.277,0.067),(-0.24,0.064),
            (-0.214,0.029),(-0.155,0.022),(-0.107,0.036),(-0.087,0.067),
            (-0.056,0.068),(-0.036,0.047),(0.021,0.048),
        ],10,True)

    # Horizontal tie and king post. Leave the attic window below unobstructed.
    beam(WHITE,(-1.677,0.556,1.726),(1.677,0.556,1.726),0.088)
    for i in range(-4,5):
        x=i*0.29
        beam(WHITE,(0.,0.565,1.737),(x,0.565,2.74-0.61*abs(x)),0.041)
    for radius in [0.252,0.401]:
        tube(WHITE,[(radius*cos(i*pi/20),0.589,1.746+radius*sin(i*pi/20),0.026)
                    for i in range(21)],6)
    cylinder(SAGE,(0.,0.613,1.746),Y,0.132,0.117,16)
    cylinder(WHITE,(0.,0.671,1.746),Y,0.079,0.032,16)
    shell(WHITE,(0.,0.649,2.73),Z,[(-0.928,0.042),(0.141,0.042),(0.21,0.074),
        (0.273,0.077),(0.337,0.041),(0.443,0.023),(0.487,0.059),(0.517,0.055),
        (0.731,0.)],12,True)
    for row in range(14):
        half_width = half * (1-(row+0.5)/14)
        height = (row+0.5)*2.741/14
        if 0.21 < height < 1.54:
            for side in SIDES:
                proxy((side*(half_width+0.54)/2,-0.07,height),(half_width-0.54,0.148,2.741/14))
        else:
            proxy((0.,-0.07,height),(2*half_width,0.148,2.741/14))
    proxy((0.,0.558,1.723),(3.25,0.12,0.101))
    proxy((0.,0.592,2.468),(0.11,0.17,1.434))


def write(path, name):
    colours = {k:v for k,v in PALETTE.items() if k in parts}
    xyz = [(x,-nz,y) for part in parts.values() for x,y,nz,*_ in part.vertices]
    land = list(zip(*xyz))
    center = tuple(round((max(v)+min(v))/2,6) for v in land)
    print(f"{name} anchor offset {center}")
    export(path, colours, f"Tiny Throttle {name}")


if __name__ == "__main__":
    name = sys.argv[1]
    {"sash":sash,"veranda":veranda,"verge":verge}[name]()
    write(Path(f"target/{name}.glb"), name)
