#!/usr/bin/env python3
"""Timber dining pavilion. The two open doors align across a 2.26 m aisle."""
from math import cos, sin, pi, atan2
from pathlib import Path
import sys

from scenery import (
    X, Y, Z, add, beam, box, cylinder, export, loft, mul, parts, plate,
    proxy, rod, shell, tube,
)

OCHRE = 'Ochre siding@26'
CREAM = 'Ivory edge@26'
GREEN = 'Door frame@26'
WOOD = 'Oak@17'
TILES = 'Clay@23'
LEAD = 'Flashing@9'
GLASS = 'Glazing@15'
CLEAR = 'Sea windows@29'
LAMP = 'Milk glass@2'
CANVAS = 'Canvas@4'
WHITE = 'Sailcloth@4'
PAINT = {
    OCHRE: (206,137,67), CREAM: (230,223,197), GREEN: (31,74,63),
    WOOD: (131,88,56), TILES: (157,62,42), LEAD: (68,72,72),
    GLASS: (52,72,85), LAMP: (243,198,132), CANVAS: (37,91,78), WHITE: (237,218,180),
    CLEAR: (31,78,88),
}


def walls():
    # Projecting, stepped sills each side of the fully retractable doors.
    for side in (-1,1):
        for end in (-1,1):
            def wall(material,y,z,w,d,h):
                box(material,(end*4.045,side*y,z),(w,d,h))
            wall(OCHRE,3.54,.397,5.789,.219,.794)
            wall(GREEN,3.562,.131,5.818,.259,.25)
            wall(CREAM,3.579,.779,5.868,.324,.141)
            wall(GREEN,3.626,.876,5.862,.158,.057)
            wall(OCHRE,3.543,3.431,5.861,.231,.842)
            wall(CREAM,3.538,3.126,5.881,.308,.181)
            wall(CREAM,3.635,3.706,5.811,.278,.173)
            proxy((end*4.081,side*3.548,1.916),(5.819,.218,3.832))
            for j in range(4):
                x = end*(1.191 + j*1.904)
                box(CREAM,(x,side*3.552,1.917),(.217,.304,3.834))
                box(GREEN,(x,side*3.714,1.967),(.117,.044,2.273))
                for z in (.951,2.982):
                    box(CREAM,(x,side*3.568,z),(.271,.373,.161))
            for j in range(3):
                x = end*(2.143 + j*1.904)
                box(CLEAR,(x,side*3.515,1.946),(1.718,.014,2.252))
                for k in (-1,0,1):
                    box(CREAM,(x+.566*k,side*3.55,1.949),(.047,.132,2.109))
                for z in (1.846,2.53):
                    box(CREAM,(x,side*3.548,z),(1.799,.136,.047))
                # Applied cover battens catch the low western sun.
                for k in range(-4,5):
                    box(OCHRE,(x+.182*k,side*3.665,.471),(.045,.044,.456))
        box(OCHRE,(0.,side*3.556,3.242),(2.315,.264,1.153))
        proxy((0.,side*3.556,3.242),(2.315,.264,1.153))
        box(CREAM,(0.,side*3.571,2.743),(2.524,.36,.175))
        for end in (-1,1):
            box(GREEN,(end*1.093,side*3.53,1.341),(.136,.35,2.682))
            # The folded door leaves sit flat against the interior.
            box(GREEN,(end*1.644,side*3.361,1.298),(1.027,.1,2.584))
            box(GLASS,(end*1.644,side*3.294,1.647),(.811,.048,1.481))
        box(OCHRE,(side*6.912,0.,1.911),(.221,7.218,3.822))
        proxy((side*6.912,0.,1.911),(.221,7.218,3.822))
        plate(OCHRE,(side*6.913,0.,0.),[(-3.65,3.79),(3.65,3.79),(0,6.42)],.216,(Y,Z,X))
        for d in (-1,1):
            box(CREAM,(side*7.016,d*3.598,1.947),(.191,.211,3.895))
        for j in range(-19,20):
            y = .173*j
            h = 6.232 - abs(y)*.719
            box(OCHRE,(side*7.035,y,h*.5),(.048,.041,h))
        box(CREAM,(side*7.045,0.,3.543),(.142,7.459,.185))
        # Porthole and projecting oval fish sign with brass eye.
        centre = (side*7.08,0.,4.612)
        normal = mul(X,side)
        shell(CREAM,centre,normal,[(.01,0.),(.01,.864),(.129,.816),(.14,.711),(.086,.633)],32)
        cylinder(GLASS,add(centre,mul(normal,.076)),normal,.648,.051,32)
        box(CREAM,add(centre,mul(normal,.131)),(.063,.064,1.35))
        box(CREAM,add(centre,mul(normal,.131)),(.063,1.35,.065))
        fish = [(-1.114,0.),(-.639,-.302),(.043,-.407),(.947,-.163),
                (1.188,.009),(.574,.319),(.163,.386),(-.398,.342)]
        plate(GREEN,(side*7.148,0.,2.287),fish,.169,(Y,Z,X),bevel=.043,edge=CREAM)
        plate(GREEN,(side*7.152,0.,2.287),[(-1.682,-.412),(-.964,0.),(-1.682,.412)],
              .167,(Y,Z,X),bevel=.045,edge=CREAM)
        cylinder(CREAM,(side*7.245,.637,2.372),normal,.097,.058)
        cylinder(GREEN,(side*7.281,.637,2.372),normal,.042,.032)


