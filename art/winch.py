#!/usr/bin/env python3
"""A quay winch with a cast frame, hand brake and exposed reduction gear."""
from math import cos, sin, tau
from pathlib import Path
from random import Random
import sys

from finish import Decals
from scenery import (
    X, Y, Z, add, beam, bezier, box, cylinder, export, loft, mul, plate,
    proxy, rod, shell, tube,
)

BODY, IRON, WEAR = "Cast enamel@4", "Outer flange@19", "Primer@19"
STEEL, LINE, OIL = "Axle@10", "Hawser@17", "Black lead@7"
RED, BRASS, WHITE = "Brake wheel@4", "Bushing@10", "Stencil@4"
PAINT = {
    BODY: (31, 99, 91), IRON: (92, 83, 72), WEAR: (139, 66, 42),
    STEEL: (144, 153, 143), LINE: (168, 139, 99), OIL: (45, 50, 49),
    RED: (189, 58, 31), BRASS: (168, 124, 54), WHITE: (218, 210, 192),
}
RNG = Random(1978)
AXLE = (0,0,.756)


def frame():
    loft(IRON, (0,0,0), [(0,.764,.861,0),(.091,.764,.861,0),
                        (.123,.749,.838,0)], .064)
    proxy((0,0,.061), (1.486,1.671,.122))
    for y in (-.717,.717):
        for x in (-.661,.661):
            cylinder(OIL,(x,y,.127),Z,.068,.017,10)
            cylinder(STEEL,(x,y,.157),Z,.049,.048,6)
            cylinder(WEAR,(x,y,.183),Z,.027,.039,8)
    # Curved cast cheeks with three-web reinforcement. The bearing and
    # winding drum rest on the same axis no matter how the winch is placed.
    for s in (-1,1):
        axis = mul(Y,s)
        p = add(AXLE,mul(axis,.622))
        pose = (mul(X,-s),Z,axis)
        outline = [(-.604,-.641),(.612,-.641),(.612,-.529),(.224,.083),
                   (.147,.174),(.073,.213),(-.068,.213),(-.155,.183),
                   (-.219,.106),(-.604,-.542)]
        plate(BODY,p,outline,.159,pose,bevel=.024,edge=IRON,lip=BODY)
        proxy(add(p,(0,0,-.268)),(1.052,.148,.739))
        for x in (-.534,0,.534):
            beam(BODY,add(p,(x,s*.079,-.612)),add(p,(0,s*.081,-.042)),.089)
        box(IRON,(0,s*.621,.176),(1.282,.282,.112))
        cylinder(OIL,p,axis,.192,.204,18)
        cylinder(BRASS,add(p,mul(axis,.108)),axis,.142,.054,17)
        cylinder(STEEL,add(p,mul(axis,.152)),axis,.092,.183,16)
        for j in range(6):
            a = tau*j/6
            cylinder(STEEL, add(p,(.169*cos(a),s*.109,.169*sin(a))),axis,.017,.041,6)
        decal = Decals(add(p,mul(axis,.087)),pose[0],Z)
        for j in range(18):
            x = RNG.uniform(-.457,.442)
            z = -.583+.287*RNG.random()*(1.-abs(x/.5))
            decal.wear(WEAR,RNG,x,z,RNG.uniform(.062,.149),RNG.uniform(.032,.118),
                       vertices=6)


