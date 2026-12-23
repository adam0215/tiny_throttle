#!/usr/bin/env python3
"""A coastal parish church. Nave to the east, clock and porch to the west."""
from math import cos, sin, tau, pi, atan2
from pathlib import Path
import sys

from scenery import (
    X, Y, Z, add, beam, box, cylinder, export, loft, mul, plate,
    proxy, rod, shell, tube,
)

LIME = 'Limewash@24'
DRESSING = 'Sandstone@24'
STONE = 'Foundation@21'
TILE = 'Clay@23'
FLASH = 'Lead@19'
GLASS = 'Leaded glass@15'
DOOR = 'Stained oak@17'
BRONZE = 'Copper@9'
GOLD = 'Brass@9'
SHADE = 'Vents@7'
PAINT = {
    LIME: (224,218,194), DRESSING: (192,180,158), STONE: (119,111,101),
    TILE: (144,67,48), FLASH: (61,68,72), GLASS: (53,78,92),
    DOOR: (82,50,35), BRONZE: (66,108,97), GOLD: (215,171,81), SHADE: (28,30,30),
}


def courses():
    # A battered rubble base, two narrow string courses and a rendered wall.
    for z, h, extra, surface in [
        (-.642,2.284,.104,STONE),(.511,.169,.149,DRESSING),(.69,.171,.094,LIME),
        (4.132,6.777,0.,LIME),(7.194,.118,.074,DRESSING),(7.396,.192,.155,LIME),
        (7.569,.161,.223,DRESSING)
    ]:
        box(surface,(0.,0.,z),(20.+extra*2,9.2+extra*2,h))
    proxy((0.,0.,2.917),(20.,9.2,9.402))

    # The apse meets the east gable halfway across its last bay. The tiled
    # cap and the raised copper hips describe a faceted half-cone.
    centre = (9.463,0.,0.)
    for z,h,r,surface in [
        (-.694,2.219,3.669,STONE),(.493,.163,3.724,DRESSING),
        (3.034,5.035,3.569,LIME),(5.47,.182,3.716,DRESSING),
    ]:
        cylinder(surface,add(centre,(0,0,z)),Z,r,h,18)
    proxy(add(centre,(0,0,1.874)),(7.114,7.114,7.302),Z,True)
    shell(TILE,centre,Z,[(5.53,0),(5.53,3.966),(5.688,3.966),(7.548,.131),(7.57,0)],18)
    for i in range(-4,5):
        d = (cos(i*tau/18),sin(i*tau/18),0)
        rod(FLASH,add(centre,(0.,0.,7.594)), add(centre,mul(d,3.96),(0.,0.,5.711)),.042,7)
    for i in range(-2,3):
        a = (2*i+.5)*tau/18
        n = (cos(a),sin(a),0)
        jamb(add(centre,mul(n,3.48),(0.,0.,1.43)),n,.49,2.41)

    # Real gable boards, overhanging pitched faces and running cap tiles.
    profile = [(-4.6,7.53),(4.6,7.53),(0.,11.809)]
    plate(LIME,(0,0,0),profile,20.,(Y,Z,X))
    pitch = atan2(4.21,4.6)
    for side in (-1,1):
        up = (0.,side*sin(pitch),cos(pitch))
        across = (0.,cos(pitch),-side*sin(pitch))
        p = (0.,side*2.514,9.584)
        size = (20.812,6.886,.216)
        box(TILE,p,size,(X,across,up))
        proxy(p,size,up)
        for end in (-1,1):
            box(FLASH,add(p,(end*10.367,0.,0.)),(.134,7.011,.362),(X,across,up))
        rod(FLASH,(-10.419,side*5.046,7.179),(10.419,side*5.046,7.179),.092)
        for x in (-8.192,7.913):
            tube(FLASH,[(x,side*5.016,7.211,.064),(x,side*4.979,6.967,.072),
                        (x,side*4.724,6.651,.069),(x,side*4.724,.421,.069),
                        (x,side*4.956,.23,.087)],8)
    rod(TILE,(-10.485,0.,11.992),(10.485,0.,11.992),.145,12)