def roof():
    pitch = atan2(2.608,3.626)
    for side in (-1,1):
        up = (0.,side*sin(pitch),cos(pitch))
        across = (0.,cos(pitch),-side*sin(pitch))
        p = (0.,side*2.008,4.981)
        size = (14.874,4.976,.179)
        box(TILES,p,size,(X,across,up))
        proxy(p,size,up)
        box(WOOD,add(p,mul(up,-.091)),(14.599,4.839,.059),(X,across,up))
        for x in (-7.408,7.408):
            box(CREAM,add(p,(x,0.,0.)),(.141,5.021,.312),(X,across,up))
            box(LEAD,add(p,(x,0.,0.),mul(up,.169)),(.184,5.051,.051),(X,across,up))
        rod(LEAD,(-7.396,side*3.997,3.431),(7.397,side*3.997,3.431),.071)
        for i in range(-15,16):
            beam(WOOD,(.469*i,side*4.006,3.289),(.469*i,0.,6.212),.072,.133)
    for i in range(-17,18):
        x = i*.428
        shell(TILES,(x,0.,6.524),X,[(-.224,.146),(.138,.134),(.168,.152),(.219,.152)],10)
    for x in [-5.91,-3.19,-1.34,1.34,3.19,5.91]:
        beam(GREEN,(x,-3.609,3.634),(x,3.609,3.634),.189,.212)
        for d in (-1,1):
            beam(GREEN,(x,0.,6.219),(x,d*2.989,3.609),.169,.138)
            beam(GREEN,(x,d*3.57,2.719),(x,d*2.624,3.634),.128,.128)
        beam(GREEN,(x,0.,6.221),(x,0.,3.621),.121,.121)
    x = 4.897
    box(LEAD,(x,.652,6.284),(.657,.661,1.621))
    box(CREAM,(x,.652,7.086),(.793,.822,.144))
    cylinder(LEAD,(x,.652,7.348),Z,.219,.407)
    shell(LEAD,(x,.652,7.346),Z,[(.128,.346),(.249,.082),(.249,0.)],14)
    proxy((x,.652,6.464),(.657,.661,2.132))


def awning():
    # Tensioned strips sag between their anchors, with alternating sewn
    # scallops and a timber roller behind the front trim.
    def cloth(x,t):
        return (x,-3.679-1.947*t,3.292-.403*t-.104*sin(pi*t))
    width = 13.971/31
    for i in range(31):
        x = (i-15)*width
        mat = CANVAS if i%2 else WHITE
        for j in range(5):
            a,b = cloth(x-width*.5,j/5),cloth(x+width*.5,j/5)
            c,d = cloth(x+width*.5,(j+1)/5),cloth(x-width*.5,(j+1)/5)
            parts[mat].face((a,d,c,b))
            parts[mat].face((a,b,c,d))
        before=None
        for j in range(9):
            knot=x+width*(j/8.-.5)
            top=cloth(knot,1.)
            points=(add(top,(0.,-.068,-.168-.109*sin(pi*j/8.))),top)
            if before:
                a,b=before
                c,d=points
                parts[mat].face((a,c,d,b))
                parts[mat].face((a,b,d,c))
            before=points
    rod(LEAD,(-6.984,-5.606,2.814),(6.984,-5.606,2.814),.056)
    proxy((0.,-4.659,3.023),(13.952,1.988,.135),(0.,-.201,.979))
    for x in (-6.836,-4.099,-1.341,1.341,4.099,6.836):
        rod(CREAM,(x,-3.654,2.751),(x,-5.6,2.814),.026,7)
        rod(CREAM,(x,-3.694,3.212),(x,-5.6,2.814),.026,7)
    for side in (-1,1):
        for x in (-3.81,3.81):
            p = (x,side*1.681,0.)
            rod(LEAD,add(p,(0.,0.,2.698)),add(p,(0.,0.,5.04)),.018,6)
            shell(GREEN,p,Z,[(2.398,.327),(2.451,.316),(2.562,.154),
                             (2.623,.073),(2.759,.049),(2.789,0.)],16)
            shell(LAMP,p,Z,[(2.218,.029),(2.286,.127),(2.435,.104)],12,True)


