#!/usr/bin/env python3
"""A corrugated sliding leaf of the hull assembly shop, seen from either face."""
from math import cos, sin, tau
from pathlib import Path
from random import Random
import sys

from container import fold
from finish import Decals
from scenery import (
    X, Y, Z, add, beam, bezier, box, cylinder, export, loft, mul, parts,
    plate, proxy, rod, shell, tube,
)

ENAMEL = "Blue green@19"
SUN = "Faded sheets@4"
STEEL = "Edge iron@10"
BACK = "Steel reveal@19"
CHIP = "Rust streak@4"
PALE = "Worn margins@10"
GLASS = "Wired glass@15"
GUARD = "Safety yellow@4"
RUBBER = "Seal@7"
IVORY = "Transfer@4"
PAINT = {
    ENAMEL: (52, 118, 113), SUN: (62, 126, 117), STEEL: (65, 77, 80),
    BACK: (36, 76, 80), CHIP: (117, 61, 43), PALE: (163, 165, 149),
    GLASS: (66, 94, 103), GUARD: (242, 165, 35), RUBBER: (22, 27, 29),
    IVORY: (217, 215, 184),
}
rng = Random(829)


def lining(lo, hi, face):
    previous = None
    for i, (x, depth) in enumerate(fold(-4.18, 4.18, 28, .064)):
        y = face*(.034+depth)
        edge = [(x,y,lo), (x,y,hi)]
        if previous:
            # Several runs of replacement sheeting catch the light differently.
            mat = SUN if (i - 1)//4 in (4, 5, 6, 12, 21, 22) else ENAMEL
            parts[mat].face((previous[0], previous[1], edge[1], edge[0])[::face])
        previous = edge

    paint = Decals((0, face*.111, 0), mul(X,-face), Z)
    for i in range(28):
        x = -face*(-4.18+(i+.66)*8.36/28)
        a = rng.uniform(.048,.15)
        if i % 4:
            paint.wear(CHIP, rng, x, lo+.185, a, .397, vertices=6)
        if rng.random() < .67:
            paint.wear(CHIP, rng, x, hi-.197, .071, .512, vertices=6)

    # A bent lower sheet and a replacement panel left in red primer.
    if lo < 1 and face < 0:
        patch = Decals((0,-.116,0), X, Z)
        patch.patch(CHIP, [(-3.13,.45), (-2.32,.42), (-2.32,1.31), (-3.13,1.28)])
        for x in [-3.06,-2.36]:
            for z in [.54,1.21]:
                cylinder(PALE, (x,-.133,z), Y,.027,.039,6)


def vision():
    for i in range(7):
        x = (i-3) * 1.195
        box(RUBBER, (x,0,3.825), (1.176,.106,1.184))
        box(GLASS, (x,0,3.825), (1.091,.122,1.042))
        for sign in (-1,1):
            box(STEEL, (x,sign*.109,3.825), (.044,.098,1.113))
        box(BACK, (x-.598,0,3.825), (.122,.234,1.184))
    for z in [3.183,4.466]:
        box(STEEL, (0,0,z), (8.357,.268,.173))
        box(PALE, (0,-.142,z+.061), (8.357,.044,.032))


