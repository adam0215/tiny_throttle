#!/usr/bin/env python3
"""A four-wheel rubber-buffered gantry truck on twin quay rails."""
from math import cos, sin, tau
from pathlib import Path
from random import Random
import sys

from finish import Decals
from scenery import (
    X, Y, Z, add, beam, bezier, box, cylinder, export, loft, mul, plate,
    proxy, rod, shell, tube,
)

OXIDE = "Enamel@4"
STEEL = "Bedplate@10"
BACK = "Underside@19"
CHIP = "Rust streak@4"
PALE = "Worn margins@10"
GUARD = "Safety yellow@4"
RUBBER = "Seal@7"
IVORY = "Transfer@4"
PAINT = {
    OXIDE:(223,129,24), STEEL:(64,73,71), BACK:(122,72,48),
    CHIP:(124,59,39), PALE:(161,161,153), GUARD:(253,176,49),
    RUBBER:(25,31,33), IVORY:(218,216,197),
}
rng = Random(127)


def axle(x):
    cylinder(STEEL,(x,0,.652),Y,.251,2.911,14)
    for sign in (-1,1):
        p = (x,sign*.948,.652)
        axis = mul(Y,sign)
        shell(STEEL,p,axis,[(-.255,.233),(-.132,.341),(-.091,.52),(-.217,.559),
              (-.221,.621),(-.204,.651),(-.154,.651),(-.091,.576),(.091,.576),
              (.154,.651),(.204,.651),(.221,.621),(.217,.559),(.091,.52),
              (.132,.341),(.255,.233)],24)
        shell(PALE,p,axis,[(-.151,.648),(-.089,.578),(.089,.578),(.151,.648)],24)
        p = (x,sign*1.382,.652)
        corners = [(-.481,-.131),(-.309,-.286),(.319,-.286),(.481,-.131),(.481,.429),
                   (.338,.601),(-.338,.601),(-.481,.429)]
        prism = (mul(X,-sign),Z,axis)
        plate(BACK,p,corners,.217,prism,bevel=.047,lip=STEEL)
        shell(STEEL,p,axis,[(.083,.326),(.171,.326),(.182,.293),
              (.183,.219),(.239,.204),(.247,.178),(.247,0)],18)
        for j in range(6):
            a = tau*j/6
            q = add(p, (.267*cos(a),sign*.215,.267*sin(a)))
            cylinder(PALE,q,axis,.046,.078,6)
        cylinder(BACK,add(p,(0,.27*sign,0)),axis,.148,.053,14)
        cylinder(RUBBER,add(p,(0,.302*sign,0)),axis,.076,.065,6)
        proxy((x,sign*.948,.669),(1.307,1.307,.538),Y,True)


def chassis():
    outline = [(-3.01,-.28),(-2.741,-.611),(-1.555,-.611),(-1.134,-.43),(1.145,-.43),
               (1.614,-.611),(2.723,-.611),(3.01,-.29),(3.01,.223),(2.712,.611),
               (-2.711,.611),(-3.01,.223)]
    # A scalloped return under the cross member leaves room for cables.
    for sign in (-1,1):
        p = (0,sign*1.207,1.171)
        axis = mul(Y,sign)
        plane = (mul(X,-sign),Z,axis)
        # Three convex plates, continuous bottom flange along the visible edge.
        for start,end in [(-3.,-1.071),(-1.071,1.071),(1.071,3.)]:
            if abs(end) == 3:
                poly = outline[4:10]
            elif abs(start) == 3:
                poly = [outline[i] for i in [0,1,2,3,10,11]]
            else:
                poly = [outline[3],outline[4],(1.145,.618),(-1.134,.618)]
            plate(OXIDE,p,poly,.282,plane,bevel=.035,edge=BACK,lip=GUARD)
        view = Decals(add(p,mul(axis,.157)),plane[0],Z)
        view.stripe(RUBBER,0,.14,1.461,.487)
        view.stencil(IVORY,(0,.14),"204",.317,depth=.014)
        for i in range(-4,5):
            view.stripe(BACK,.165*i,-.268,.079,.191,slant=.114)
        for j in range(24):
            view.wear(CHIP,rng,rng.uniform(-2.51,2.41),rng.uniform(.432,.55),
                      rng.uniform(.066,.235),rng.uniform(.04,.177),vertices=7)

        for x in (-1.229,1.223):
            box(GUARD, (x,sign*1.368,1.414), (.153,.139,.719))
            for z in [1.172,1.629]:
                cylinder(STEEL,(x,sign*1.465,z),axis,.041,.092,6)
        # Guarded climbing step with open rungs below the axle.
        for x in [-.507,.507]:
            rod(GUARD,(x,sign*1.119,.934),(x,sign*1.438,.236),.035,7)
        for i in range(2):
            box(STEEL,(0,sign*(1.431-.123*i),.262+i*.24),(1.08,.242,.062))
        proxy((0,sign*1.202,1.214),(5.937,.357,1.129))

    loft(BACK,(0,0,0), [(1.073,2.88,1.117,0),(1.417,2.88,1.28,0),
         (1.86,2.871,1.282,0)], .165)
    loft(OXIDE,(0,0,0), [(1.734,3.027,1.372,0),(1.81,3.081,1.417,0),
         (1.904,3.081,1.417,0),(1.932,3.059,1.404,0)],.211)
    proxy((0,0,1.507),(5.852,2.732,.852))
    # Central load pivot and paired limit stops.
    for z, r, h, finish in [(1.968,1.12,.151,STEEL),(2.064,1.041,.118,RUBBER),
                            (2.151,1.184,.152,OXIDE)]:
        cylinder(finish,(0,0,z),Z,r,h,18)
    proxy((0,0,2.086),(2.221,2.221,.337),Z,True)
    for sign in (-1,1):
        for side in (-1,1):
            p = (sign*2.983,side*.881,1.306)
            shell(RUBBER,p,mul(X,sign),[(-.21,.244),(.123,.244),(.132,.137),
                (.29,.152),(.31,.245),(.45,.245),(.476,.217),(.476,0)],10)
            cylinder(GUARD,p,X,.286,.091,10)
            cylinder(PALE,add(p,(sign*.257,0,0)),X,.163,.086,10)
        cable = bezier(
            (sign*2.119,1.463,.849,.026),
            ((sign*2.011,1.708,1.272,.026),(sign*2.662,1.71,1.02,.024),
             (sign*2.694,1.601,1.578,.026),7),
            ((sign*2.711,1.561,2.327,.026),(sign*2.551,.617,2.171,.026),
             (sign*1.431,.538,2.126,.026),7))
        tube(RUBBER,cable,6)
        box(STEEL,(sign*1.468,.512,2.036),(.315,.647,.261))


if __name__ == "__main__":
    for sign in (-1,1):
        axle(2.045*sign)
    chassis()
    dest = Path(sys.argv[1]) if len(sys.argv)>1 else Path("target/bogie.glb")
    export(dest, PAINT, "Tiny Throttle gantry running gear")
