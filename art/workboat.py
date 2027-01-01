#!/usr/bin/env python3
"""A 20.7 m harbour tug. Positive X points to the bow, Z=0 is the waterline.

The half-breadth curve and the moulded sections drive the hull plating,
deck, fenders and rub rails together. Dimensions and paint are in SI and
display RGB. Run from the repository root with Python 3.
"""
from math import cos, sin, tau, pi
from pathlib import Path
from random import Random
import sys

from operators import controls
from finish import Decals
from scenery import (
    X, Y, Z, add, beam, box, cross, cylinder, export, frame, length, loft, mul, parts,
    proxy, rod, shell, sub, tube, unit,
)


NAVY = "Baltic blue@0"
OXIDE = "Antifouling@19"
RED = "Signal red@4"
IVORY = "Wheelhouse@4"
DECK = "Deck grey@3"
GLASS = "Smoke blue@15"
PANE = "Wheelhouse glazing@29"
IRON = "Cast iron@19"
STEEL = "Galvanized@10"
BLACK = "Rubber@7"
LINE = "Hemp@17"
LAMP = "Warm white@2"
PAINT = {
    NAVY: (27, 73, 83),
    OXIDE: (153, 55, 37),
    RED: (218, 68, 34),
    IVORY: (239, 230, 200),
    DECK: (89, 113, 109),
    GLASS: (53, 89, 97),
    PANE: (31, 78, 88),
    IRON: (61, 64, 69),
    STEEL: (161, 168, 165),
    BLACK: (27, 29, 30),
    LINE: (159, 126, 84),
    LAMP: (255, 195, 110),
}


def breadths():
    # Cubic Bézier runs from the transom to the stem. Parameterisation
    # tightens at the two ends of the waterline where the flare changes.
    p = (-10.21, 0.21)
    yield p
    for a, b, q, count in [
        ((-10.18, 2.45), (-9.03, 3.17), (-6.77, 3.25), 11),
        ((-4.45, 3.34), (1.36, 3.46), (4.11, 3.12), 10),
        ((6.72, 2.797), (9.13, 1.17), (10.35, 0.073), 13),
    ]:
        for i in range(1, count+1):
            t = i / count
            u = 1 - t
            yield add(mul(p,u**3), mul(a,3*u*u*t), mul(b,3*u*t*t), mul(q,t**3))
        p = q


def deck(x):
    return 1.58 + 0.36 * (x/10)**2 + 0.37 * max(0, x/10)**3


def moulding(x, width, sign):
    # Half breadth at each vertical station. Canted sides, a turn of
    # bilge, a flat boot stripe and an inward roll at the rubbing rail.
    z = deck(x)
    aft = max(0, -x/10)**4
    fore = max(0, x/10)**3
    for height, scale, flare, finish in [
        (-1.78, 0.38, -1.32, None),
        (-1.58, 0.65, -1.19, OXIDE),
        (-1.16, 0.83, -0.75, OXIDE),
        (-0.52, 0.927, -0.47, OXIDE),
        (0.117, 0.967, -0.34, OXIDE),
        (0.241, 0.976, -0.31, IVORY),
        (z - 0.427, 0.994, -0.134, NAVY),
        (z - 0.353, 1.018, -0.129, IRON),
        (z - 0.177, 1.018, -0.105, BLACK),
        (z - 0.126, 1., -0.034, IRON),
        (z, 1., 0., NAVY),
        (z + 0.596, 0.982, 0.054, NAVY),
        (z + 0.667, 0.989, 0.064, IVORY),
        (z + 0.667, 0.949, 0.064, IVORY),
        (z + 0.582, 0.949, 0.054, NAVY),
        (z, 0.963, 0., DECK),
    ]:
        yield (x + (fore - aft * 0.57)*flare, sign * width * scale, height), finish


