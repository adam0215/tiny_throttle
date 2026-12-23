#!/usr/bin/env python3
"""The kart club's timing box, viewed from the start line on local +Y."""
from math import cos, sin
from pathlib import Path
from scenery import (
    X, Y, Z, add, beam, box, cylinder, export, length, mul, parts,
    proxy, rod, shell, sub, unit,
)

GREEN = "Chrome green@19"
GLAZING = "Smoked glass@15"
STEEL = "Galvanized@10"
IVORY = "Faded ivory@4"
TAR = "Black oxide@19"
RUBBER = "Glazing rubbers@7"
ACCENT = "Sunshades@19"
PALETTE = {
    GREEN:(44,89,82), GLAZING:(43,66,79), STEEL:(141,143,134),
    IVORY:(218,210,182), TAR:(54,51,43), RUBBER:(36,37,29), ACCENT:(182,77,32),
}
SIDES=(-1,1)


def ring(dx, dy, z, chamfer):
    """Eight rails. The two sides of the timing box have different sightlines."""
    a=chamfer
    b=chamfer*1.52
    return [
        (-dx+a,-dy,z),(dx-a,-dy,z),(dx,-dy+a,z),(dx,dy-b,z),
        (dx-b,dy,z),(-dx+b,dy,z),(-dx,dy-b,z),(-dx,-dy+a,z),
    ]


def skirt(material, sections, cap=False):
    for lower,upper in zip(sections,sections[1:]):
        for i in range(len(lower)):
            parts[material].face((lower[i-1],lower[i],upper[i],upper[i-1]))
    if cap:
        parts[material].face(sections[0][::-1])
        parts[material].face(sections[-1])


def railing(a,b,n,top_height=0.999):
    normal = mul(Z,top_height)
    for i in range(n+1):
        p = add(a, mul(sub(b,a), i/n))
        rod(STEEL,p,add(p,normal),0.027,7)
        cylinder(TAR,p,Z,0.065,0.047,7)
    for t in (0.51,1.):
        d = mul(normal,t)
        rod(STEEL,add(a,d),add(b,d),0.034 if t==1. else 0.021,8)


def footing():
    for side in SIDES:
        x = side*2.347
        for sign in SIDES:
            y = sign*1.536
            at = (x,y,0.)
            cylinder(IVORY, add(at,(0.,0.,0.149)), Z,0.294,0.298,11)
            box(TAR,add(at,(0.,0.,0.324)),(0.369,0.369,0.059))
            column = add(at,(0.,0.,1.723))
            beam(TAR, add(at,(0.,0.,0.344)),add(at,(0.,0.,3.111)),0.181,0.078)
            for k in SIDES:
                box(TAR, add(column,(0.,k*0.095,0.)),(0.211,0.027,2.77))
            proxy(add(at,(0.,0.,1.573)),(0.212,0.222,3.146))
            proxy(add(at,(0.,0.,0.163)),(0.562,0.562,0.325),Z,True)
            for delta in [(-side*0.824,0.),(0.,-sign*0.917)]:
                a = add(at,(0.,0.,2.194))
                b = add(at,(*delta,3.083))
                beam(TAR,a,b,0.113)
                proxy(mul(add(a,b),0.5),(0.113,0.113,length(sub(a,b))),sub(b,a))
            for z in [2.251,2.353,2.936]:
                cylinder(STEEL,add(at,(0.,0.,z)),Y,0.026,0.253,6)
        box(TAR,(x,0.,3.036),(0.165,3.696,0.221))
    for j in range(6):
        box(TAR,(0.,0.66*j-1.65,3.062),(5.562,0.157,0.152))
    proxy((0.,0.,3.079),(5.54,3.58,0.194))


def booth():
    footing()
    skirt(IVORY,[ring(2.842,1.957,3.126,0.372), ring(2.842,1.957,3.314,0.372)],True)
    skirt(GREEN,[ring(2.723,1.819,3.293,0.312), ring(2.723,1.819,4.223,0.312)],True)
    skirt(IVORY,[ring(2.766,1.855,4.193,0.344),ring(2.779,1.873,4.286,0.342)],True)
    # Tilt each pane outwards to keep the reflections of the timing desk
    # low. Individual gaskets and the steel posts follow that same rake.
    sill = ring(2.704,1.816,4.263,0.303)
    head = ring(2.891,2.067,5.513,0.438)
    skirt(GLAZING,[sill,head],True)
    for i, count in enumerate([1,4,1,2,1,5,1,2]):
        for j in range(count):
            u = j/count
            a = add(mul(sill[i-1],1-u),mul(sill[i],u))
            b = add(mul(head[i-1],1-u),mul(head[i],u))
            rod(RUBBER,a,b,0.057,8)
            rod(IVORY,add(a,mul(unit((*a[:2],0.)),0.028)),
                add(b,mul(unit((*b[:2],0.)),0.028)),0.041,8)
        rod(RUBBER,sill[i-1],sill[i],0.051,8)
        rod(IVORY,head[i-1],head[i],0.094,8)
    for i in range(25):
        x=(i-12)*0.178
        box(GREEN,(x,1.837,3.746),(0.039,0.054,0.873))
        box(GREEN,(x,-1.827,3.746),(0.039,0.054,0.873))
    # Checkerboard on one end, worn on alternating corners.
    for i in range(8):
        for j in range(3):
            box(IVORY if (i+j)%2 else TAR,
                (2.745,-0.83+i*0.21,3.516+j*0.21),(0.062,0.204,0.204))
    for z in [3.511,4.002]:
        box(STEEL,(-2.741,0.,z),(0.068,2.617,0.039))
    proxy((0.,0.,3.702),(5.473,3.629,1.155))
    proxy((0.,0.,4.861),(5.573,3.74,1.232))

    # Aluminium roof with a rolled drip and an independent projecting visor.
    skirt(IVORY,[ring(3.094,2.244,5.536,0.437),ring(3.25,2.368,5.681,0.515)],True)
    skirt(GREEN,[ring(3.243,2.361,5.679,0.516),ring(3.243,2.361,5.746,0.516),
                 ring(3.171,2.291,5.779,0.491)],True)
    proxy((0.,0.,5.657),(6.242,4.42,0.233))
    for i in range(13):
        box(GREEN,((i-6)*0.426,0.,5.78),(0.034,4.49,0.041))
    for i in range(2):
        u=(0.,cos(0.224),-sin(0.224))
        n=(0.,sin(0.224),cos(0.224))
        s=(0.,2.367,5.451-i*0.145)
        box(ACCENT,s,(4.832,0.692,0.058),(X,u,n))
        rod(ACCENT,add(s,(-2.423,0.337,-0.078)),add(s,(2.423,0.337,-0.078)),0.047)
    proxy((0.,2.317,5.436),(4.834,0.681,0.232))
    for x in [-2.197,-0.518,0.518,2.197]:
        beam(IVORY,(x,2.081,5.562),(x,2.501,5.272),0.047)
    antenna()
    steps()


