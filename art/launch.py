#!/usr/bin/env python3
"""A shallow-draft, hard-chine pilot launch. Forward +X, waterline Z=0."""
from math import cos, sin, tau
from pathlib import Path
import sys

from operators import controls
from finish import Decals
from scenery import X, Y, Z, add, beam, box, cylinder, export, loft, mul, parts, proxy, rod, tube


HYDRO = "Bottom paint@19"
BODY = "Pilot orange@0"
STRIPE = "Ivory@4"
STEEL = "Galvanized@10"
GLASS = "Smoke blue@15"
PANE = "Pilothouse@29"
RUBBER = "Gunwale@7"
DARK = "Iron@19"
PAINT = {
    HYDRO: (92, 48, 36),
    BODY: (234, 103, 26),
    STRIPE: (238, 230, 203),
    STEEL: (168, 179, 185),
    GLASS: (28, 63, 83),
    PANE: (31, 78, 88),
    RUBBER: (23, 24, 26),
    DARK: (53, 56, 61),
}


# Station X, moulded half-breadth, deck height, transverse camber.
LINES = [
    (-5.703, 1.821, 0.974, 0.03),
    (-5.125, 1.907, 0.949, 0.05),
    (-3.82, 1.962, 0.937, 0.07),
    (-1.803, 1.979, 0.921, 0.08),
    (0.836, 1.971, 0.975, 0.08),
    (2.31, 1.831, 1.06, 0.07),
    (3.33, 1.606, 1.177, 0.061),
    (4.219, 1.318, 1.301, 0.049),
    (4.897, 0.949, 1.394, 0.034),
    (5.634, 0.392, 1.473, 0.016),
    (5.993, 0.084, 1.508, 0.),
]


def station(x, beam_, deck, camber, side):
    y = side*beam_
    rake = max(0, x/5.993)**3
    return [
        (x-0.903*rake, 0., -0.74+0.256*rake),
        (x-0.711*rake, y*0.871, -0.21+0.15*rake),
        (x-0.529*rake, y*0.903, 0.109),
        (x-0.167*rake, y*0.97, deck-0.564),
        (x-0.092*rake, y*0.993, deck-0.324),
        (x-0.039*rake, y, deck-0.198),
        (x, y, deck),
        (x, 0., deck+camber),
    ]


def hull():
    for side in (-1,1):
        sections = [station(*s,side) for s in LINES]
        for a,b in zip(sections,sections[1:]):
            for j,mat in enumerate([HYDRO,HYDRO,DARK,BODY,STRIPE,DARK,STEEL]):
                parts[mat].face([a[j],a[j+1],b[j+1],b[j]][::side])
            rod(RUBBER,a[5],b[5],0.139,12)
        for end,winding in [(sections[0],-side),(sections[-1],side)]:
            parts[DARK].face(end[::winding])
        for i in (0,1,2,3,4,5,6):
            a = sections[i][6]
            post = add(a,(0.,0.,0.888))
            rod(STEEL,a,post,0.033,7)
            if i in (0,1,3,4,5,6):
                b = sections[i+1][6]
                for h in (0.425,0.887):
                    rod(STEEL,add(a,(0.,0.,h)),add(b,(0.,0.,h)),0.028,6)
        for x,y,z in [(4.222,1.316,1.302),(4.89,0.961,1.384)]:
            p = (x,y*side,z)
            rod(STEEL,p,add(p,(0,0,0.894)),0.038,6)
        for h in (0.432,0.892):
            rod(STEEL,(4.209,1.308*side,1.301+h),(4.89,0.961*side,1.384+h),0.029,6)
            rod(STEEL,(4.89,0.961*side,1.384+h),(5.547,0.,1.447+h),0.029,6)
        for x,y,z in [(-4.008,1.801,0.98),(3.818,1.317,1.234)]:
            stem = (x,side*y,z+0.09)
            cylinder(DARK,stem,Z,0.098,0.239)
            box(STRIPE,add(stem,(0.,0.,0.112)),(0.387,0.108,0.071))
    for a,b in zip(LINES,LINES[1:]):
        left,w,h,_=a
        right,v,z,_=b
        top=0.5*(h+z)
        proxy(((left+right)*0.5,0.,top*0.5-0.36),(right-left,w+v,top+0.72))


