"""Solgapet waterworks, with separate underpass, inspection deck and collector."""
from math import cos, sin, tau
from pathlib import Path
from random import Random

from finish import Decals
from scenery import (
    X, Y, Z, add, beam, bezier, box, cross, cylinder, export, frame, loft,
    mul, parts, proxy, rod, shell, tube, unit,
)

CERAMIC, EDGE, IRON = "Ceramic@4", "Seam@7", "Pump casting@3"
ORANGE, LIGHT, ALLOY = "Emergency@1", "Guide@2", "Anodised@10"
PV, OIL, BRASS = "Silicon@5", "Oil@19", "Valve@10"
PAINT = {
    CERAMIC: (237,218,180), EDGE: (26,36,45), IRON: (33,83,91),
    ORANGE: (237,92,28), LIGHT: (96,231,236), ALLOY: (157,175,168),
    PV: (32,72,95), OIL: (105,64,43), BRASS: (183,123,52),
}


def pump(y):
    base = (0,y,0)
    shell(IRON,base,Z,[(0,1.58),(3.36,1.58),(3.64,1.31),(7.7,1.31),
                      (8.19,2.4),(8.64,2.53),(9.16,2.53),(9.39,2.18),
                      (12.52,2.18),(12.64,2.38),(13.7,2.38),(13.83,0)],40)
    proxy((0,y,4.1),(2.93,2.93,8.2),Z,True)
    proxy((0,y,10.96),(4.97,4.97,5.69),Z,True)
    shell(ORANGE,base,Z,[(4.26,1.29),(4.5,1.61),(6.37,1.61),
                         (6.56,1.48),(6.56,1.30)],36)
    shell(CERAMIC,base,Z,[(9.34,2.14),(9.53,2.43),(10.77,2.43),(11.09,2.08),
                          (12.34,2.08),(12.64,2.56),(13.48,2.56),(13.84,2.29),
                          (14.01,1.71),(14.01,0)],48)
    for z, r, h, m in [(4.56,1.64,.12,EDGE),(6.21,1.64,.15,EDGE),(7.05,1.47,.26,ALLOY),
                       (8.67,2.59,.18,EDGE),(9.12,2.56,.095,ORANGE),
                       (11.54,2.22,1.,EDGE),(12.18,2.35,.17,LIGHT),
                       (13.35,2.59,.23,ORANGE),(14.05,1.68,.22,EDGE)]:
        cylinder(m,(0,y,z),Z,r,h,40)
    for i in range(16):
        a = tau*i/16
        out = (cos(a),sin(a),0)
        axes = (out,cross(Z,out),Z)
        point = lambda r, z: add((0,y,z),mul(out,r))
        loft(IRON,point(2.31,0),[(9.14,.20,.21,0),(9.41,.26,.18,0),
            (10.02,.18,.111,0),(12.24,.15,.111,0),(12.65,.23,.14,0)],.074,axes)
        for z in [9.58,12.46]:
            cylinder(ALLOY,point(2.54,z),out,.08,.105,6)
        for z in [11.16,11.39,11.62,11.85]:
            box(IRON,point(2.23,z),(.11,.84,.092),axes)
        if i%2:
            rod(ALLOY,point(1.47,6.42),point(1.47,7.99),.088)
            cylinder(BRASS,point(1.47,7.46),Z,.14,.18,8)
        if i%4 == 2:
            tube(ORANGE,bezier((*point(1.46,4.69),.096),
                    ((*point(2.25,4.87),.12),(*point(1.51,7.71),.12),
                     (*point(2.32,8.24),.135),12)),10)
            cylinder(EDGE,point(1.78,5.71),Z,.164,.14,12)
    # The low drum has a service port facing the departure channel.
    p = (-1.6,y,5.4)
    axis = (-1,0,0)
    shell(EDGE,p,axis,[(-.22,0),(-.22,.69),(.062,.69),(.19,.57),(.19,0)],32)
    shell(ALLOY,p,axis,[(.19,.33),(.19,.58),(.28,.52),(.28,.33),(.19,.33)],32)
    cylinder(PV,(-1.83,y,5.4),X,.334,.043,28)
    for i in range(12):
        t = i*tau/12
        cylinder(BRASS,(-1.894,y+.429*cos(t),5.4+.429*sin(t)),X,.041,.046,6)