def truss():
    # The captive tie rods run over the ribs where a full-length diagonal
    # brace would otherwise meet the glazed band.
    for sign in (-1,1):
        for i in range(3):
            x = sign*1.976
            y = .155
            z = 4.578+i*3.125
            a = (x-sign*1.865*(-1)**i,y,z)
            b = (x+sign*1.865*(-1)**i,y,z+2.916)
            rod(BACK, a, b, .053,8)
            sleeve = add(mul(a,.5),mul(b,.5))
            cylinder(PALE,sleeve, (b[0]-a[0],0,b[2]-a[2]), .087,.52,8)
        x = sign*4.211
        box(STEEL,(x,0,7.218),(.257,.368,14.31))
        for y in [-.186,.186]:
            box(GUARD,(x,y,7.184),(.247,.062,14.168))
            mark = Decals((x,y*1.26,0),mul(X,-1 if y>0 else 1),Z)
            for i in range(8):
                mark.stripe(RUBBER,0,.373+i*.361,.127,.201,slant=.102)
        loft(RUBBER,(sign*4.368,0,0),[(.138,.065,.187,0),(14.184,.065,.187,0)],.046)
        for z in (.382, 3.18, 4.46, 7.62, 10.74, 13.86):
            p = (x-sign*.413,-.175,z)
            plate(BACK,p,[(-.33,-.184),(.33,-.184),(.399,0),(.33,.171),(-.33,.171),
                          (-.402,0)],.079,(X,Z,mul(Y,-1)),bevel=.014,lip=PALE)
            for dx in [-.24,.24]:
                for dz in [-.081,.081]:
                    cylinder(PALE, add(p,(dx,-.063,dz)),Y,.039,.068,6)
    for z in (.381,7.624,10.743,13.859):
        box(BACK, (0,0,z), (8.441,.296,.233))
        box(STEEL,(0,-.124,z+.116),(8.343,.139,.058))
    for x in [-2.966,-1.476,0,1.476,2.966]:
        box(BACK,(x,.124,9.23),(.143,.145,9.67))
    box(STEEL,(0,0,.164),(8.664,.337,.201))
    box(ENAMEL,(0,0,14.22),(8.67,.318,.389))


def bogie(x):
    # Outer cheek with two visible rollers, brass nipples and lifting lug.
    p = (x,-.04,14.164)
    for sign in (-1,1):
        pos = add(p, (sign*.351,0,.154))
        shell(STEEL,pos,Y,[(-.261,0),(-.261,.216),(-.228,.242),(-.18,.242),
                          (-.151,.191),(.148,.191),(.181,.242),(.22,.242),(.22,0)],16)
        cylinder(PALE, pos,Y,.113,.723,12)
        cylinder(BACK, pos,Y,.071,.817,6)
    plate(BACK, add(p,(0,-.273,0)), [(-.612,0),(-.275,-.438),(.275,-.438),
          (.612,0),(.612,.312),(.533,.394),(-.533,.394),(-.612,.312)],
          .098,(X,Z,mul(Y,-1)),bevel=.021,lip=STEEL)
    # The brush at the foot follows the lower rail.
    box(RUBBER,(x,0,.048),(1.174,.178,.096))


def hardware():
    p = (3.733,-.153,1.25)
    for dz in [-.572,.572]:
        box(BACK,add(p,(0,0,dz)),(.315,.097,.192))
    tube(PALE, bezier(
        add(p,(0,.022,-.57))+(.045,),
        (add(p,(0,-.169,-.57))+(.045,),add(p,(0,-.204,-.511))+(.045,),
         add(p,(0,-.204,-.42))+(.045,),5),
        (add(p,(0,-.204,.511))+(.045,),add(p,(0,-.204,.567))+(.045,),
         add(p,(0,.022,.567))+(.045,),7)),10)
    p = (-3.778,-.274,1.321)
    cylinder(STEEL, p,Y,.082,.39,10)
    wheel = add(p,(0,-.111,0))
    tube(GUARD,[(wheel[0]+.247*cos(t),wheel[1],wheel[2]+.247*sin(t),.024)
                for t in (tau*j/24 for j in range(24))],6,closed=True)
    for j in range(3):
        t = tau*j/3
        rod(PALE,wheel,add(wheel,(.247*cos(t),0,.247*sin(t))),.017,6)
    box(IVORY,(3.36,-.141,2.406),(.701,.068,.497))
    card = Decals((3.36,-.184,2.406),X,Z)
    card.stencil(BACK,(0,.054),"02",.219)
    card.stripe(CHIP,0,-.163,.667,.089)
    for x in [-.85,.85]:
        box(RUBBER,(x,-.12,1.136),(1.481,.097,.842))
        for i in range(6):
            beam(STEEL,(x-.724,-.191,.823+i*.128),(x+.724,-.191,.823+i*.128),.086,.096)


if __name__ == "__main__":
    for side in (-1,1):
        lining(.331,3.163,side)
        lining(4.44,14.228,side)
        bogie(side*3.219)
    vision()
    truss()
    hardware()
    proxy((0,0,7.201),(8.846,.382,14.402))
    dest = Path(sys.argv[1]) if len(sys.argv)>1 else Path("target/portal.glb")
    export(dest, PAINT, "Tiny Throttle hull assembly sliding door")
