#!/usr/bin/env python3
"""The barn's ventilator and projecting hay lift, both authored in metres."""
from math import cos, sin, tau, pi
from pathlib import Path
import sys
from scenery import (
    X,Y,Z,add,beam,box,cylinder,frame,mul,plate,proxy,rod,shell,tube,
)
from carpentry import FACADE, WHITE, SAGE, BRASS, TAR, WOOD, PALETTE, SIDES, write

FALU = "Red ochre@26"
PATINA = "Copper verdigris@19"
HEMP = "Hemp@17"
PALETTE.update({FALU:(147,47,30), PATINA:(75,109,91), HEMP:(199,159,86)})


def rooster(center):
    # The body, comb and tail feathers are cut from flat bronze stock.
    def cut(outline):
        plate(BRASS,center,outline,0.023,FACADE)
    cut([(-0.233,0.107),(-0.155,-0.062),(-0.045,-0.112),(0.094,-0.094),
         (0.178,-0.027),(0.187,0.092),(0.042,0.127)])
    cut([(0.027,0.095),(0.163,0.025),(0.247,0.15),(0.208,0.239),(0.139,0.198)])
    cut([(0.219,0.142),(0.339,0.156),(0.221,0.201)])
    for i in range(3):
        x=0.134+i*0.047
        cut([(x-0.017,0.19),(x+0.021,0.198),(x+0.013,0.282)])
    for i in range(4):
        h=0.189-i*0.027
        tip=-0.486+0.024*i
        cut([(tip,0.038-i*0.051),(-0.346,0.116-i*0.041),(-0.141,-0.014),
             (-0.108,0.059),(-0.274,h),(-0.401,h-0.037)])
    cylinder(TAR,add(center,(0.201,0.,0.183)),Y,0.011,0.027,8)
    for dx in SIDES:
        rod(BRASS, add(center,(dx*0.056,0.,-0.06)), add(center,(dx*0.074,0.,-0.197)),0.012,6)


def cupola():
    # Chamfered base let into the roof. The open space between the slats
    # remains visible from below, through to the dark central flue.
    shell(FALU,(0,0,0),Z,[(-0.47,0.),(-0.47,0.818),(0.278,0.818),
          (0.341,0.751),(0.361,0.751),(0.361,0.)],8)
    proxy((0.,0.,0.413),(1.57,1.57,1.76),Z,True)
    cylinder(WHITE,(0,0,0.365),Z,0.865,0.117,8)
    cylinder(TAR,(0,0,0.798),Z,0.444,0.914,8)
    cylinder(WHITE,(0,0,1.329),Z,0.838,0.136,8)
    for i in range(8):
        a=tau*i/8
        pos=(cos(a)*0.742,sin(a)*0.742,0.)
        rod(WHITE,add(pos,(0,0,0.413)),add(pos,(0,0,1.257)),0.057,8)
        spindle=add(pos,(0.,0.,0.397))
        shell(SAGE,spindle,Z,[(0.,0.074),(0.09,0.074),(0.145,0.054)],8)
    for j in range(6):
        z=0.467+j*0.128
        shell(FALU,(0,0,z),Z,[(0.,0.747),(0.017,0.747),(0.113,0.593),
              (0.091,0.579),(-0.006,0.712),(0.,0.747)],8)
    shell(PATINA,(0,0,0),Z,[(1.39,0.),(1.39,0.969),(1.445,0.97),(1.526,0.654),
        (1.681,0.401),(1.844,0.163),(2.143,0.043),(2.157,0.)],8)
    for i in range(8):
        a=tau*i/8
        tube(PATINA,[(cos(a)*r,sin(a)*r,z,0.019) for z,r in
            [(1.438,0.981),(1.526,0.654),(1.681,0.401),(1.844,0.163),(2.135,0.045)]],6)
    proxy((0.,0.,1.469),(1.733,1.733,0.25),Z,True)
    proxy((0.,0.,1.693),(0.896,0.896,0.318),Z,True)
    shell(BRASS,(0,0,0),Z,[(1.891,0.05),(1.981,0.041),(2.018,0.086),
        (2.064,0.104),(2.119,0.086),(2.162,0.022),(2.737,0.017),(2.803,0.)],12,True)
    rod(BRASS,(-0.601,0.,2.346),(0.547,0.,2.346),0.016)
    plate(BRASS,(0.,0.,2.346),[(0.447,-0.081),(0.642,0.),(0.447,0.081)],0.023,FACADE)
    rooster((0.,0.,2.531))
    proxy((0.,0.,2.256),(0.089,0.09,0.978),Z,True)
    proxy((0.,0.,2.491),(0.91,0.041,0.364))