def hull():
    stations = list(breadths())
    rng = Random(21)
    inner = []
    keel = []
    for sign in (-1, 1):
        sections = [list(moulding(x, y, sign)) for x,y in stations]

        def normal(i, j):
            left = sections[max(0, i-1)]
            right = sections[min(len(sections)-1, i+1)]
            tang = sub(right[j][0], left[j][0])
            rise = sub(sections[i][j][0], sections[i][j-1][0])
            return mul(unit(cross(rise, tang)), sign)

        for i,(a,b) in enumerate(zip(sections,sections[1:])):
            for j in range(1,len(a)):
                finish = a[j][1]
                corners = [a[j-1][0], a[j][0], b[j][0], b[j-1][0]]
                u,v = normal(i,j), normal(i+1,j)
                parts[finish].face(corners[::sign], [u,u,v,v][::sign])
            # Draught marks and chipped boot topping follow the actual
            # bevel of each strake, including the flare at the stem.
            low, high = a[5][0], a[6][0]
            tangent = sub(b[5][0],low)
            up = unit(sub(high,low))
            right = mul(unit(tangent),-sign)
            outward = unit(cross(right,up))
            mid = add(low,mul(tangent,.5),mul(outward,.022))
            marks = Decals(mid,right,up)
            if low[0] < 7.28 <= b[5][0][0]:
                for j in range(6):
                    h = .078+.2*j
                    marks.stripe(IVORY,0,h,.138 if j%2 else .214,.035)
                    if j in (0,1,4):
                        marks.stencil(IVORY,(.19,h),{0:"2",1:"4",4:"10"}[j],.124)
            if -9.5 < low[0] < 9.9:
                for _ in range(rng.randint(1,4)):
                    x = rng.uniform(-.4,.4)*length(tangent)
                    marks.wear(OXIDE,rng,x,rng.uniform(-.096,.04),
                               rng.uniform(.049,.291),rng.uniform(.016,.099),vertices=7)

        inner.append([row[-1][0] for row in sections])
        keel.append([row[0][0] for row in sections])
        for end in (sections[0],sections[-1]):
            for (a,_),(b,finish) in zip(end,end[1:]):
                u,v = (a[0],0,a[2]), (b[0],0,b[2])
                facing = -sign if end is sections[0] else sign
                parts[finish].face([u,a,b,v][::facing])

        # Oval scuppers cut the dark line below the cream gunwale.
        for x in (-7.81,-6.27,-4.76,-1.34,1.08,3.38,5.31):
            j = min(range(len(stations)), key=lambda k:abs(stations[k][0]-x))
            px,py = stations[j]
            a,b = stations[j-1],stations[j+1]
            axis = unit((b[0]-a[0],sign*(b[1]-a[1]),0.))
            out = mul(cross(Z, axis), sign)
            p = (px,sign*py,deck(px)+0.183)
            box(BLACK, p, (0.54,0.039,0.135), (axis,cross(Z,axis),Z))
            for side in (-1,1):
                cylinder(BLACK,add(p,mul(axis,side*0.27)),out,0.067,0.038,10)

    for rows, mat, winding in [(inner,DECK,1), (keel,OXIDE,-1)]:
        a,b = rows
        for i in range(1,len(a)):
            parts[mat].face([a[i-1],a[i],b[i],b[i-1]][::winding])

    # The hull narrows rapidly at the bow. Short proxies leave the two
    # open water passages alongside it clear instead of boxing in the beam.
    for left,right,width in [
        (-10.05,-9.41,3.74), (-9.41,-8.60,5.36), (-8.60,-6.88,6.12),
        (-6.88,3.74,6.64), (3.74,5.03,6.07), (5.03,6.14,5.49),
        (6.14,7.48,4.52), (7.48,8.49,3.42), (8.49,9.43,2.24),
        (9.43,10.36,0.89),
    ]:
        x = (left+right)*0.5
        h = deck(x)
        proxy((x,0,h*0.5-0.44),(right-left,width,h+0.88))
        for side in (-1,1):
            proxy((x,side*(width*0.5-0.12),h+0.305),(right-left,0.23,0.62))