def pilothouse():
    # Projecting rubber seals around the four forward and side panes.
    p=(0.413,0.,0.)
    loft(BODY,p,[
        (0.847,2.52,1.406,0.), (1.47,2.51,1.383,0.),
        (1.904,2.285,1.286,0.)
    ],0.252)
    loft(DARK,p,[(1.882,2.311,1.315,0.),(1.969,2.29,1.314,0.)],0.248)
    loft(PANE,p,[(1.96,2.271,1.293,0.),(2.954,1.994,1.234,0.)],0.192,caps=False)
    controls((1.012,-.232,1.962),.688,frame=DARK,trim=STEEL,rubber=RUBBER,
            fabric=STRIPE,signal=BODY)
    # Engine telegraph cabinet and a padded bench behind the pilot.
    box(DARK,(1.533,.693,2.155),(.438,.642,.397))
    for y in (.478,.67,.862):
        cylinder(STEEL,(1.31,y,2.213),X,.064,.043,12)
        cylinder(RUBBER,(1.276,y,2.213),X,.048,.031,10)
    loft(RUBBER,(-1.001,0.,1.963),[(0,.171,.887,0),(.521,.115,.912,0),
                                  (.572,.088,.876,0)],.087)
    for y in (-.494,.494):
        loft(STRIPE,(-1.008,y,2.478),[(0,.093,.198,0),(.164,.089,.211,0)],.076)
    loft(BODY,p,[
        (2.92,2.092,1.302,0.), (3.036,2.149,1.392,0.),
        (3.125,2.107,1.367,0.), (3.209,1.993,1.269,0.)
    ],0.283)
    proxy((0.413,0.,1.534),(4.802,2.72,1.034))
    proxy((0.413,0.,2.587),(4.158,2.561,1.162))
    for side in (-1,1):
        for x in (-1.,-0.395,0.24,1.):
            a = add(p,(2.034*x,side*1.295,1.942))
            b = add(p,(1.844*x,side*1.232,2.98))
            beam(BODY,a,b,0.099)
        for y in (-1.,0.,1.):
            a = add(p,(2.271*side,1.083*y,1.949))
            b = add(p,(1.981*side,1.064*y,2.97))
            beam(BODY,a,b,0.094)
        box(STRIPE,add(p,(0.,side*1.361,1.567)),(4.492,0.083,0.123))
        rod(RUBBER,(2.424,side*0.347,2.889),(2.619,side*0.694,2.221),0.018,6)
        rod(RUBBER,(2.577,side*0.293,2.37),(2.643,side*0.927,2.161),0.029,6)
        for x in (-0.949,0.039,1.081):
            cylinder(DARK,(x,side*1.409,1.314),Y,0.141,0.132)
            cylinder(GLASS,(x,side*1.469,1.314),Y,0.119,0.048)
    for x in (-1.,1.71):
        box(DARK,(x,0.,3.232),(0.121,2.399,0.123))
    for side in (-1,1):
        box(STRIPE,(0.411,side*1.164,3.324),(3.466,0.077,0.071))
        rod(STRIPE,(-0.74,0.93*side,3.218),(-1.07,0.214*side,4.36),0.061)
        cylinder(STEEL,(1.631,0.989*side,3.414),X,0.121,0.179,16)
        cylinder(STRIPE,(1.734,0.989*side,3.414),X,0.094,0.05,16)
    box(STRIPE,(-1.07,0.,4.364),(0.346,1.161,0.133))
    cylinder(RUBBER,(-1.074,0.,4.616),Z,0.216,0.421)
    cylinder(STRIPE,(-1.074,0.,4.894),Z,0.331,0.223)
    rod(STEEL,(-1.18,0.393,4.334),(-1.318,0.393,5.755),0.026,7)
    proxy((-0.942,0.,4.198),(0.43,0.73,1.782))