def spool():
    cylinder(OIL,AXLE,Y,.292,1.182,28)
    proxy(AXLE,(.756,.756,.918),Y,True)
    for s in (-1,1):
        axis = mul(Y,s)
        p = add(AXLE,mul(axis,.477))
        shell(BODY,p,axis,[(-.036,.227),(-.036,.491),(-.021,.512),(.025,.512),
                           (.056,.467),(.056,.137),(.037,.095)],28)
        cylinder(IRON,p,axis,.524,.029,28)
        for i in range(7):
            t = tau*i/7
            a = add(p,mul(axis,.057))
            beam(BODY,a,add(a,(.446*cos(t),0,.446*sin(t))),.046)
        proxy(p,(1.026,1.026,.092),axis,True)
    # A continuous helix pays out through a roller fairlead, then
    # doubles back onto a pin in the bedplate.
    cylinder(LINE,AXLE,Y,.326,.867,24)
    rope = [(.329*sin(t),-.393+.796*j/288,.756+.329*cos(t),.037)
            for j,t in enumerate(tau*i/24 for i in range(289))]
    tube(LINE,rope,6)
    tube(LINE,bezier(rope[-1],
        ((.391,.414,1.107,.037),(.486,.056,.523,.036),(.649,.063,.382,.036),10),
        ((.813,.075,.216,.036),(.498,-.266,.191,.036),(.543,-.371,.277,.037),10),
        ((.546,-.445,.332,.037),(.761,-.425,.323,.037),(.656,-.289,.209,.037),8)),7)
    cylinder(STEEL,(.604,-.363,.247),Z,.053,.272,12)
    cylinder(IRON,(.604,-.363,.38),Z,.086,.036,10)
    for s in (-1,1):
        p = (.641,.069+s*.187,.243)
        cylinder(IRON,p,Z,.061,.266)
        cylinder(STEEL,add(p,(0,0,.119)),Z,.073,.043,12)
    cylinder(WEAR,(.64,.069,.28),Y,.068,.374)


def gear(center, teeth, radius):
    p = center
    cylinder(IRON,p,Y,radius*.58,.078,teeth)
    shell(OIL,p,Y,[(-.049,radius*.789),(-.049,radius),(.049,radius),
                   (.049,radius*.789),(-.049,radius*.789)],teeth)
    for j in range(teeth):
        a = tau*j/teeth
        out = (cos(a),0,sin(a))
        radial = (out,Y,(-sin(a),0,cos(a)))
        box(STEEL,add(p,mul(out,radius+.013)),(.049,.084,.041),radial)
        if j%4 == 0:
            beam(IRON,add(p,mul(out,radius*.476)),add(p,mul(out,radius*.868)),.063,.068)
    cylinder(WEAR,p,Y,radius*.422,.109,16)
    cylinder(BRASS,p,Y,radius*.233,.122,13)
    cylinder(STEEL,p,Y,radius*.137,.158,8)


def brake():
    gear((0,-.911,.756),24,.316)
    gear((-.473,-.911,.616),12,.144)
    rod(STEEL,(-.473,-.911,.616),(-.473,-.576,.616),.054)
    beam(BODY,(-.561,-.616,.203),(-.473,-.616,.616),.131)
    cylinder(IRON,(-.473,-.626,.616),Y,.111,.193,14)
    proxy((0,-.904,.756),(.681,.681,.124),Y,True)
    arm = (-.473,-1.012,.616)
    up = add(arm,(-.228,0,.249))
    rod(RED,arm,up,.039,8)
    rod(IRON,arm,add(arm,(0,.089,0)),.064,8)
    rod(OIL,up,add(up,(0,-.221,0)),.047)
    wheel = (0,.961,.756)
    rod(STEEL,wheel,(0,.772,.756),.056)
    rim = [add(wheel,(.332*cos(t),0,.332*sin(t))) for t in (tau*j/24 for j in range(24))]
    tube(RED,[p+(.038,) for p in rim],9,closed=True)
    for p in rim[::4]:
        beam(RED,wheel,p,.039,.037)
    cylinder(BRASS,wheel,Y,.089,.092,10)
    proxy(wheel,(.702,.702,.069),Y,True)
    face = Decals((.773,0,.059),Y,Z)
    face.stripe(OIL,0,0,.36,.094)
    face.stencil(WHITE,(0,0),"2 t",.076,depth=.009)


if __name__ == "__main__":
    frame()
    spool()
    brake()
    dest = Path(sys.argv[1]) if len(sys.argv)>1 else Path("target/winch.glb")
    export(dest, PAINT, "Tiny Throttle shipyard drum winch")
