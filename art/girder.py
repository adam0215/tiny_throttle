#!/usr/bin/env python3
"""A nine metre castellated crane span. Full-depth openings and radius returns."""
from math import cos, sin, tau, pi
from pathlib import Path
from random import Random
import sys

from finish import Decals
from scenery import (
    X, Y, Z, add, box, cylinder, export, mul, parts, plate, proxy,
    rod, shell,
)

ENAMEL = "Shell@4"
STEEL = "Steel@10"
BACK = "Weld@19"
CHIP = "Rust streak@4"
PALE = "Worn margins@10"
GUARD = "Safety yellow@4"
RUBBER = "Seal@7"
IVORY = "Transfer@4"
PAINT = {
    ENAMEL: (222,127,23), STEEL: (87,91,82), BACK: (142,76,45),
    CHIP: (124,71,38), PALE: (181,165,128), GUARD: (248,174,49),
    RUBBER: (47,42,38), IVORY: (241,219,169),
}
rng = Random(4534)


def corner(w,h,r,j,i):
    a = (pi/2)*(i/4+j)
    return ((1 if j in [0,3] else -1)*(w-r)+r*cos(a),
            (1 if j<2 else -1)*(h-r)+r*sin(a))


def ring(x, halfwidth, rise, corner_radius, depth):
    return [(x+u,depth,v) for j in range(4) for i in range(5)
            for u,v in [corner(halfwidth,rise,corner_radius,j,i)]]


def join(a,b,mat,reverse=False):
    for i in range(len(a)):
        face = (a[i-1],a[i],b[i],b[i-1])
        parts[mat].face(face[::-1] if reverse else face)


def bay(x):
    # The outer edge of each module meets the next on a straight weld.
    # An inward rolled collar blends into the vertical load-carrying web.
    for sign in (-1,1):
        a = ring(x,1.125,.827,.035,sign*.074)
        for width,z,r,depth,mat in [
                (.931,.567,.312,.074,ENAMEL),(.898,.528,.292,.106,GUARD),
                (.874,.504,.262,.111,GUARD),(.857,.49,.249,.103,PALE),
                (.839,.469,.241,.077,STEEL),(.839,.469,.241,0,BACK)]:
            b = ring(x,width,z,r,sign*depth)
            join(a,b,mat,sign>0)
            a = b
        mark = Decals((x,sign*.082,0),mul(X,-sign),Z)
        for _ in range(6):
            mark.wear(CHIP,rng,rng.uniform(-.951,.951), rng.uniform(-.754,-.681),
                      rng.uniform(.033,.162),rng.uniform(.066,.211),vertices=7)

    # Proxies leave an actual opening, including its four radiused corners.
    for sign in (-1,1):
        proxy((x,0,sign*.635),(2.25,.148,.329))
        for side in (-1,1):
            proxy((x+side*.844,0,sign*.41),(.161,.182,.123))
            proxy((x+side*.771,0,sign*.452),(.122,.182,.071))


def splice(x):
    for sign in (-1,1):
        axes = (mul(X,-sign),Z,mul(Y,sign))
        p = (x,sign*.169,0)
        plate(BACK,p,[(-.138,-.796),(.138,-.796),(.149,-.653),(.149,.651),
                      (.132,.796),(-.132,.796),(-.149,.651),(-.149,-.653)],
              .223,axes,bevel=.021,lip=PALE)
        for dz in [-.535,-.379,.379,.535]:
            cylinder(STEEL,add(p,(0,.127*sign,dz)),Y,.039,.066,6)
        for direction in [-1,1]:
            # Gussets return onto the rolled edge rather than ending on a face.
            a = mul(Y,sign)
            b = mul(Z,direction)
            plate(ENAMEL,(x,0,0),[(.219,.532),(.406,.783),(.406,.827),(.219,.827)],
                  .092,(a,b,mul(X,sign*direction)),bevel=.019,edge=GUARD)
    proxy((x,0,0),(.31,.548,1.632))


def rail(sign):
    corners = [(-4.5,-.436),(-4.444,-.511),(4.441,-.511),(4.5,-.441),
               (4.5,.436),(4.444,.511),(-4.436,.511),(-4.5,.427)]
    plate(GUARD, (0,0,sign*.862), corners,.157,bevel=.026,edge=ENAMEL,lip=GUARD)
    box(BACK,(0,0,sign*.765),(8.992,.557,.102))
    proxy((0,0,sign*.865),(9.,1.02,.246))
    # Top and bottom stringers sit on the flange with a separate running strip.
    if sign>0:
        box(STEEL,(0,0,.957),(8.994,.127,.072))
        box(PALE,(0,0,1.011),(8.998,.176,.041))
    else:
        for xx in [-3.881,3.881]:
            for y in [-.337,.337]:
                cylinder(RUBBER,(xx,y,-.951),Z,.059,.069,7)
        box(STEEL,(0,0,-.979),(8.921,.284,.077))
    for side in (-1,1):
        face = Decals((0,side*.517,sign*.861),mul(X,-side),Z)
        for i in range(18):
            face.wear(BACK,rng,rng.uniform(-4.387,4.399),0,
                      rng.uniform(.083,.271),.084,vertices=5)


if __name__ == "__main__":
    for i in range(4):
        bay(-3.375+i*2.25)
    for x in [-2.25,0,2.25]:
        splice(x)
        proxy((x,0,0),(.568,.217,1.59))
    for sign in (-1,1):
        rail(sign)
        x = sign*4.388
        box(ENAMEL,(x,0,0),(.221,.764,1.57))
        proxy((x,0,0),(.222,.746,1.571))
        for y in [-.4,.4]:
            card = Decals((x,y,0),mul(X,-1 if y>0 else 1),Z)
            for i in range(5):
                card.stripe(IVORY,0,-.342+i*.176,.112,.058,slant=.074)
    dest = Path(sys.argv[1]) if len(sys.argv)>1 else Path("target/girder.glb")
    export(dest, PAINT, "Tiny Throttle castellated crane girder")
