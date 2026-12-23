#!/usr/bin/env python3
"""A rolled steel shop light with a projecting vent and one repaired bay."""
from math import cos, sin
from pathlib import Path
from random import Random
import sys

from finish import Decals
from scenery import (
    X, Y, Z, add, beam, box, cylinder, export, mul, parts, plate, proxy,
    rod, tube,
)

ENAMEL = "Iron oxide@19"
STEEL = "Steel@10"
BACK = "Weld@19"
CHIP = "Rust trail@4"
PALE = "Worn margins@10"
GLASS = "Shop glass@29"
GREEN = "Frosted glass@15"
RUBBER = "Seal@7"
IVORY = "Transfer@4"
PAINT = {
    ENAMEL: (58,92,87), STEEL: (76,89,82), BACK: (123,72,48),
    CHIP: (124,71,38), PALE: (181,165,128), GLASS: (31,78,88),
    GREEN: (83,106,108), RUBBER: (47,42,38), IVORY: (241,219,169),
}
rng = Random(1977)


def sash(p, width, height, pitch, mat):
    """The pivot axis follows X and stays aligned with the upper catch."""
    u = X
    v = (0,cos(pitch),sin(pitch))
    w = (0,-sin(pitch),cos(pitch))
    axes = (u,v,w)
    center = add(p,mul(w,-height*.5))
    if mat == GLASS:
        # A single physical pane. Inside and outside reflections run in
        # separate passes, so an enclosing box would double the absorption.
        parts[mat].face([add(center,mul(u,a*width),mul(w,b*height))
                         for a,b in [(-.5,-.5),(.5,-.5),(.5,.5),(-.5,.5)]])
    else:
        box(mat,center,(width,.043,height),axes)
    for sign in (-1,1):
        m = add(center,mul(w,sign*(height*.5-.035)))
        box(STEEL,m,(width,.127,.067),axes)
        n = add(center,mul(u,sign*(width*.5-.026)))
        box(ENAMEL,n,(.055,.141,height),axes)
        if pitch:
            # A flat keeper link reaches from the fixed stile to the moving frame.
            k = add(n,mul(w,-.297))
            target = add(k,(-sign*.041,-k[1],.21))
            rod(PALE,k,target,.018,6)
            cylinder(BACK,k,X,.034,.088,7)
            cylinder(PALE,add(n,mul(w,.5*height)),X,.041,.217,9)
            # Even in a partly open vent the maximum clear gap is below
            # frame size. Give the moving leaf a matching inclined contact.
    if pitch:
        proxy(center,(width,.105,height),w)
        rim = add(p,mul(w,-height))
        tube(PALE,[add(rim,off)+(.022,) for off in
                   [(-.139,0,0),(-.132,.119,0),(.106,.119,0),(.112,0,0)]],6)
    else:
        proxy(center,(width,.07,height))


def frame():
    for x in [-5.713, -2.849,0,2.849,5.713]:
        box(STEEL,(x,0,0),(.054,.313,4.667))
        for sign in (-1,1):
            box(ENAMEL,(x,sign*.154,0),(.147,.045,4.674))
            for z in (-2.116,1.144,2.128):
                cylinder(PALE,(x,sign*.197,z),Y,.034,.067,6)
    for z in [-2.276,-.608,1.103,2.269]:
        box(ENAMEL,(0,0,z),(11.604,.287,.141))
        for sign in (-1,1):
            box(STEEL,(0,sign*.147,z+.038),(11.604,.089,.056))
    for j in range(8):
        x = (j-3.5)*1.425
        for n,(z,h) in enumerate([(-.663,1.556),(1.044,1.571),(2.211,1.041)]):
            pitch = -.169 if n==2 and j in [1,2,6] else 0
            cast = GREEN if (j,n) in [(2,1),(3,2),(4,1),(5,1)] else GLASS
            sash((x,0,z),1.423,h,pitch,cast)
    # Galvanised sill and the drip return along the head.
    for sign in (-1,1):
        p = (0,sign*.138,2.329)
        box(PALE,p,(11.627,.169,.034))
        box(STEEL,(0,sign*.231,2.293),(11.631,.042,.087))
        wear = Decals((0,sign*.254,2.283),mul(X,-sign),Z)
        for i in range(13):
            wear.wear(CHIP,rng,rng.uniform(-5.601,5.627),0,.211,.062,vertices=5)
    box(BACK,(0,-.139,-2.324),(11.67,.532,.077))
    box(RUBBER,(0,-.401,-2.371),(11.657,.045,.089))


def service():
    # A missing lower pane was plugged with a galvanised, screwed patch.
    p = (3.564,-.108,-1.43)
    blank = [(-.642,-.725),(.612,-.725),(.647,-.656),(.647,.712),
             (.563,.739),(-.593,.739),(-.642,.681)]
    plate(BACK,p,blank,.076,(X,Z,mul(Y,-1)),bevel=.019,edge=PALE)
    decal = Decals(add(p,(0,-.052,0)),X,Z)
    for x in (-.551,.551):
        for z in (-.624,0,.624):
            cylinder(PALE,add(p,(x,-.066,z)),Y,.039,.068,6)
            decal.wear(CHIP,rng,x,z-.098,.041,.219,vertices=5)
    decal.stripe(IVORY,0,.541,.499,.037)


if __name__ == "__main__":
    frame()
    service()
    dest = Path(sys.argv[1]) if len(sys.argv)>1 else Path("target/fanlight.glb")
    export(dest, PAINT, "Tiny Throttle hull assembly steel fanlights")