def chain(q, tie):
    """Interlocking ovals from the gunwale pin to a tyre shackle."""
    u,v,w = frame(sub(tie,q))
    span = length(sub(tie,q))
    links = max(3,round(span/.164))
    pitch = span/links
    for i in range(links):
        x = add(q,mul(w,pitch*(i+.5)))
        axis = u if i%2 else v
        path = [add(x,mul(axis,.052*cos(t)),mul(w,pitch*.637*sin(t)))+(.018,)
                for t in (tau*j/8 for j in range(8))]
        tube(IRON,path,4,closed=True)


def fenders():
    # Hollow tyre fenders are hung from shackles with unequal chain lengths.
    for side in (-1,1):
        for i,(x,beam_,radius) in enumerate([
            (-8.18,3.056,0.645),(-6.07,3.29,0.74),(-3.92,3.33,0.683),
            (-1.34,3.359,0.728),(1.36,3.32,0.62),(3.48,3.2,0.686),(5.64,2.84,0.607)
        ]):
            p = (x,side*(beam_+0.243),1.01+0.127*sin(1.43*i+side))
            normal = unit((0.273 if i == 6 else -0.19 if i == 0 else 0.,
                           side,-.074-.079*sin(1.95*i+side)))
            profile = [
                (-.184,.53),(-.219,.79),(-.138,.986),(-.031,1.),
                (-.008,.964),(.017,1.),(.139,.992),(.213,.91),
                (.233,.822),(.23,.677),(.179,.523),(-.184,.53),
            ]
            shell(BLACK,p,normal,[(z,r*radius) for z,r in profile],22,True)
            proxy(p,(radius*2,radius*2,0.411),normal,True)
            shell(BLACK,p,normal,[(.222,.762*radius),(.252,.719*radius),
                                  (.228,.673*radius)],22)
            # A worn shoulder. The grooves stop at the two sidewalls.
            u,v,_ = frame(normal)
            for j in range(22):
                angle = tau*(j+.16*i)/22
                radial = add(mul(u,cos(angle)),mul(v,sin(angle)))
                tangent = cross(normal,radial)
                at = add(p,mul(radial,radius*.997))
                def tread(x,y):
                    return add(at,mul(tangent,x+.28*y),mul(normal,y))
                parts[BLACK].face([tread(-.038,-.142),tread(.028,-.142),
                                   tread(.038,.142),tread(-.037,.142)])
            if i in (0,3,5):
                angle = 1.53*i+side
                up = add(mul(u,cos(angle)),mul(v,sin(angle)))
                origin = add(p,mul(normal,.244),mul(up,.841*radius))
                wall = Decals(origin,cross(up,normal),up)
                wall.stripe(LINE,0,0,.143,.024)
                wall.stripe(IRON,-.052,-.032,.04,.027)
            for s in (-1,1):
                q = (x+s*0.52,side*beam_,deck(x)+0.514)
                tie = add(p,(0.318*s,.171*side,0.733*radius))
                chain(add(q,mul(Y,.141*side)),tie)
                cylinder(STEEL,q,Y,0.078,0.246,8)
                cylinder(IRON,add(q,(0,side*.124,0)),Y,.056,.073,6)
                tube(STEEL,[add(tie,(.081*cos(t),.042*side,.142*sin(t)))+(.019,)
                            for t in (tau*j/10 for j in range(10))],5,closed=True)

    # Bow rubber stack. A braided line keeps the rolls on their saddles.
    for d in (0.,0.488):
        for s in (-1,1):
            a = (10.42,0.,1.279+d)
            b = (9.39,1.227*s,1.253+d)
            c = (8.16,2.081*s,1.121+d)
            rod(BLACK,a,b,0.289,14)
            rod(BLACK,b,c,0.271,14)
            # Steel cheeks behind the rollers and a captive end washer.
            rod(IRON,add(b,(-.03,0,0)),(8.829,.614*s,1.51+d),.161)
            rod(IRON,c,(7.891,1.211*s,1.484+d),.163)
            cylinder(IRON,c,sub(c,b),.231,.087,16)
            cylinder(BLACK,add(c,mul(unit(sub(c,b)),.066)),sub(c,b),.118,.063,10)
            for j in range(4):
                u = 0.18+j*0.208
                center = add(mul(a,u),mul(b,1-u))
                cylinder(IRON, center, sub(a,b),0.302,0.047,12)