def aft_deck():
    for side in (-1,1):
        at=(-3.844,side*1.323,0.981)
        loft(BODY,at,[
            (0.,0.961,0.351,0.), (0.443,0.875,0.329,0.),
            (0.502,0.793,0.327,0.),
        ],0.132)
        box(RUBBER,add(at,(0.,0.,0.526)),(1.48,0.601,0.093))
        proxy(add(at,(0.,0.,0.217)),(1.81,0.722,0.511))
        # Twin outboards, low swim platform, anti-ventilation plates.
        p=(-5.963,side*0.536,0.)
        loft(DARK,p,[
            (-0.568,0.208,0.133,0.),(0.991,0.273,0.191,0.),
            (1.122,0.364,0.317,0.), (1.593,0.403,0.343,0.),
            (1.761,0.318,0.264,0.)
        ],0.108)
        box(STRIPE,add(p,(-0.381,0.,1.471)),(0.093,0.44,0.11))
        box(DARK,add(p,(0.328,0.,0.941)),(0.519,0.393,0.27))
        proxy(add(p,(0.,0.,0.627)),(0.754,0.688,2.239))
        box(STEEL,(-5.914,side*1.416,0.441),(0.817,0.84,0.173))
        rod(DARK,(-5.964,1.436*side,0.369),(-5.672,1.647*side,-0.173),0.048,8)
    for i in range(24):
        def station(t):
            return (-2.137,0.78+0.284*cos(t),1.481+0.284*sin(t))
        rod(BODY if i%6>1 else STRIPE,station(tau*i/24),station(tau*(i+1)/24),0.065,7)


def fenders():
    for side in (-1,1):
        for x,y,z in [(-4.633,1.938,.942),(-.151,1.974,.954),(2.617,1.778,1.095)]:
            out = side*(y+.038)
            eye = (x-.087,side*(y+.024),z+.436)
            tube(STRIPE,[eye+(.021,),(x,side*y,z+.122,.021),
                         (x+.074,out,z-.09,.02)],7)
            # Split the fender into rubber end caps and ribbed vinyl.
            p = (x+.074,out,z-.36)
            cylinder(STRIPE,p,Z,.094,.468,14)
            for end in (-1,1):
                cylinder(DARK,add(p,(0,0,.226*end)),Z,.086,.093,12)
                cylinder(STRIPE,add(p,(0,0,.171*end)),Z,.1,.036,12)
            cylinder(RUBBER,eye,Y,.046,.078,10)
        # Side boards on standoffs carry the launch number.
        at = (-.991,side*1.339,2.149)
        box(STRIPE,at,(.749,.069,.344))
        plate = Decals(add(at,(0,.043*side,0)),mul(X,-side),Z)
        plate.stencil(DARK,(0,0),"04",.232)
        for dx in (-.308,.308):
            cylinder(STEEL,add(at,(dx,0,0)),Y,.025,.167,6)
        # The radar and searchlight plinths tie into the roof ribs.
        box(RUBBER,(1.631,side*.989,3.281),(.185,.21,.169))
        tube(STEEL,[(x,side*1.363,z,.029) for x,z in
             [(-1.288,2.986),(-1.203,3.137),(-1.139,3.164),
              (1.831,3.164),(1.898,3.122),(1.941,3.009)]],7)
        for x in (-.448,.691):
            rod(STEEL,(x,side*1.326,3.061),(x,side*1.363,3.164),.031)
    for y in (-.552,.552):
        rod(STEEL,(-2.914,y,.981),(-2.512,y,1.363),.032)
        rod(RUBBER,(-2.512,y,1.363),(-1.969,y,1.363),.036)


if __name__ == "__main__":
    hull()
    pilothouse()
    aft_deck()
    fenders()
    output=Path(sys.argv[1]) if len(sys.argv)>1 else Path("target/launch.glb")
    export(output, PAINT, "Tiny Throttle pilot launch")