def jamb(foot,n,r,h,vent=False,doors=False):
    """Build a real arch with an extruded outer ring and recessed quarter lights."""
    t = (-n[1],n[0],0.)
    def point(x,z,depth=.104):
        return add(foot,mul(t,x),mul(n,depth),(0.,0.,z))
    def sill(surf,x,z,w,e,depth,d):
        box(surf,point(x,z,depth),(w,e,d),(t,Z,n))
    def arch(x,z):
        return [(x+cos(pi*i/16),z+sin(pi*i/16)) for i in range(17)]
    surface = DOOR if doors else SHADE if vent else GLASS
    contour = [(-r,0.),(r,0.)] + [(r*x,h+r*z) for x,z in arch(0.,0.)]
    plate(surface,point(0.,0.,.04),contour,.107,(t,Z,n))
    sill(DRESSING,0.,-.073,2*r+.64,.156,.154,.356)
    sill(LIME,0.,-.179,2*r+.404,.081,.109,.246)
    for side in (-1,1):
        sill(DRESSING,side*(r+.09),h*.498,.172,h,.103,.293)
        sill(LIME,side*(r+.157),h+.009,.328,.177,.142,.312)
    top = arch(0.,0.)
    for i,((x,z),(q,k)) in enumerate(zip(top,top[1:])):
        outer = r + (.291 if i in (7,8) else .196)
        ring = [(r*x,h+r*z),(outer*x,h+outer*z),(outer*q,h+outer*k),(r*q,h+r*k)]
        plate(LIME if i%2 else DRESSING,point(0.,0.,.104),ring,.249,(t,Z,n))
    if vent:
        for i in range(11):
            z = (h+r*.91)*(i+.5)/11
            width = max(.08,r**2-max(0.,z-h)**2)**.5
            edge = add(mul(Z,.946),mul(n,.324))
            facing = add(mul(n,.946),mul(Z,-.324))
            box(FLASH,point(0.,z,.14),(width*1.93,.117,.086),(t,edge,facing))
        return
    if doors:
        for i in range(-4,5):
            sill(DOOR,.208*i,h*.479,.166,h*.96,.117,.05)
        for side in (-1,1):
            for z in (.42,1.89):
                sill(FLASH,side*r*.581,z,r*.791,.069,.168,.042)
            cylinder(GOLD,point(side*.194,1.106,.215),n,.088,.094)
    else:
        for x in (-.43,0.,.43):
            sill(FLASH,r*x,h*.5,.047,h,.123,.065)
        for i in range(1,5):
            sill(FLASH,0.,h*i/4,2*r,.047,.124,.066)
    for i in range(1,6):
        a = i*pi/6
        rod(FLASH,point(0.,h,.123),point(r*cos(a),h+r*sin(a),.123),.028,6)
    cylinder(GOLD if doors else DRESSING,point(0.,h,.146),n,r*.18,.148,12)


def nave():
    for side in (-1,1):
        for x in (-6.,-2.,2.,6.):
            jamb((x,4.6*side,1.833),mul(Y,side),.769,3.529)
        for x in [-9.424,-4.,0.,4.,9.424]:
            # Chamfered piers drop in depth twice below the corbel.
            for z,w,d in [(.279,.97,.586),(.699,.931,.559),(1.736,.731,.487),
                          (1.916,.713,.396),(4.362,.692,.347),(4.564,.639,.277),
                          (6.239,.621,.255)]:
                if z == .279:
                    before = (z,w,d)
                    continue
                a,b,c = before
                loft(DRESSING if z-a<.42 else LIME,(x,side*4.564,0.),
                     [(a,b*.5,c,0.),(z,w*.5,d,0.)],.042)
                before = (z,w,d)
            proxy((x,side*4.77,3.),(.709,.452,6.127))
    cylinder(DRESSING,(10.078,0.,9.126),X,1.057,.211,36)
    cylinder(GLASS,(10.225,0.,9.126),X,.908,.098,36)
    for i in range(12):
        a = tau*i/12
        rod(LIME,(10.29,0.,9.126),(10.29,.911*cos(a),9.126+.911*sin(a)),.044,6)
    cylinder(LIME,(10.323,0.,9.126),X,.133,.09)