def portholes():
    for side in (-1,1):
        out = mul(Y,side)
        for x in (0.22,1.409,2.68,3.901):
            p = (x,side*2.087,2.959)
            shell(IRON,p,out,[
                (-0.07,0.316),(0.066,0.307),(0.098,0.263),(0.094,0.219)
            ],19)
            cylinder(GLASS,add(p,mul(out,0.054)),out,0.229,0.056,19)
        p = (-0.825,side*2.106,2.546)
        box(STEEL,p,(0.981,0.077,1.832))
        box(IVORY,add(p,mul(out,0.084)),(0.854,0.103,1.703))
        box(GLASS,add(p,(-0.037,side*0.145,0.431)),(0.429,0.041,0.437))
        for z in (-0.61,0.51):
            cylinder(IRON,add(p,(0.448,side*0.151,z)),Z,0.076,0.18,8)
        box(IRON,add(p,(-0.237,side*0.193,-0.067)),(0.22,0.071,0.068))


def deck_lantern(p):
    """Caged bulkhead light under the spray lip, clear of the door swing."""
    cylinder(IRON, add(p, (0,0,.057)), Z, .123, .063, 10)
    cylinder(LAMP, p, Z, .091, .088, 10)
    cylinder(STEEL, add(p, (0,0,-.055)), Z, .101, .023, 10)
    for j in range(5):
        a = tau*j/5
        cylinder(IRON, add(p, (.096*cos(a),.096*sin(a),0)), Z, .009, .108, 5)


