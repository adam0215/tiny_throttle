#!/usr/bin/env python3
"""Wheeled MIG set with a captive gas bottle, feed drum and a returned torch."""
from math import cos, sin, tau
from pathlib import Path
from random import Random
import sys

from finish import Decals
from scenery import (
    X, Y, Z, add, beam, bezier, box, cylinder, export, loft, mul, plate,
    proxy, rod, shell, tube,
)

BODY, CAP, IRON = "Casing@4", "Grille@7", "Wheel rims@19"
ALLOY, STEEL, COPPER = "Zinc@10", "Charcoal@10", "Copper wire@10"
BOTTLE, WHITE, RUBBER = "Cylinder@4", "White enamel@4", "Hose@7"
PAINT = {
    BODY: (226, 98, 36), CAP: (39, 43, 42), IRON: (92, 81, 69),
    ALLOY: (171, 173, 166), STEEL: (66, 75, 79), COPPER: (194, 125, 62),
    BOTTLE: (32, 99, 121), WHITE: (221, 223, 212), RUBBER: (23, 24, 24),
}
RNG = Random(4002)


def chassis():
    # A bent pan joins the rear axle, the caster forks and the bottle saddle.
    loft(STEEL, (0,0,0), [(.179,.682,.332,0),(.206,.706,.357,0),
                         (.259,.704,.357,0),(.272,.686,.349,0)], .034)
    proxy((0,0,.225), (1.376,.688,.096))
    for x,r,offset in [(-.414,.206,.387),(.544,.092,.259)]:
        for side in (-1,1):
            axle = (x,side*offset,r)
            axis = mul(Y, side)
            shell(RUBBER, axle, axis,
                  [(-.047,.54*r),(-.046,.92*r),(-.029,r),
                   (.028,r),(.049,.89*r),(.052,.51*r)], 20, smooth=True)
            cylinder(IRON, axle, axis, .612*r, .097, 16)
            cylinder(ALLOY, add(axle,mul(axis,.049)), axis, .391*r, .029, 16)
            cylinder(STEEL, add(axle,mul(axis,.069)), axis, .202*r, .028, 6)
            proxy(axle,(2*r,2*r,.124),axis,True)
            if x > 0.:
                rod(STEEL, add(axle,(0,0,.063)), (x+.034,side*offset,.211), .044, 9)
                for dy in (-.058,.058):
                    beam(ALLOY,add(axle,(0,dy,0)),add(axle,(.039,dy,.111)),.021,.067)
            else:
                for i in range(6):
                    a = tau*i/6
                    cylinder(CAP, add(axle,(.106*cos(a),side*.051,.106*sin(a))),
                             axis,.015,.013,8)
    rod(STEEL,(-.414,-.439,.206),(-.414,.439,.206),.047)


def cabinet():
    at = (.203,0,0)
    loft(CAP,at,[(.259,.433,.289,0),(.311,.468,.321,0),(.831,.468,.321,0),
                 (.863,.43,.294,0)],.059)
    loft(BODY,at,[(.341,.423,.329,0),(.799,.423,.329,0),(.846,.421,.319,0)],.044)
    proxy(add(at,(0,0,.567)),(.925,.653,.592))
    for side in (-1,1):
        outward = mul(Y,side)
        p = (.209,side*.337,.577)
        skin = Decals(p,mul(X,-side),Z)
        skin.stripe(CAP,0,.074,.742,.138)
        skin.stencil(WHITE,(.21,.074),"210",.084,depth=.009)
        for j in range(8):
            box(CAP,add(p,(-.241+j*.061,0,-.116)),(.024,.017,.122))
        for x in (-.341,.341):
            for z in (-.191,.191):
                cylinder(ALLOY,add(p,(x,0,z)),Y,.015,.027,6)
        for _ in range(13):
            skin.wear(IRON,RNG,RNG.uniform(-.349,.349),RNG.uniform(.156,.207),
                      RNG.uniform(.019,.064),.033,depth=.006)
        tube(ALLOY,bezier((.402,side*.286,.821,.018),
            ((.456,side*.286,1.116,.018),(.664,side*.284,1.146,.018),
             (.69,side*.281,.784,.018),10)),7)
    for y in (-.187,-.065,.062,.183):
        cylinder(ALLOY,(.673,y,.683),X,.049,.036,12)
        cylinder(CAP,(.701,y,.683),X,.039,.037,12)
        cylinder(WHITE,(.722,y+.013,.705),X,.009,.009,7)
    for z in (.353,.401,.449,.497,.545):
        box(STEEL,(.678,.061,z),(.028,.344,.024))
    for y in (-.221,-.101):
        cylinder(COPPER,(.681,y,.464),X,.051,.041,12)
        cylinder(RUBBER,(.719,y,.464),X,.043,.054,12)
    box(IRON,(.678,0,.791),(.025,.356,.075))
    box(WHITE,(.693,.079,.791),(.014,.152,.051))


