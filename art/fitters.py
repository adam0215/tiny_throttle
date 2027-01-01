#!/usr/bin/env python3
"""A fitter's bench in the plate shop. Metres, facing the negative Y axis."""
from math import cos, sin, tau
from pathlib import Path
from random import Random
import sys

from finish import Decals
from scenery import (
    X, Y, Z, add, beam, bezier, box, cylinder, export, loft, mul, plate,
    parts, proxy, rod, shell, sub, tube, unit,
)

GREEN, RIM, FEET = "Pressed steel@4", "Bare edges@10", "Black enamel@7"
BOARD, VISE, IRON = "Beech@17", "Blue cast iron@4", "Oiled steel@19"
RED, PAPER, GLOW = "Vermilion@4", "Ivory@4", "Bulb@2"
PAINT = {
    GREEN: (55, 107, 96), RIM: (176, 175, 158), FEET: (32, 34, 32),
    BOARD: (169, 122, 76), VISE: (47, 90, 129), IRON: (68, 61, 54),
    RED: (185, 67, 39), PAPER: (231, 221, 193), GLOW: (255, 213, 147),
}
FRONT = (X, Z, mul(Y, -1))
RNG = Random(147)


def worktop(mat, p, a, b, h, nx, ny, u=X, v=Y):
    """Split only the working face to catch the task light and contact shade."""
    at = lambda i, j, z: add(p, mul(u, a*(i/nx-.5)), mul(v, b*(j/ny-.5)), mul(Z,z))
    for i in range(nx):
        for j in range(ny):
            parts[mat].face([at(i+dx,j+dy,h) for dx,dy in ((0,0),(1,0),(1,1),(0,1))])
    corners = [(0,0),(nx,0),(nx,ny),(0,ny)]
    for i,c in enumerate(corners):
        d = corners[i-1]
        parts[mat].face((at(*d,0),at(*c,0),at(*c,h),at(*d,h)))
    parts[mat].face([at(*c,0) for c in reversed(corners)])


def cabinet():
    for x in (-.99, .99):
        for y in (-.309, .309):
            box(GREEN, (x,y,.437), (.082,.078,.79))
            box(IRON, (x,y,.047), (.098,.099,.063))
            box(FEET, (x,y,.012), (.108,.108,.024))
            proxy((x,y,.41), (.088,.084,.82))
        box(GREEN, (x,0,.186), (.084,.606,.072))
        box(GREEN, (x,0,.782), (.092,.64,.088))
        for y in (-.311,.308):
            for z in (.183,.779):
                cylinder(RIM, (x+(.043 if x>0 else -.043),y,z), X, .015,.012,6)
    box(IRON, (0,0,.21), (1.983,.592,.038))
    box(GREEN, (0,-.31,.203), (1.962,.04,.063))
    proxy((0,0,.21), (1.983,.615,.054))
    for y in (-.292,.292):
        box(GREEN, (0,y,.775), (2.062,.087,.113))
    # Shallow drawers with folded lips, riveted pull handles and paper labels.
    box(GREEN, (-.59,0,.485), (.698,.65,.543))
    box(FEET, (-.59,-.321,.473), (.657,.018,.475))
    proxy((-.59,0,.481), (.698,.676,.548))
    for i, (z,h) in enumerate(((.319,.148),(.444,.092),(.545,.092),(.646,.092))):
        x = -.59
        y = -.354 if i != 2 else -.376
        plate(GREEN, (x,y+.018,z), [(-.316,-h/2),(.316,-h/2),(.316,h/2),(-.316,h/2)],
              .041, FRONT, bevel=.006)
        box(IRON,(x,y-.002,z),(.23,.012,.044))
        box(RIM,(x,y-.032,z+.01),(.208,.018,.021))
        for sign in (-1,1):
            box(RIM,(x+sign*.095,y-.019,z+.006),(.016,.038,.03))
        box(RIM,(x+.221,y-.005,z),(.122,.013,.047))
        box(PAPER,(x+.221,y-.012,z),(.102,.006,.031))
        for j in range(3):
            w = RNG.uniform(.036,.079)
            box(IRON,(x+.179+w*.5,y-.016,z+.008-j*.007),(w,.004,.003))
    # A few gasket boxes in the shelf. Keep the centre clear.
    for j in range(2):
        p = (.61+.031*j,.068-.063*j,.29+.122*j)
        box(RED if j else VISE,p,(.469,.371,.12))
        box(IRON,add(p,(0,0,.047)),(.48,.382,.018))
        box(PAPER,add(p,(.031,-.187,0)),(.215,.006,.063))
        end = Decals(add(p,(.031,-.192,0)),X,Z)
        end.stencil(IRON,(.036,.001),"12" if j else "04",.041)
        for i in range(5):
            end.stripe(IRON,-.086+i*.011,0,.005,.041)
    proxy((.62,.04,.351),(.488,.413,.244))
    # The grain follows the length of the five laminated boards.
    for j in range(5):
        y = .168*(j-2)
        worktop(BOARD,(0,y,.822),2.276,.166,.096,36,3)
    proxy((0,0,.863),(2.276,.838,.115))
    # Dings, scorches and old oil rings.
    top = Decals((0,0,.921),X,Y)
    for _ in range(44):
        top.wear(IRON,RNG,RNG.uniform(-1.06,1.06),RNG.uniform(-.389,.385),
                 RNG.uniform(.012,.148),RNG.uniform(.003,.018),vertices=5,
                 angle=RNG.uniform(-.61,.39))
    for x in (-.987,.987):
        for y in (-.31,.32):
            cylinder(IRON,(x,y,.92),Z,.021,.005,8)
            cylinder(RIM,(x,y,.925),Z,.014,.009,6)