def bridge():
    # Rounded deckhouse with an overhanging spray lip. The upper panes
    # rake outwards to keep the bridge instruments out of the reflection.
    loft(IVORY,(1.57,0,0),[
        (1.48,3.15,2.103,0.), (3.51,3.15,2.103,0.), (3.75,3.08,2.02,0.),
    ],0.327)
    proxy((1.57,0,2.62),(6.16,4.16,2.28))
    portholes()
    loft(RED,(1.57,0,0),[(3.582,3.32,2.267,0.),(3.783,3.32,2.267,0.)],0.285)
    loft(DECK,(1.57,0,0),[(3.783,3.27,2.244,0.),(3.84,3.267,2.244,0.)],0.285)
    at = (1.971,0.,0.)
    loft(IVORY,at,[
        (3.83,2.16,1.82,0.), (4.56,2.17,1.84,0.), (4.678,2.21,1.868,0.)
    ],0.39)
    loft(PANE,at,[(4.656,2.19,1.862,0.),(6.009,2.461,2.002,0.)],0.376,caps=False)
    controls((2.176,0.,4.666),.936,frame=NAVY,trim=STEEL,rubber=BLACK,
            fabric=DECK,signal=RED)
    # Chart drawers against the rear partition. Keep daylight between
    # their top and the distribution panel mounted under the brow.
    loft(NAVY,(.52,0.,4.657),[(0,.41,1.465,0),(.433,.407,1.492,0)],.117)
    box(IRON,(.444,0.,5.855),(.467,2.807,.297))
    # Keep the watch light below the distribution panel. The separate
    # luminous surfaces are also inputs to the game's local light bake.
    box(IRON,(.598,-.449,5.699),(.189,.539,.063))
    box(LAMP,(.598,-.449,5.658),(.12,.467,.039))
    deck_lantern((-1.625,0.,3.501))
    for y in (-1.036,-.474,.167,.758):
        box(STEEL,(.703,y,5.827),(.057,.447,.116))
        for z in (4.758,4.918):
            box(DECK,(.94,y,z),(.089,.539,.142))
            box(IVORY,(1.001,y,z),(.044,.217,.042))
    for side in (-1,1):
        deck_lantern((-.831,side*2.181,3.501))
        rod(IRON,(1.495,side*1.464,4.66),(1.495,side*1.464,6.042),.044)
        box(DECK,(3.362,side*1.177,4.89),(.718,.693,.482))
        cylinder(IVORY,(3.362,side*1.177,5.178),Z,.151,.117)
        cylinder(BLACK,(3.362,side*1.177,5.223),Z,.111,.074)
    loft(RED,at,[
        (5.989,2.486,2.041,0.),(6.074,2.652,2.172,0.),(6.223,2.66,2.192,0.),
        (6.266,2.52,2.11,0.)
    ],0.421)
    loft(IVORY,at,[(6.246,2.507,2.094,0.),(6.319,2.449,2.03,0.)],0.367)
    proxy((1.971,0.,5.03),(4.706,3.94,2.421))
    for side in (-1,1):
        for u in (-1.,-0.51,0.,0.51,1.):
            a = add(at,(u*1.83,side*1.86,4.596))
            b = add(at,(u*2.105,side*2.012,6.052))
            beam(IVORY,a,b,0.094)
        for v in (-1.,-0.33,0.33,1.):
            a = add(at,(side*2.189,v*1.499,4.596))
            b = add(at,(side*2.469,v*1.647,6.052))
            beam(IVORY,a,b,0.094)
        box(BLACK,add(at,(0.,1.853*side,4.658)),(3.673,0.136,0.109))
        box(BLACK,add(at,(2.21*side,0.,4.658)),(0.155,3.031,0.109))
        for facing in (-1,1):
            a = add(at,(1.976*facing,1.766*side,4.625))
            b = add(at,(2.27*facing,1.927*side,6.016))
            beam(IVORY,a,b,0.152)
        binacle = (3.061,side*2.105,6.293)
        box(IRON,binacle,(0.781,0.31,0.219))
        cylinder(RED if side>0 else NAVY,add(binacle,(0.23,0.,0.161)),Z,0.11,0.19,10)
    for y in (-1.,0.,1.):
        rod(BLACK,(4.479,y-0.24,5.959),(4.296,y+0.199,5.164),0.024,6)
        rod(BLACK,(4.266,y-0.173,5.007),(4.318,y+0.334,5.21),0.028,6)


def mast():
    foot = (1.092,0.,6.291)
    crown = (0.672,0.,10.73)
    direction = sub(crown,foot)
    rod(IVORY,foot,crown,0.112,12)
    proxy(mul(add(foot,crown),0.5),(0.216,0.216,4.473),direction,True)
    cylinder(IVORY,(1.089,0,6.468),Z,0.37,0.316)
    for z,span in ((7.242,1.58),(8.731,0.899),(9.624,0.611)):
        x = foot[0]-0.094*(z-foot[2])
        rod(IVORY,(x,-span,z),(x,span,z),0.076,9)
        for side in (-1,1):
            p = (x,side*span,z)
            rod(STEEL,p,(x+0.048,0.,z-0.554),0.038,6)
            cylinder(IRON,add(p,(0,0,0.097)),Z,0.106,0.093,9)
            cylinder(LAMP,add(p,(0,0,0.204)),Z,0.077,0.148,9)
    for side in (-1,1):
        a,b = (0.126,1.617*side,6.29), (0.847,0.,8.78)
        rod(IVORY,a,b,0.062,8)
        rod(IRON,(0.046,side*1.882,6.29),add(crown,(0.,0.,-0.23)),0.019,5)
        light = (4.132,side*1.48,6.505)
        beam(IRON,light,(4.132,side*1.48,6.267),0.111)
        cylinder(STEEL,light,X,0.188,0.274)
        cylinder(LAMP,add(light,(0.146,0.,0.)),X,0.153,0.049)
        cylinder(IRON,(3.749,side*1.817,6.99),Z,0.027,1.439,6)
    cylinder(RED,crown,Z,0.148,0.142,9)
    cylinder(LAMP,add(crown,(0,0,0.183)),Z,0.106,0.236,9)
    cylinder(IRON,(0.679,0.,11.467),Z,0.033,1.37,6)
    cylinder(DECK,(2.568,0.,6.549),Z,0.309,0.583)
    cylinder(IVORY,(2.568,0.,6.867),Z,0.391,0.194)
    box(IVORY,(2.568,0.,7.037),(0.282,2.4,0.148))


