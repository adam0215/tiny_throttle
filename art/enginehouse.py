#!/usr/bin/env python3
"""A ventilated diesel-electric machinery house for the harbour cranes."""
from math import cos, sin, tau
from pathlib import Path
from random import Random
import sys

from finish import Decals
from scenery import (
    X, Y, Z, add, beam, bezier, box, cylinder, export, loft, mul, plate,
    proxy, rod, shell, tube,
)

SKIN = "Cream enamel@4"
STEEL = "Galvanised@10"
BACK = "Weld@19"
CHIP = "Rust trail@4"
PALE = "Worn margins@10"
GUARD = "Safety yellow@4"
GLASS = "Laminated@15"
RUBBER = "Seal@7"
IVORY = "Transfer@4"
RED = "Red lead@19"
LAMP = "Beacon@2"
PAINT = {
    SKIN: (219,210,185), STEEL: (76,89,82), BACK: (123,72,48),
    CHIP: (124,71,38), PALE: (181,165,128), GUARD: (248,174,49),
    GLASS: (69,94,105), RUBBER: (47,42,38), IVORY: (241,219,169),
    RED: (147,51,31), LAMP: (255,85,21),
}
rng = Random(1977)


def housing():
    loft(STEEL,(0,0,0), [(0,4.049,3.535,0), (.117,4.173,3.627,0),
                            (.415,4.173,3.627,0),(.501,4.061,3.576,0)],.232)
    loft(SKIN,(0,0,0),[(.395,3.971,3.503,0), (.497,4.083,3.571,0),
         (3.915,4.083,3.571,0),(4.134,4.017,3.495,0)],.303)
    loft(STEEL,(0,0,0),[(3.961,4.069,3.587,0),(4.051,4.241,3.732,0),
         (4.209,4.241,3.732,0),(4.386,3.979,3.46,0)],.294)
    loft(IVORY,(0,0,0),[(4.211,4.184,3.691,0),(4.368,3.838,3.386,0),
                          (4.462,3.033,2.733,0)],.317)
    proxy((0,0,2.162),(8.163,7.144,4.322))
    for sign in (-1,1):
        for x in [-3.45,-1.89,-.29,1.31,2.91]:
            box(PALE,(x,3.574*sign,2.19),(.036,.054,3.427))
        beam(RED,(-3.874,3.588*sign,1.141),(3.862,3.588*sign,1.141),.217,.041)
        for z in [.651,.815]:
            beam(BACK,(-3.817,3.594*sign,z),(3.881,3.594*sign,z),.054,.052)
        edge = Decals((0,3.615*sign,0),mul(X,-sign),Z)
        for _ in range(31):
            x = rng.uniform(-3.726,3.739)
            edge.wear(CHIP,rng,x,rng.uniform(3.684,3.913),rng.uniform(.055,.218),
                      rng.uniform(.097,.478),vertices=7)
            edge.wear(BACK,rng,x,rng.uniform(.512,.697),rng.uniform(.129,.398),
                      rng.uniform(.047,.154),vertices=5)


def window(x,sign):
    p = (x,3.586*sign,2.872)
    axes = (mul(X,-sign),Z,mul(Y,sign))
    loft(RUBBER,p,[(-.081,.68,.728,0),(.116,.68,.728,0)],.169,axes)
    loft(GLASS,p,[(.117,.612,.673,0),(.159,.612,.673,0)],.134,axes)
    box(STEEL,add(p,(0,.158*sign,.168)),(1.256,.111,.063))
    box(SKIN,add(p,(0,.124*sign,.754)),(1.48,.384,.042))
    for dx in [-.212,.213]:
        cylinder(PALE,add(p,(dx,.201*sign,.153)),Z,.047,.187,6)


def radiator(x,y,sign):
    p = (x,y,2.43)
    axis = mul(X,sign)
    plane = (mul(Y,sign),Z,axis)
    loft(STEEL,p,[(-.074,.909,1.237,0),(.151,.909,1.237,0)],.096,plane)
    loft(RUBBER,p,[(.136,.821,1.164,0),(.193,.821,1.164,0)],.081,plane)
    for i in range(10):
        pos = add(p,(sign*.282,0,-.988+.217*i))
        axes = (mul(Y,sign),(-.443*sign,0,.896),(.896*sign,0,.443))
        box(SKIN,pos,(1.601,.241,.043),axes)


def service():
    p = (1.715,-3.671,1.698)
    loft(STEEL,p,[(-.106,.755,1.361,0),(.071,.755,1.361,0)],.136,(X,Z,mul(Y,-1)))
    loft(SKIN,p,[(.069,.675,1.285,0),(.113,.675,1.285,0)],.124,(X,Z,mul(Y,-1)))
    for z in [.757,1.529,2.43]:
        cylinder(STEEL,(1.029,-3.818,z),Z,.077,.263,8)
    box(BACK,(2.217,-3.831,1.463),(.319,.144,.074))
    center = (1.734,-3.882,2.308)
    shell(RUBBER,center,Y,[(-.138,.284),(-.111,.356),(.101,.352),(.128,.299)],19)
    cylinder(GLASS,center,Y,.291,.253,19)
    for x in [2.609,.793]:
        tube(GUARD,[(x,y,z,.041) for y,z in
                    [(-3.578,.621),(-3.891,.621),(-3.914,.728),
                     (-3.914,1.614),(-3.82,1.733),(-3.578,1.733)]],8)
    box(STEEL,(1.669,-3.828,.27),(1.686,.519,.096))
    for j in range(11):
        box(PALE,(1.+j*.136,-3.895,.335),(.078,.391,.052))
    label = Decals((.321,-3.609,1.881),X,Z)
    label.stripe(STEEL,0,0,.527,.41)
    label.stencil(IVORY,(0,0),"21",.261,depth=.012)


def exhaust():
    for sign in [-1,1]:
        p = (-2.737,sign*.667,4.428)
        shell(STEEL,p,Z,[(-.13,.442),(.115,.411),(.197,.386),
                          (.226,.231),(.376,.231),(.46,.29),
                          (.943,.29),(1.061,.174),(1.427,.174),
                          (1.427,.149),(1.271,.149)],19)
        cylinder(RUBBER,add(p,(0,0,1.274)),Z,.147,.022,19)
        for z in [.511,.835]:
            cylinder(PALE,add(p,(0,0,z)),Z,.318,.073,19)
        proxy(add(p,(0,0,.664)),(.507,.507,1.437),Z,True)
    base = (1.33,.372,4.422)
    loft(STEEL,base,[(-.086,1.266,.98,0),(.173,1.266,.98,0),(.29,1.174,.907,0)],.131)
    loft(SKIN,base,[(.297,1.223,.961,0),(.379,1.268,.963,0),(.481,1.188,.889,0)],.143)
    proxy(add(base,(0,0,.204)),(2.407,1.846,.569))
    cylinder(RUBBER,(2.923,-2.631,4.519),Z,.157,.327,12)
    shell(LAMP,(2.923,-2.631,4.683),Z,[(0,.122),(.159,.122),(.228,.091),(.27,0)],12)


if __name__ == "__main__":
    housing()
    for x in [-2.661,-1.091]:
        window(x,-1)
    for x in [-2.661,-1.091,.531,2.08]:
        window(x,1)
    for side in (-1,1):
        for y in [-2.03,0.,2.066]:
            radiator(side*4.087,y,side)
    service()
    exhaust()
    dest = Path(sys.argv[1]) if len(sys.argv)>1 else Path("target/enginehouse.glb")
    export(dest, PAINT, "Tiny Throttle gantry machinery house")