def tower():
    p = (-11.,0.,0.)
    loft(LIME,p,[(-1.6,2.828,2.828,0.),(.512,2.828,2.828,0.),
                 (7.103,2.713,2.713,0.),(7.418,2.634,2.634,0.),
                 (14.018,2.634,2.634,0.)],.178)
    proxy((-11.,0.,6.21),(5.486,5.486,15.577))
    for z,d,h,surface in [
        (.151,2.934,.74,STONE),(.548,2.948,.165,DRESSING),
        (7.116,2.841,.187,DRESSING),(7.275,2.761,.108,FLASH),
        (13.628,2.762,.162,DRESSING),(13.815,2.851,.194,LIME),(14.003,2.984,.204,FLASH)
    ]:
        loft(surface,p,[(z-h/2,d,d,0.),(z+h/2,d+.024,d+.024,0.)],.234)
    jamb((-13.828,0.,.331),mul(X,-1.),1.082,2.686,doors=True)
    for j in range(3):
        step = (-14.14-j*.481,0.,.135-j*.172)
        box(STONE,step,(.793,3.006,.251))
        proxy(step,(.793,3.006,.251))
    for n in (Y,mul(Y,-1.),mul(X,-1.),X):
        foot = add(p,mul(n,2.639))
        t = (-n[1],n[0],0.)
        jamb(add(foot,(0.,0.,10.488)),n,.834,1.933,vent=True)
        if n == X:
            continue
        centre = add(foot,mul(n,.057),(-.726 if n[0]==0 else 0.,0.,8.957))
        shell(FLASH,centre,n,[(-.048,0.),(-.048,1.105),(.109,1.105),(.136,1.052),(.136,0.)],36)
        shell(GOLD,centre,n,[(.139,1.014),(.159,.994),(.145,.963)],40)
        for i in range(12):
            a = tau*i/12
            out = add(mul(t,cos(a)),mul(Z,sin(a)))
            base = add(centre,mul(n,.151))
            beam(GOLD,add(base,mul(out,.768)),add(base,mul(out,.933)),.063,.033)
        for angle,r in ((.274,.62),(2.12,.813)):
            end = add(base,mul(t,r*cos(angle)),mul(Z,r*sin(angle)))
            beam(GOLD,base,end,.062,.047)
        cylinder(GOLD,add(centre,mul(n,.179)),n,.084,.093)
    # A curved copper shoulder climbs from a broad square cornice into an
    # octagonal lantern. The folded seams follow the profile all the way up.
    rings = [(14.09,3.126),(14.277,3.071),(14.54,2.372),(14.928,1.866),
             (15.32,1.591),(15.743,1.521),(15.868,1.621)]
    loft(BRONZE,p,[(z,r,r,0.) for z,r in rings],.361)
    for side in (-1,1):
        for k in (-.827,-.377,0.,.377,.827):
            for axis in (X,Y):
                t = (axis[1],axis[0],0.)
                tube(FLASH,[(*add(p,mul(axis,side*(r+.016)),mul(t,k*r),(0.,0.,z)),.025)
                            for z,r in rings],6)
    proxy((-11.,0.,14.617),(4.023,4.023,1.096))
    cylinder(SHADE,(-11.,0.,16.82),Z,1.302,2.079,8)
    cylinder(BRONZE,(-11.,0.,17.644),Z,1.551,.217,8)
    for j in range(8):
        cylinder(BRONZE,(-11.,0.,15.995+.205*j),Z,1.362,.068,8)
    for i in range(8):
        d = (cos(i*tau/8),sin(i*tau/8),0.)
        rod(BRONZE,add(p,mul(d,1.34),(0.,0.,15.789)),add(p,mul(d,1.34),(0.,0.,17.742)),.108,8)
    profile = [(17.615,1.73),(17.778,1.747),(18.126,1.356),
               (18.765,1.011),(19.458,.736),(22.297,.114),(22.492,0.)]
    shell(BRONZE,p,Z,profile,8)
    for i in range(8):
        a = i*tau/8
        tube(FLASH,[(-11.+cos(a)*r,sin(a)*r,z,.023) for z,r in profile],6)
    for z,r,h in [(16.743,1.464,2.523),(18.482,1.191,1.283),(19.898,.639,1.603),
                  (21.384,.279,1.644),(22.817,.127,1.317)]:
        proxy((-11.,0.,z),(2*r,2*r,h),Z,True)
    shell(GOLD,p,Z,[(22.192,0.),(22.289,.162),(22.411,.201),(22.536,.151),(22.619,0.)],12,True)
    rod(GOLD,(-11.,0.,22.416),(-11.,0.,23.956),.069)
    rod(GOLD,(-11.,-.558,23.401),(-11.,.558,23.401),.069)


if __name__ == '__main__':
    courses()
    nave()
    tower()
    output = Path(sys.argv[1]) if len(sys.argv)>1 else Path('target/chapel.glb')
    export(output, PAINT, 'Bohuslan parish church')