def haylift():
    # x spans the hay door. y points out of the gable. z=0 at the sheave.
    hub=(0.,0.856,0.)
    beam(WOOD,(0.,-0.19,0.384),(0.,1.265,0.384),0.168,0.173)
    for side in SIDES:
        x=side*1.12
        box(FALU,(x,0.064,0.019),(0.143,0.154,1.519))
        beam(WHITE,(x,0.,0.336),(x,1.427,0.336),0.166)
        beam(WOOD,(x,0.101,-0.571),(x,1.188,0.337),0.121)
        beam(WHITE,(x*1.24,1.452,0.253),(0.,1.452,1.126),0.133)
        edge=1.433*side
        u=(cos(0.548),0.,-side*sin(0.548))
        n=(side*sin(0.548),0.,cos(0.548))
        center=(edge*0.5,0.727,0.716)
        box(TAR,center,(1.718,1.572,0.076),(u,Y,n))
        proxy(center,(1.718,1.572,0.076),n)
        for i in range(6):
            a=add(center,mul(n,0.045),(0.,-0.771+i*0.308,0.))
            rod(PATINA,add(a,mul(u,-0.85)),add(a,mul(u,0.85)),0.017,6)
        for z,y in [(0.335,0.189),(0.297,1.132),(-0.413,0.235)]:
            cylinder(TAR,(x,y,z),X,0.046,0.19,8)
        box(TAR,add(hub,(side*0.103,0.,0.209)),(0.026,0.118,0.472))
        cylinder(BRASS,add(hub,(side*0.119,0.,0.)),X,0.058,0.043,8)
        proxy((x,0.71,0.308),(0.141,1.411,0.147))
        proxy((x,0.169,-0.219),(0.143,0.217,0.881))

    shell(TAR,hub,X,[(-0.082,0.189),(-0.082,0.261),(-0.058,0.257),(-0.046,0.233),
                     (0.046,0.233),(0.058,0.257),(0.082,0.261),(0.082,0.189),(-0.082,0.189)],22)
    cylinder(TAR,hub,X,0.071,0.186,14)
    for i in range(7):
        a=tau*i/7
        rod(TAR,hub,add(hub,(0.,cos(a)*0.213,sin(a)*0.213)),0.018,7)
    line=[(0.,0.016,0.25,0.017)]
    for i in range(15):
        a=pi*i/28
        line.append((0.,0.856+sin(a)*0.25,cos(a)*0.25,0.017))
    line.append((0.,1.106,-0.481,0.017))
    tube(HEMP,line,8)
    shell(TAR,(0.,1.106,-0.493),Z,[(-0.057,0.028),(-0.031,0.041),(0.018,0.038),
        (0.044,0.027)],10)
    tube(TAR,[(0.078*sin(i*0.299),1.106,-0.609+0.075*cos(i*0.299),0.02-i*0.00067)
              for i in range(17)],8)
    proxy((0.,0.851,0.042),(0.206,0.536,0.761))


if __name__ == "__main__":
    name=sys.argv[1]
    {"cupola":cupola,"haylift":haylift}[name]()
    write(Path(f"target/{name}.glb"),name)