def vise():
    p = (-.787,-.239,.918)
    point = lambda x,y,z: add(p,(x,y,z))
    cylinder(IRON,point(0,0,.013),Z,.148,.029,18)
    shell(VISE,p,Z,[(.023,.124),(.042,.122),(.066,.091),(.122,.084),(.128,.065)],
          14,True)
    for j in range(4):
        angle = tau*(j+.48)/4
        cylinder(RIM,point(.122*cos(angle),.122*sin(angle),.036),Z,.018,.021,6)
    # Sliding jaw, fixed jaw and replaceable hardened inserts.
    cylinder(RIM,point(0,-.087,.116),Y,.046,.388,12)
    cylinder(VISE,point(0,-.035,.119),Y,.067,.247,12)
    for y,sign in ((-.058,1),(-.214,-1)):
        loft(VISE,point(0,y,0),[(.084,.055,.041,0),(.139,.061,.049,0),
                              (.182,.086,.04,-sign*.011),(.211,.089,.033,-sign*.018)],.012)
        box(RIM,point(0,y-.046*sign,.211),(.183,.016,.043))
        for x in (-.07,.07):
            cylinder(IRON,point(x,y-.055*sign,.211),Y,.007,.006,6)
    shell(IRON,point(0,-.289,.117),Y,[(-.013,0),(-.011,.036),(.003,.043),(.051,.042)],12)
    for sign in (-1,1):
        knob = point(.036*sign,-.274,.117+.123*sign)
        rod(RIM,point(0,-.274,.117),knob,.009,9)
        cylinder(RIM,knob,(.036,0,.123),.017,.027,9)
    proxy(point(0,-.084,.107),(.204,.374,.219))


