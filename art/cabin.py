#!/usr/bin/env python3
"""A bridge and tower crane operator's cab with a down-looking windscreen."""
from math import cos, sin, tau
from pathlib import Path
from random import Random
import sys

from finish import Decals
from operators import controls
from scenery import (
    X, Y, Z, add, beam, bezier, box, cylinder, export, loft, mul, plate,
    proxy, rod, shell, tube,
)

ENAMEL = "Shell@4"
STEEL = "Rail@10"
BACK = "Steel reveal@19"
CHIP = "Rust streak@4"
PALE = "Worn margins@10"
GLASS = "Laminated glass@29"
GUARD = "Safety yellow@4"
RUBBER = "Seal@7"
IVORY = "Transfer@4"
LAMP = "Light@2"
RED = "Amber@2"
PAINT = {
    ENAMEL: (247, 158, 35), STEEL: (84, 89, 84), BACK: (88, 85, 72),
    CHIP: (117, 61, 43), PALE: (163, 165, 149), GLASS: (31, 78, 88),
    GUARD: (253, 193, 81), RUBBER: (22, 27, 29), IVORY: (225, 222, 203),
    LAMP:(245, 196, 128), RED:(237, 65, 17)
}
rng = Random(2130)


def shell_skin():
    # Build roof rings about Z with the offset along the long axis (X).
    axes = (Y, mul(X,-1), Z)
    loft(BACK,(0,0,0), [(0,1.099,1.245,.02),(.131,1.227,1.384,0),
         (.202,1.215,1.371,0)],.136,axes)
    loft(ENAMEL,(0,0,0), [(.191,1.211,1.374,0),(.264,1.243,1.412,0),
         (.611,1.237,1.457,-.047),(.692,1.214,1.426,-.064)],.148,axes)
    loft(RUBBER,(0,0,0),[(.622,1.222,1.451,-.034),(.702,1.241,1.456,-.068)],.157,axes)
    loft(GLASS,(0,0,0),[(.681,1.205,1.43,-.058),(2.581,1.205,1.602,-.227)],.149,axes,caps=False)
    controls((-.206,0,.691),1.17,frame=STEEL,trim=PALE,rubber=RUBBER,
            fabric=BACK,signal=GUARD,crane=True)
    # Bundled control cables and a pendant above the right-hand console.
    for sign in (-1,1):
        tube(RUBBER,[p+(.038,) for p in [
            (-1.287,sign*.511,1.96),(-1.121,sign*.707,2.447),
            (-1.018,sign*.744,2.496),(.588,sign*.744,2.496),
            (.677,sign*.744,2.429),(.677,sign*.744,2.242)
        ]],7)
        box(STEEL,(.677,sign*.744,2.263),(.213,.179,.257))
        cylinder(GUARD,(.677,sign*.744,2.147),Z,.062,.083,8)
    loft(RUBBER,(0,0,0),[(2.54,1.241,1.624,-.229),(2.603,1.253,1.644,-.217)],.162,axes)
    loft(ENAMEL,(0,0,0),[(2.601,1.241,1.611,-.239),(2.869,1.337,1.802,-.293),
                       (2.907,1.335,1.8,-.292)],.158,axes)
    loft(IVORY,(0,0,0),[(2.884,1.376,1.82,-.291),(2.962,1.376,1.82,-.291),
         (3.015,1.337,1.747,-.261)],.182,axes)
    for x,w in [(-.646,.093),(0.,.044),(.786,.124),(-1.288,.097)]:
        for i in [-1,1]:
            box(STEEL,(x,i*1.215,1.645),(w,.079,1.913))
    for sign in (-1,1):
        for x in [-.988,.52]:
            box(RUBBER,(x,sign*1.211,1.243), (.647 if x < 0 else 1.552,.044,.05))
        # Angled A pillar drawn in three layers, like a pressed window frame.
        for x,y,w,m in [(0,1.139,.143,ENAMEL),(.091,1.111,.05,RUBBER),(-.08,1.182,.061,GUARD)]:
            beam(m,(1.431+x,sign*y,.674),(1.777+x,sign*y,2.569),w)
        box(ENAMEL,(-1.321,sign*1.137,1.642),(.186,.191,1.94))
    beam(RUBBER,(1.491,0,.674),(1.837,0,2.563),.084)
    beam(STEEL,(1.524,0,.672),(1.874,0,2.564),.031)
    # A hopper and air-conditioner keep the rear visibly different.
    box(BACK,(-1.385,0,1.542),(.171,1.317,1.805))
    loft(IVORY,(-1.551,0,1.229),[(-.41,.148,.537,0), (-.376,.211,.589,0),
         (.414,.211,.589,0),(.479,.136,.539,0)],.071)
    box(RUBBER,(-1.766,0,1.187),(.031,1.044,.627))
    for j in range(7):
        beam(STEEL,(-1.813,-.469,.929+j*.089),(-1.813,.469,.929+j*.089),.078,.04)
    proxy((-.194,0,1.489),(2.537,2.443,2.978))
    # Approximate the rake with two contacts, retaining the underside.
    proxy((1.273,0,.782),(.493,2.383,1.432))
    proxy((1.438,0,2.167),(.789,2.384,1.357))