def gas():
    p = (-.482,0,0)
    shell(BOTTLE,p,Z,[(.251,0),(.252,.124),(.288,.146),(.367,.151),
                       (1.478,.151),(1.54,.136),(1.588,.092),(1.609,.052),
                       (1.647,.051),(1.647,0)],18,True)
    proxy(add(p,(0,0,.948)),(.302,.302,1.375),Z,True)
    cylinder(WHITE,add(p,(0,0,1.463)),Z,.154,.094,16)
    cylinder(COPPER,add(p,(0,0,1.67)),Z,.043,.124,8)
    cylinder(BODY,add(p,(0,0,1.752)),Z,.082,.039,12)
    rod(COPPER,add(p,(0,-.147,1.684)),add(p,(0,.151,1.684)),.027)
    for side in (-1,1):
        axis = mul(Y,side)
        dial = add(p,mul(axis,.151),(0,0,1.697))
        cylinder(STEEL,dial,axis,.076,.061,14)
        cylinder(WHITE,add(dial,mul(axis,.032)),axis,.062,.013,14)
        a = add(dial,mul(axis,.044))
        rod(CAP,a,add(a,(-.029*side,0,.032)),.006,5)
        beam(IRON,(-.266,side*.229,.273),(-.335,side*.17,1.107),.041)
    for z in (.511,1.027):
        cylinder(IRON,add(p,(0,0,z)),Z,.164,.063,16)
        box(STEEL,(-.306,0,z),(.119,.349,.071))
    tube(RUBBER,bezier((-.482,.11,1.682,.014),
        ((-.637,.212,1.513,.014),(-.67,.221,.481,.014),(-.181,.226,.572,.014),14)),6)


def feeder():
    drum = (.131,0,1.145)
    for side in (-1,1):
        y = .149*side
        cylinder(STEEL,add(drum,(0,y,0)),Y,.247,.043,20)
        cylinder(ALLOY,add(drum,(0,y,0)),Y,.116,.061,14)
        cylinder(CAP,add(drum,(0,y,0)),Y,.058,.081,8)
    cylinder(COPPER,drum,Y,.213,.268,23)
    for j in range(8):
        cylinder(COPPER,add(drum,(0,-.118+j*.033,0)),Y,.224,.017,18)
    proxy(drum,(.485,.485,.32),Y,True)
    plate(IRON,(.131,.222,1.026),[(-.186,-.174),(.193,-.174),
          (.073,.176),(-.063,.176)],.047,(X,Z,mul(Y,-1)),bevel=.012,edge=ALLOY)
    rod(STEEL,add(drum,(0,.166,0)),add(drum,(0,.235,0)),.053,9)
    # Return the torch lead over a hook. The coils share an actual helical path.
    rod(IRON,(.22,-.221,.812),(.22,-.501,.984),.029,9)
    coil = [(.22+.291*cos(t),-.417-.009*t,.663+.291*sin(t),.019)
            for t in (tau*j/24 for j in range(49))]
    tube(RUBBER,bezier((.743,-.221,.464,.022),
        ((.964,-.238,.438,.019),(.964,-.414,.391,.019),coil[0],9)),7)
    tube(RUBBER,coil,7)
    tube(RUBBER,bezier(coil[-1],((.557,-.531,.258,.019),(.872,-.395,.488,.018),
                                  (.757,-.35,.776,.018),9)),7)
    rod(BODY,(.757,-.35,.776),(.612,-.31,1.044),.037)
    rod(COPPER,(.612,-.31,1.044),(.47,-.255,1.144),.019)


if __name__ == "__main__":
    chassis()
    cabinet()
    gas()
    feeder()
    dest = Path(sys.argv[1]) if len(sys.argv)>1 else Path("target/welder.glb")
    export(dest, PAINT, "Tiny Throttle wire feed welding cart")