def stack(side):
    foot = (-2.332,side*1.73,1.572)
    axis = (-0.183,0.,1.)
    shell(IRON,foot,axis,[(0.,0.42),(3.266,0.43),(4.113,0.344),(4.113,0.282),(3.687,0.282)],17)
    shell(RED,foot,axis,[(2.297,0.461),(3.044,0.461),(3.371,0.441)],17)
    shell(IVORY,foot,axis,[(2.552,0.469),(2.973,0.469)],17)
    for z in (0.17,1.26,2.162):
        cylinder(STEEL,add(foot,mul(unit(axis),z)),axis,0.456,0.124,16)
    proxy(add(foot,mul(unit(axis),2.06)),(0.876,0.876,4.12),axis,True)
    for j in range(7):
        box(IRON,(-1.212,side*2.206,2.22+0.138*j),(0.377,0.091,0.061))


def life_ring(p,side):
    def point(a):
        return add(p,(0.389*cos(a),0.,0.389*sin(a)))
    for i in range(24):
        mat = IVORY if i%6<2 else RED
        rod(mat,point(i*tau/24),point((i+1)*tau/24),0.087,7)
    for dy in (-0.232,0.232):
        box(IRON,add(p,(dy,-0.133*side,0.)),(0.07,0.064,0.801))


def tow_gear():
    # Brake drums, dog clutch, wound towline, bitts and a towing staple.
    center = (-5.703,0.,2.463)
    base = add(center,(0.,0.,-0.675))
    box(IRON,base,(1.951,3.722,0.417))
    proxy(center,(1.837,3.5,1.672))
    cylinder(IRON,center,Y,0.41,3.84,18)
    for side in (-1,1):
        pivot = add(center,(0.,side*1.677,0.))
        box(NAVY,add(pivot,(0.,0.,-0.345)),(1.134,0.357,0.94))
        cylinder(RED,pivot,Y,0.558,0.371,18)
        cylinder(IRON,pivot,Y,0.411,0.396,16)
        cylinder(STEEL,pivot,Y,0.197,0.573,10)
        cylinder(RED,add(center,(0.,side*1.385,0.)),Y,0.817,0.091,22)
        p0 = (-4.362,side*1.91,1.667)
        p1 = (-4.362,side*1.39,3.795)
        rod(IVORY,p0,p1,0.127,9)
        proxy(mul(add(p0,p1),0.5),(0.253,0.253,2.192),sub(p1,p0),True)
    a,b = (-4.362,-1.39,3.795),(-4.362,1.39,3.795)
    rod(IVORY,a,b,0.132,10)
    cylinder(LINE,center,Y,0.628,2.71,20)
    for i in range(-9,10):
        cylinder(LINE,add(center,(0.,0.142*i,0.)),Y,0.663,0.09,16)

    # A ladder and handrail for the engine-room catwalk.
    for side in (-1,1):
        top=(-1.89,side*0.387,4.71)
        bottom=(-2.33,side*0.387,1.612)
        rod(IVORY,bottom,top,0.047,7)
    for j in range(8):
        x,z=-2.307+0.037*j,1.88+j*0.267
        rod(STEEL,(x,-0.364,z),(x,0.364,z),0.04,7)
    for x in (-7.886,6.195):
        for side in (-1,1):
            p=(x,side*1.953,deck(x))
            box(IRON,add(p,(0,0,0.063)),(1.28,0.429,0.169))
            for dx in (-0.319,0.319):
                post=add(p,(dx,0.,0.31))
                cylinder(IRON,post,Z,0.139,0.488,12)
                cylinder(IVORY,add(post,(0,0,0.261)),Z,0.172,0.071,12)
    shell(IRON,(7.61,0.,deck(7.61)),Z,[
        (0.,0.589),(0.191,0.548),(0.27,0.32),(0.546,0.284),
        (0.59,0.408),(0.681,0.418),(0.681,0.),
    ],16)