def lights():
    for sign in (-1,1):
        p = (1.847,sign*.84,2.734)
        shell(RUBBER,p,X,[(-.095,0),(-.051,.109),(.099,.097),(.113,.071),(.084,0)],15)
        cylinder(LAMP,add(p,(.118,0,0)),X,.073,.021,15)
        # Recessed red bolt washers hold the two worklight housings.
        for x in (.45,-1.02):
            center = (x,sign*1.058,3.015)
            cylinder(BACK,center,Z,.091,.069,10)
            wheel = add(center,(0,0,.118))
            tube(STEEL,[add(wheel,(0,.091*cos(t),.1*sin(t)))+(.031,)
                        for t in (tau*j/17 for j in range(17))],6,closed=True)
    cylinder(RUBBER,(-1.05,.663,3.074),Z,.149,.153,12)
    shell(RED,(-1.05,.663,3.144),Z,[(0,.108),(.192,.095),(.231,.078),(.242,0)],16)


def wipers():
    for sign in (-1,1):
        p = (1.585,sign*.112,.69)
        end = (1.781,sign*.686,1.509)
        cylinder(STEEL,p,X,.069,.166,9)
        for dy in (-.032,.032):
            beam(STEEL,add(p,(0,dy,0)),add(end,(0,dy,0)),.027)
        rod(RUBBER,add(end,(-.119,.229,-.53)),add(end,(.079,-.219,.54)),.031)
        # Cantilevered mirrors under the eave.
        mount = (1.161,sign*1.162,2.622)
        tip = (1.427,sign*1.681,2.157)
        tube(STEEL,bezier(mount+(.033,),
             ((1.406,sign*1.71,2.671,.033),(1.445,sign*1.691,2.611,.031),tip+(.03,),6)),7)
        loft(RUBBER,tip,[(-.216,.061,.116,0), (-.171,.071,.133,0),
                              (.181,.071,.133,0),(.214,.061,.124,0)],.052)
        box(PALE,add(tip,(-.077,0,0)),(.022,.174,.329))


def access():
    # Right-hand service hatch with two independent door hinges.
    for sign in (-1,1):
        for x in (-.693,.198):
            rail = [(x,sign*y,z,.031) for y,z in
                    [(1.221,.444),(1.339,.455),(1.386,.506),(1.39,1.586),
                     (1.368,1.634),(1.338,1.661),(1.214,1.67)]]
            tube(PALE,rail,7)
        for z in (.206, .45):
            box(STEEL,(-.248,sign*1.334,z),(.911,.323,.063))
            for j in range(7):
                box(PALE,(-.551+.106*j,sign*1.353,z+.036),(.039,.263,.023))
        box(ENAMEL,(-.248,sign*1.216,.984),(.876,.071,.712))
        for z in (.709,2.412):
            cylinder(STEEL,(-.68,sign*1.294,z),Z,.044,.196,9)
        box(BACK,(.092,sign*1.288,1.167),(.187,.075,.047))
        face = Decals((-.235,sign*1.261,.976),mul(X,-sign),Z)
        face.stripe(IVORY,0,0,.478,.34)
        face.stencil(RUBBER,(0,0),"14",.187,depth=.009)
        marks = Decals((0,sign*1.251,.26),mul(X,-sign),Z)
        for _ in range(9):
            marks.wear(CHIP,rng,rng.uniform(-1.142,1.12),rng.uniform(.021,.291),
                       rng.uniform(.049,.179),rng.uniform(.041,.171),vertices=7)


if __name__ == "__main__":
    shell_skin()
    lights()
    wipers()
    access()
    dest = Path(sys.argv[1]) if len(sys.argv)>1 else Path("target/cabin.glb")
    export(dest, PAINT, "Tiny Throttle panoramic crane cab")