def lamp():
    # Articulated arm with the return cord tied around the elbow.
    p = (.718,.263,.922)
    cylinder(IRON,add(p,(0,0,.021)),Z,.099,.043,15)
    p = add(p,(0,0,.072))
    elbow = (1.011,.215,1.426)
    neck = (.578,.022,1.617)
    for o in (p,elbow,neck):
        cylinder(RED,o,Y,.045,.082,12)
        cylinder(RIM,o,Y,.017,.103,6)
    for offset in (-.022,.022):
        for a,b in ((p,elbow),(elbow,neck)):
            beam(IRON,add(a,(0,offset,0)),add(b,(0,offset,0)),.019,.025)
    tube(FEET,bezier((.818,.412,.308,.008),
         ((.806,.51,.897,.008),(.677,.292,.831,.008),(*p,.008),9),
         ((.791,.263,1.286,.008),(1.189,.327,1.471,.008),(*elbow,.008),8),
         ((.827,.114,1.416,.008),(.566,-.063,1.7,.008),(*neck,.008),9)),6)
    outward = unit((-.46,-.209,-1))
    # Both sides of the drawn reflector, with a bright rolled rim.
    shell(RED,neck,outward,[(.012,0),(.013,.052),(.087,.054),
                             (.12,.087),(.156,.121),(.203,.133),(.211,.132)],18,True)
    shell(PAPER,neck,outward,[(.208,.128),(.154,.114),(.089,.048),(.088,0)],18,True)
    shell(RIM,neck,outward,[(.204,.137),(.216,.136),(.216,.126),(.205,.125)],18)
    shell(GLOW,neck,outward,[(.092,.024),(.141,.036),(.186,.041),(.206,.031),
                              (.218,0)],12,True)
    proxy((.566,.005,1.512),(.248,.229,.226))
    proxy((.865,.24,1.21),(.089,.089,.494),(.293,-.048,.432))


def drawing():
    # A lines plan pinned down by the rolled copy and a carpenter's pencil.
    a = -.119
    u,v = (cos(a),sin(a),0),(-sin(a),cos(a),0)
    p = (.046,-.024,.926)
    worktop(PAPER,add(p,(0,0,-.003)),.782,.456,.005,15,9,u,v)
    ink = Decals(add(p,(0,0,.005)),u,v)
    for s in (-1,1):
        ink.stripe(VISE,.375*s,0,.0025,.431)
        ink.stripe(VISE,0,.213*s,.75,.0025)
    ink.stripe(VISE,0,.032,.676,.0025)
    for i in range(-7,8):
        x = i*.043
        y = .106*(1-(abs(i)/8)**3)
        ink.stripe(VISE,x,.032,.0025,2*y+.023)
        for side in (-1,1):
            for r in (.64,1.):
                end = .106*(1-(abs(i+1)/8)**3)
                # Join the ordinates with a sloping stroke.
                left = .032+side*y*r
                right = .032+side*end*r
                ink.patch(VISE, ((x,left-.0016),(x+.043,right-.0016),
                                 (x+.043,right+.0016),(x,left+.0016)))
    ink.stencil(VISE,(.288,-.169),"147",.043)
    for j in range(3):
        ink.stripe(VISE,-.185,-.152-j*.012,.353-j*.048,.004)
    roll = (.153,.274,.965)
    direction = unit((1,.069,0))
    shell(PAPER,roll,direction,[(-.425,.028),(-.425,.046),(.425,.046),
                                 (.425,.028),(-.425,.028)],14)
    cylinder(IRON,roll,direction,.048,.036,14)
    # Rest the hexagonal pencil on the drawing. The lead lies on the
    # same axis as the lacquer and the exposed cedar.
    butt, tip = (-.316,-.181,.936),(-.104,-.139,.936)
    vec = unit(sub(tip, butt))
    rod(RED,butt,tip,.009,6)
    shell(BOARD,tip,vec,[(0,.009),(.022,.002)],6)
    rod(IRON,add(tip,mul(vec,.021)),add(tip,mul(vec,.026)),.002,6)


if __name__ == "__main__":
    cabinet()
    vise()
    lamp()
    drawing()
    dest = Path(sys.argv[1]) if len(sys.argv)>1 else Path("target/fitters.glb")
    export(dest, PAINT, "Tiny Throttle shipyard fitting bench")