def gallery():
    for z, bottom, top, mat in [(8.56,2.19,2.53,IRON),(12.77,2.39,2.92,CERAMIC)]:
        loft(mat,(0,0,z),[(0,bottom,6.76,0),(.17,top,6.86,0),
                          (.54,top,6.86,0),(.69,top-.17,6.69,0)],.49)
        proxy((0,0,z+.345),(top*2,13.54,.69))
    for sign in (-1,1):
        x = sign*1.63
        cylinder(ORANGE,(x,0,8.36),Y,.288,14.,24)
        proxy((x,0,8.36),(.576,.576,14.),Y,True)
        for y in [-5.1,-3.3,0.,3.3,5.1]:
            cylinder(EDGE,(x,y,8.36),Y,.35,.23,16)
            cylinder(ALLOY,(x,y,8.36),Y,.37,.11,16)
        for side in (-1,1):
            p = (sign*2,side*4.77,0)
            loft(IRON,p,[(9.25,.36,.78,0),(9.66,.25,.5,0),(11.98,.25,.36,0),
                         (12.77,.42,.94,0)],.12)
            proxy(add(p,(0,0,11.)),(.57,1.04,3.54))
            for z in [9.86,11.93]:
                box(ORANGE,add(p,(0,0,z)),(.54,1.,.22))
            a = (x,side*3.1,12.78,.107)
            tube(ALLOY,bezier(a,((x,side*4.,12.77,.104),(x,side*3.54,11.91,.104),
                                 (x,side*4.73,11.77,.104),10)))
        right = (0,sign,0)
        face = Decals((sign*2.944,0,13.115),right,Z)
        face.stripe(IRON,0,0,7.74,.33)
        face.stripe(LIGHT,0,0,5.6,.105,depth=.03)
        for i in range(6):
            face.stripe(ORANGE, -4.1-i*.27,0,.153,.31,slant=.12)
        face.stencil(EDGE,(4.93,0),"042",.293)
        wear = Random(53+sign)
        for _ in range(23):
            face.wear(OIL,wear,wear.uniform(-3.6,3.6),-.15,wear.uniform(.08,.47),
                      wear.uniform(.05,.14),depth=.027,vertices=5)
        for y in [-3.9,-2.,0.,2.,3.9]:
            box(EDGE,(sign*2.536,y,8.93),(.048,.46,.24))
            box(LIGHT,(sign*2.57,y,8.93),(.064,.31,.12))
    for i in range(-9,10):
        box(ALLOY,(0,i*.53,9.264),(4.38,.49,.032))
        for x in (-1.98,1.98):
            box(EDGE,(x,i*.53,9.291),(.11,.34,.026))
        box(IRON,(0,i*.53,12.718),(4.83,.24,.14))
    for x in [-1.6,1.6]:
        cylinder(LIGHT,(x,0,12.622),Y,.052,8.5)


def collector():
    # A segmented parabolic collector. The radial truss meets a receiver
    # at the focus. The other column carries the smaller pressure vessel.
    shell(IRON,(0,8,14),Z,[(0,1.54),(.76,1.51),(1.56,.73),(4.1,.73),(4.64,.98),
                          (5.14,.98),(5.14,0)],32)
    proxy((0,8,16.54),(1.78,1.78,5.08),Z,True)
    hub = (0,8,19.1)
    n = unit((-.72,-.34,.61))
    u,v,_ = frame(n)
    def point(r,a,z):
        return add(hub,mul(u,r*cos(a)),mul(v,r*sin(a)),mul(n,r*r*.065+z))
    shell(IRON,hub,n,[(-.65,0),(-.65,1.14),(-.11,1.34),(.23,1.17),(.23,0)],32)
    for i in range(24):
        t = tau*i/24
        for r,s in [(.74,1.7),(1.73,2.7),(2.73,3.48),(3.51,4.12)]:
            p = [point(r,t+.008,0),point(s,t+.008,0),
                 point(s,t+tau/24-.008,0),point(r,t+tau/24-.008,0)]
            parts[PV].face(p)
            parts[CERAMIC].face(p[::-1])
        rod(ALLOY,point(.8,t,-.16),point(4.14,t,-.04),.064)
        if i%6 == 0:
            rod(ORANGE,point(3.83,t,0),point(0,t,3.63),.064)
            rod(IRON,point(.8,t,-.74),point(3.83,t,-.1),.093)
    shell(ORANGE,hub,n,[(.96,4.),(1.,4.18),(1.21,4.18),(1.21,4.02),(.96,4.)],64)
    cylinder(EDGE,add(hub,mul(n,3.68)),n,.44,.87,24)
    cylinder(LIGHT,add(hub,mul(n,4.12)),n,.34,.094,24)
    for r,z,h in [(1.31,0,1.22),(2.91,.33,.48),(4.11,.88,.55),(.41,3.76,.94)]:
        proxy(add(hub,mul(n,z)),(2*r,2*r,h),n,True)
    for i in range(4):
        a = point(3.83,i*tau/4,0)
        b = point(0,0,3.63)
        proxy(mul(add(a,b),.5),(.128,.128,4.67),add(b,mul(a,-1)),True)

    shell(CERAMIC,(0,-8,14),Z,[(0,1.34),(.37,1.53),(1.59,1.53),
            (1.89,1.43),(2.14,1.13),(2.39,.51),(2.39,0)],32,True)
    proxy((0,-8,15.17),(2.93,2.93,2.34),Z,True)
    for z in [14.54,15.52]:
        cylinder(ORANGE,(0,-8,z),Z,1.58,.22,36)
    cylinder(IRON,(0,-8,16.48),Z,.42,.43,24)
    for y,h in [(-9.45,3.3),(-9.83,1.83)]:
        cylinder(IRON,(0,y,14+h/2),Z,.073,h,10)
        cylinder(LIGHT,(0,y,14+h),Z,.093,.23,10)
        proxy((0,y,14+h/2),(.15,.15,h),Z,True)


if __name__ == "__main__":
    pump(-8)
    pump(8)
    gallery()
    collector()
    for c in zip(*(p[:3] for part in parts.values() for p in part.vertices)):
        print("glTF centre", (max(c)+min(c))/2)
    export(Path("target/pumphouse.glb"), PAINT, "Tiny Throttle Solgapet pump station")
