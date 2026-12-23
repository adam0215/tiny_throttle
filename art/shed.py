"""Forged door straps, lock rail, verge moulding and eaves of a net shed.

Both models face local -X. The low course on the rack is the bearing height.
Run from the root to write both intermediary glTF files.
"""
from pathlib import Path
from math import cos, sin, tau

from scenery import (
    X, Y, Z, add, beam, bezier, box, colliders, cross, cylinder,
    export, loft, mul, parts, plate, proxy, rod, shell, sub, tube, unit,
)

PAINT, WHITE, WOOD, PINE = 'Stain@26', 'Flax white@4', 'End grain@17', 'Fir@17'
STEEL, BLACK, BRASS = 'Blacksmith@3', 'Tar@7', 'Pin@10'
COLORS = {PAINT:(189, 195, 176), WHITE:(236, 234, 212), WOOD:(123, 92, 63),
          PINE:(193, 149, 98), STEEL:(52, 48, 41), BLACK:(28, 29, 30),
          BRASS:(178, 135, 72)}
FACE = (mul(Y,-1), Z, mul(X,-1))


def nail(y,z,x=-0.201):
    shell(STEEL,(x,y,z),X,[(-0.02,0.008),(-0.014,0.022),(0.019,0.022)],6)


def strap(y,z,sign):
    # A tapered leaf ends in a forged spear. The hinge barrel protrudes
    # beyond the trim so the whole door can rotate past the jamb.
    x = -0.189
    points = [(-0.04,-0.052),(0.146,-0.056),(0.566,-0.021),
              (0.566,0.021),(0.146,0.056),(-0.04,0.052)]
    axes = (mul(Y,-sign),mul(Z,sign),mul(X,-1))
    plate(STEEL,(x,y,z),points,0.029,axes,bevel=0.005)
    blade = [(0.533,0.),(0.584,-0.047),(0.705,0.),(0.584,0.047)]
    plate(STEEL,(x-0.007,y,z),blade,0.027,axes,bevel=0.006)
    for dx in (0.083,0.265,0.511):
        nail(y-sign*dx,z,-0.213)
    q = (-0.221,y,z)
    cylinder(STEEL,q,Z,0.038,0.206,10)
    for dz in (-0.098,0.098):
        cylinder(BRASS,add(q,(0.,0.,dz)),Z,0.043,0.018,10)
    box(STEEL,(x,y+sign*0.076,z-0.066),(0.074,0.151,0.053))


def gate():
    box(BLACK,(0.009,0.,1.215),(0.089,2.214,2.434))
    for sign in (-1,1):
        for i in range(7):
            y=(0.086+0.151*i)*sign
            tip=0.037+0.012*sin(i*3.247+sign)
            # Chamfers on the stave faces remain legible as the hinges recede.
            path=[(-0.072,tip),(-0.061,tip-0.012),(0.066,tip-0.01),
                  (0.072,tip),(0.072,2.395),(-0.072,2.395)]
            plate(PAINT,(-0.058,y,0.),path,0.078,FACE,bevel=0.009,edge=WOOD)
        a,b = (0.133*sign,0.332),(0.926*sign,2.059)
        beam(PAINT,(-0.132,*a),(-0.132,*b),0.071,0.104)
        for t in (0.,0.17,0.643,1.):
            nail(*add(mul(a,1-t),mul(b,t)),-0.169)
        box(WHITE,(-0.074,sign*1.133,1.218),(0.197,0.154,2.431))
        box(PINE,(-0.028,sign*1.233,1.227),(0.101,0.053,2.487))
        for z in (0.256,2.146):
            box(PAINT,(-0.13,sign*0.547,z),(0.076,1.019,0.15))
            strap(sign*1.048,z,sign)
            for y in (0.112,0.196):
                nail(y*sign,z,-0.175)
    box(WHITE,(-0.093,0.,2.452),(0.214,2.527,0.136))
    box(STEEL,(-0.158,0.,2.531),(0.297,2.584,0.024))
    box(WOOD,(-0.103,0.,0.035),(0.213,2.141,0.065))
    # Cast hand ring, staple and padlock, offset on the active leaf.
    box(STEEL,(-0.138,0.005,1.141),(0.088,0.37,0.077))
    p=(-0.225,0.064,1.145)
    tube(BLACK,[(*add(p,(0.061*cos(i*tau/16),0.,0.073*sin(i*tau/16))),0.014)
                for i in range(16)],8,closed=True)
    loft(BRASS,(-0.231,0.064,1.032),[(-0.047,0.039,0.056,0.),(0.05,0.039,0.056,0.)],0.014)
    cylinder(BLACK,(-0.271,0.064,1.024),X,0.013,0.013,8)
    tube(STEEL,[(-0.228, -0.218+0.081*cos(i*tau/16),1.061+0.114*sin(i*tau/16),0.014)
                for i in range(16)],8,closed=True)
    rod(BLACK,(-0.231,-0.218,1.175),(-0.064,-0.218,1.175),0.025,8)
    proxy((-0.076,0.,1.25),(0.197,2.424,2.5))


def header():
    # Nominal 5 m gable and 1.8 m rise. Cut ends of the bargeboards are
    # visible from below, with the plank laps ending behind the lower lip.
    for sign in (-1,1):
        for n in range(15):
            y = sign*(0.0845+0.166*n)
            top = 1.764 - 0.72*abs(y)
            if top > 0.078:
                box(PAINT,(-0.024,y,top/2-0.015),(0.068,0.16,top+0.062))
                box(PAINT,(-0.069,y-sign*0.083,top/2),(0.043,0.046,top))
        a,b = (-0.322,0.,1.836),(-0.322,sign*2.911,-0.262)
        beam(WHITE,a,b,0.103,0.188)
        beam(PINE,add(a,(-0.02,0.,-0.124)),add(b,(-0.02,0.,-0.124)),0.072,0.055)
        beam(STEEL,add(a,(-0.017,0.,0.104)),add(b,(-0.017,0.,0.104)),0.131,0.027)
        # Scrolled corbel supporting the projecting verge.
        for u in (0.834,1.627,2.393):
            z = 1.717-0.72*u
            box(WHITE,(-0.185,u*sign,z),(0.298,0.131,0.131))
            beam(PINE,(-0.046,u*sign,z-0.231),(-0.299,u*sign,z),0.067,0.079)
            nail(sign*u,z+0.124,-0.374)
        p = (-0.362,sign*2.784,-0.238)
        tube(WHITE, [(*add(p,(0.,sign*y,z)),0.028) for y,z in bezier((0.,0.),
             ((0.023,-0.133),(-0.079,-0.163),(-0.12,-0.09),6),
             ((-0.163,-0.022),(-0.098,-0.041),(-0.099,-0.076),4))],6)
    plate(WHITE,(-0.389,0.,1.814),[(-0.203,-0.029),(0.,-0.29),(0.203,-0.029),
          (0.161,0.036),(0.,0.149),(-0.161,0.036)],0.081,FACE,bevel=0.014)
    cylinder(BRASS,(-0.437,0.,1.783),X,0.049,0.034,12)
    proxy((-0.017,0.,0.423),(0.049,2.315,0.837))


def build(name, draw):
    parts.clear()
    colliders.clear()
    draw()
    colors = {k:v for k,v in COLORS.items() if parts[k].indices}
    export(Path('target') / (name+'.glb'),colors,'Frottle / '+name)


if __name__ == '__main__':
    build('port',gate)
    build('vindskiva',header)
