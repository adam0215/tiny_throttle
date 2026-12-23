#!/usr/bin/env python3
"""A rolled and plated gantry leg with hinged shoe and hot-riveted splices."""
from math import cos, sin, tau
from pathlib import Path
from random import Random
import sys

from finish import Decals
from scenery import (
    X, Y, Z, add, beam, box, cylinder, export, loft, mul, plate,
    proxy, rod, shell,
)

ENAMEL = "Bedplate@4"
STEEL = "Grease@10"
BACK = "Weld@19"
CHIP = "Rust trail@4"
PALE = "Worn margins@10"
GUARD = "Safety yellow@4"
RUBBER = "Seal@7"
IVORY = "Transfer@4"
PAINT = {
    ENAMEL: (222,127,23), STEEL: (87,91,82), BACK: (142,76,45),
    CHIP: (124,71,38), PALE: (181,165,128), GUARD: (248,174,49),
    RUBBER: (47,42,38), IVORY: (241,219,169),
}
rng = Random(823)


def shoe():
    loft(STEEL,(0,0,0), [(0,1.115,1.05,0), (.19,1.211,1.112,0),
         (.383,1.211,1.112,0),(.456,1.137,1.002,0)], .153)
    cylinder(RUBBER,(0,0,.412),Z,.994,.226,16)
    cylinder(STEEL,(0,0,1.),Y,.611,2.724,16)
    proxy((0,0,.782),(2.28,2.103,1.564))
    for sign in (-1,1):
        p = (0,sign*.948,1.)
        s = mul(Y,sign)
        plate(ENAMEL,p,[(-1.14,-.521),(1.142,-.521),(1.071,.317),
                         (.723,1.275),(-.723,1.275),(-1.083,.318)],
              .343,(mul(X,-sign),Z,s),bevel=.062,edge=BACK,lip=GUARD)
        shell(STEEL,p,s,[(.127,.534),(.153,.661),(.199,.716),(.307,.716),
              (.381,.654),(.382,.423),(.427,.397),(.447,0)],20)
        shell(PALE,p,s,[(.433,.386),(.497,.318),(.517,.294),(.518,0)],18)
        for i in range(10):
            a = tau*i/10
            q = add(p,(.544*cos(a),sign*.413,.544*sin(a)))
            cylinder(PALE,q,Y,.067,.117,6)
        cylinder(BACK, add(p,(0,sign*.541,0)), Y,.154,.064,6)
        for x in [-.892,.892]:
            cylinder(PALE,(x,sign*.834,.479),Z,.108,.174,6)


def body():
    # The taper follows the leg rather than world vertical. Narrower at the
    # hinge, larger at the knee, with a forged flare into the upper beam.
    widths = [(1.26,.711,.742),(2.164,.841,.789),(3.,.869,.807),
              (15.,.921,.834),(26.,.976,.887),(35.,1.092,.928),
              (40.1,1.172,.992),(41.989,1.284,1.128),(42.76,1.284,1.128)]
    for i, ((z,a,b),(end,c,d)) in enumerate(zip(widths,widths[1:])):
        loft(ENAMEL,(0,0,0),[(z,a,b,0),(end,c,d,0)],.132)
        proxy((0,0,(z+end)*.5), (a+c,b+d,end-z))
        # Welded channels down each corner stiffen the tapered plates.
        for u in (-1,1):
            for v in (-1,1):
                beam(GUARD,((a-.084)*u,(b-.035)*v,z), ((c-.084)*u,(d-.035)*v,end),.179,.144)
        for sign in (-1,1):
            face = Decals((0,sign*(b+.038),z),mul(X,-sign),(0,sign*(d-b),end-z))
            face.stripe(CHIP,0,.135,a*1.73,.062)
            if i>=2:
                for _ in range(10):
                    x = rng.uniform(-.661,.661)
                    face.wear(CHIP,rng,x,rng.uniform(.064,.413),
                              rng.uniform(.097,.307),rng.uniform(.209,.662),vertices=7)

    # Joint plates, access doors and stiffeners are separate from the
    # rolled shell. Their spacing follows the individual assembly lengths.
    for z,a,b in widths[2:-1]:
        loft(BACK,(0,0,z), [(-.127,a+.159,b+.148,0),(.127,a+.159,b+.148,0)],.172)
        loft(GUARD,(0,0,z), [(-.036,a+.166,b+.163,0),(.036,a+.166,b+.163,0)],.161)
        for sign in (-1,1):
            for dx in [-.612,.612]:
                p = (dx,sign*(b+.069),z)
                axes = (mul(X,-sign),Z,mul(Y,sign))
                plate(ENAMEL,p,[(-.169,-.649),(.169,-.649),(.172,.65),(-.172,.65)],
                      .129,axes,bevel=.033,lip=PALE)
                for dz in [-.431,-.235,.242,.423]:
                    cylinder(STEEL,add(p,(0,.125*sign,dz)),Y,.058,.084,6)

    for sign in [-1,1]:
        panel = mul(X,sign)
        axes = (mul(Y,sign),Z,panel)
        p = (.917*sign,0,4.658)
        cut = [(-.502,-.801),(-.391,-.951),(.391,-.951),(.502,-.801),
               (.502,.823),(.367,.995),(-.367,.995),(-.502,.823)]
        plate(STEEL,p,cut,.168,axes,bevel=.055,lip=BACK)
        plate(GUARD,add(p,mul(panel,.119)), [(x*.937,y*.936) for x,y in cut],.114,
              axes,bevel=.038,edge=BACK)
        face=Decals(add(p,mul(panel,.206)),axes[0],Z)
        face.stripe(IVORY,0.,.511,.671,.352)
        face.stencil(RUBBER,(0,.519),"12",.219,depth=.039)
        for y in [-.316,.316]:
            rod(STEEL,(sign*1.129,y,4.293),(sign*1.129,y,4.638),.059,7)

    loft(BACK,(0,0,0), [(42.396,1.418,1.246,0),(42.76,1.482,1.321,0)],.221)


if __name__ == "__main__":
    shoe()
    body()
    dest = Path(sys.argv[1]) if len(sys.argv)>1 else Path("target/stanchion.glb")
    export(dest, PAINT, "Tiny Throttle tapered gantry leg")