def interior():
    # A curved counter, kick rail and pendant-lit bar behind the open bay.
    for z,dx,dy,h,mat in [
        (.124,.622,2.539,.219,GREEN),(.594,.553,2.493,.815,WOOD),
        (1.046,.699,2.612,.108,CREAM)
    ]:
        loft(mat,(-4.352,0.,0.),[(z-h/2,dx,dy,0.),(z+h/2,dx,dy,0.)],.311)
    proxy((-4.352,0.,.542),(1.284,5.117,1.086))
    for y in range(-12,13):
        box(GREEN,(-3.775,y*.166,.578),(.074,.042,.822))
    rod(LEAD,(-3.591,-2.179,.241),(-3.591,2.179,.241),.042,8)
    for y in [-1.766,-.596,.595,1.768]:
        x=-3.023
        shell(LEAD,(x,y,0.),Z,[(.016,.246),(.049,.252),(.083,.041),(.681,.041),(.71,.136)],12)
        cylinder(GREEN,(x,y,.734),Z,.216,.072)
        proxy((x,y,.389),(.336,.336,.746),Z,True)
    for z in (1.167,1.768,2.317):
        box(WOOD,(-6.526,0.,z),(.512,5.376,.093))
        for i in range(-10,11):
            h=.193 + ((i*4837)%21)*.008
            body = GREEN if i%4 == 2 else WOOD if i%3 == 1 else GLASS
            x = -6.472 + .049*sin(i*1.521 + z)
            shell(body,(x,i*.223,z+.046),Z,[(0.,.071),(h,.071),(h+.052,.033),
                   (h+.138,.033),(h+.145,0.)],7)
            if i%4 != 0:
                cylinder(CREAM,(x,i*.223,z+.104+h*.27),Z,.074,h*.46,7)
            cylinder(OCHRE if i%2 else LEAD,(x,i*.223,z+.193+h),Z,.036,.023,7)
    # Cups, saucers, a gooseneck tap and the polished dispensing column.
    for x,y in [(-4.312,-1.89),(-4.467,.688),(-4.376,.978),(-4.156,1.921)]:
        cylinder(CREAM,(x,y,1.11),Z,.115,.019,16)
        shell(CREAM,(x,y,1.124),Z,[(0.,.045),(.032,.065),(.098,.071),
                                    (.099,.063),(.067,.061),(.065,0.)],16)
        cylinder(WOOD,(x,y,1.197),Z,.061,.006,16)
        tube(CREAM,[(x+.051,y,1.205,.008),(x+.093,y,1.201,.008),
                    (x+.095,y,1.164,.008),(x+.052,y,1.158,.008)],6)
    cylinder(LEAD,(-4.827,-.871,1.387),Z,.073,.572,12)
    cylinder(GREEN,(-4.827,-.871,1.64),Z,.082,.124)
    tube(LEAD,[(-4.827,-.871,1.701,.027),(-4.827,-.871,1.736,.027),
               (-4.877,-.871,1.814,.027),(-4.941,-.871,1.827,.027),
               (-5.008,-.871,1.788,.027),(-5.027,-.871,1.732,.027)],10)
    for sign in (-1,1):
        p=(4.591,sign*1.632,.736)
        loft(WOOD,p,[(-.038,1.375,.598,0.),(.037,1.375,.598,0.)],.182)
        proxy(p,(2.75,1.196,.079))
        for x in (3.616,5.579):
            cylinder(LEAD,(x,p[1],.367),Z,.083,.696)
            proxy((x,p[1],.367),(.165,.165,.724),Z,True)
        for side in (-1,1):
            q=add(p,(0.,side*.838,-.304))
            box(GREEN,q,(2.703,.357,.132))
            proxy(q,(2.703,.357,.132))
            for x in (-1.072,1.072):
                box(WOOD,add(q,(x,0.,-.194)),(.126,.289,.394))


if __name__ == '__main__':
    walls()
    roof()
    awning()
    interior()
    output = Path(sys.argv[1]) if len(sys.argv)>1 else Path('target/pavilion.glb')
    export(output, PAINT, 'Bohuslan coffee pavilion')