def railings():
    for side in (-1,1):
        # Foredeck wraps around the bow. At the stern the fairlead opens
        # through a two metre break in the safety rails.
        for points in [
            [(-8.98,2.527),(-7.6,2.91),(-6.07,3.11),(-4.68,3.14),(-3.17,3.14)],
            [(-1.34,3.113),(0.124,3.127),(1.691,3.113),(3.12,3.076),
             (4.49,2.839),(5.72,2.567),(6.92,2.067),(8.244,1.407),(9.226,0.74)],
        ]:
            last = None
            for x,y in points:
                p=(x,y*side,deck(x))
                rod(IVORY,p,add(p,(0,0,1.091)),0.038,7)
                if last:
                    for z in (0.676,1.091):
                        rod(IVORY,add(last,mul(Z,z)),add(p,mul(Z,z)),0.033,6)
                last=p
        a=(-1.44,2.121*side,3.801)
        b=(-1.44,2.121*side,4.82)
        rod(IVORY,a,b,0.036,7)
        rod(IVORY,b,(-0.141,2.121*side,4.82),0.036,7)
        life_ring((-0.758,2.201*side,4.233),side)


def fittings():
    # Keep the ship's number on the flat coaming below the bridge glass.
    for side in (-1,1):
        middle = (2.577,side*1.854,4.193)
        name = Decals(middle,mul(X,-side),Z)
        name.stripe(NAVY,0,0,.931,.486)
        name.stencil(IVORY,(0,0),"21",.337,depth=.021)
        for z in (-.242,.242):
            name.stripe(RED,0,z,1.21,.041,depth=.018)
        for x in (.184,3.54):
            tube(IVORY,[(x,side*y,z,.038) for y,z in
                  [(1.81,4.084),(1.942,4.084),(1.974,4.12),(1.974,4.46),
                   (1.944,4.493),(1.812,4.493)]],7)
        # A low wire guard follows the outside of the bridge roof.
        posts = [(.148,1.582),(1.52,1.773),(2.776,1.773),(3.897,1.556)]
        for x,y in posts:
            rod(IVORY,(x,y*side,6.279),(x,y*side,6.682),.028,7)
            cylinder(IRON,(x,y*side,6.347),Z,.062,.059,10)
        for (x,y),(u,v) in zip(posts,posts[1:]):
            rod(IVORY,(x,y*side,6.661),(u,v*side,6.661),.028,7)
        for x in (.22,1.409,2.68,3.901):
            for j in range(6):
                t = tau*j/6
                p = (x+.258*cos(t),side*2.186,2.959+.258*sin(t))
                cylinder(STEEL,p,Y,.027,.049,6)
        # Guard the two working lines where they pass over the bulwark.
        for x,y,h in [(-8.205,3.113,2.585),(5.876,2.684,2.589)]:
            x0,x1 = x-.217,x+.217
            for a in (x0,x1):
                rod(IRON,(a,(y-.201)*side,h-.329),(a,y*side,h+.169),.068)
            rod(STEEL,(x0,y*side,h-.087),(x1,y*side,h-.087),.061)
    # A mooring warp taken up in overlapping turns on the foredeck.
    warp = [(6.171+.61*cos(t),.326+.441*sin(t),1.85+.0061*t,.049)
            for t in (tau*i/20 for i in range(81))]
    tube(LINE,warp,7)


if __name__ == "__main__":
    hull()
    fenders()
    bridge()
    mast()
    for side in (-1,1):
        stack(side)
    tow_gear()
    railings()
    fittings()
    output = Path(sys.argv[1]) if len(sys.argv)>1 else Path("target/workboat.glb")
    export(output, PAINT, "Tiny Throttle shipyard model")