def antenna():
    for x in SIDES:
        stem = (x*2.52,0.27,5.819)
        cylinder(STEEL,stem,Z,0.111,0.146,8)
        rod(STEEL,stem,add(stem,(0.,0.,0.687)),0.024)
        direction = unit((x,0.376,-0.233))
        center = add(stem,(x*0.076,0.059,0.536))
        shell(IVORY,center,direction,[(-0.175,0.),(-0.174,0.061),(-0.081,0.061),
            (0.17,0.173),(0.219,0.233),(0.239,0.236),(0.234,0.212)],16)
        shell(TAR,center,direction,[(0.234,0.212),(0.178,0.148),
             (-0.037,0.039),(-0.041,0.)],16)
        proxy(add(stem,(0.,0.,0.507)),(0.524,0.448,0.416))
    p=(0.81,-0.513,5.768)
    shell(TAR,p,Z,[(0.,0.134),(0.104,0.128),(0.138,0.057),(0.441,0.022),
         (1.786,0.019),(2.061,0.011)],8)
    for i in range(5):
        h=add(p,(0.,0.,1.457+i*0.126))
        rod(STEEL,add(h,(-0.329,0.,0.)),add(h,(0.329,0.,0.)),0.012,6)
    proxy(add(p,(0.,0.,1.)),(0.068,0.068,2.024),Z,True)


def steps():
    # The spine of the staircase sits outside the tower. Rail contacts are
    # individual rods so the two flanks and the space under the run stay open.
    landing = (-3.283,0.,3.206)
    box(TAR,landing,(1.186,2.104,0.171))
    proxy(landing,(1.186,2.104,0.171))
    for sign in SIDES:
        y = 0.961*sign
        low = (-7.611,y,0.051)
        high = (-3.84,y,3.291)
        beam(TAR,low,high,0.113,0.208)
        proxy(mul(add(low,high),0.5),(0.199,0.107,length(sub(high,low))),sub(high,low))
        railing(low,high,4)
        railing(high,(-2.772,y,3.291),1)
        for t in (0.51,0.999):
            shift = mul(Z,t)
            proxy(add(mul(add(low,high),0.5),shift),
                (0.061,0.061,length(sub(high,low))),sub(high,low),True)
            proxy(add((-3.306,y,3.291),shift),(0.061,0.061,1.068),X,True)
        for i in range(5):
            p=add(low,mul(sub(high,low),i*0.25),(0.,0.,0.498))
            proxy(p,(0.054,0.054,1.),Z,True)
        beam(TAR,(-2.35,y*1.583,1.949),(-3.667,y,3.178),0.109)
    for i in range(17):
        p=(-7.61+3.777*(i+0.52)/17.,0.,0.163+3.221*i/17.)
        box(STEEL,p,(0.248,1.853,0.056))
        box(TAR,add(p,(-0.108,0.,-0.032)),(0.031,1.853,0.061))
        proxy(p,(0.248,1.853,0.074))
    box(IVORY,(-2.855,0.,4.343),(0.124,1.118,2.108))
    box(GREEN,(-2.927,0.,4.341),(0.048,0.941,1.974))
    box(RUBBER,(-2.962,0.,4.691),(0.041,0.765,0.902))
    box(GLAZING,(-2.985,0.,4.694),(0.018,0.673,0.836))
    box(STEEL,(-2.969,0.,3.461),(0.042,0.867,0.182))
    cylinder(STEEL,(-2.988,-0.397,4.118),X,0.047,0.107)
    rod(STEEL,(-3.039,-0.389,4.117),(-3.039,-0.242,4.117),0.021)
    proxy((-2.858,0.,4.341),(0.239,1.086,2.086))


if __name__ == "__main__":
    booth()
    xyz = [(x,-nz,y) for part in parts.values() for x,y,nz,*_ in part.vertices]
    center = tuple(round((max(v)+min(v))/2,6) for v in zip(*xyz))
    print(f"timing anchor offset {center}")
    export(Path("target/timing.glb"), PALETTE,"Tiny Throttle timing pavilion")
