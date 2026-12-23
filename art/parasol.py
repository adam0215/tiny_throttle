#!/usr/bin/env python3
"""Pier dining. Cut fabric under tension over radiating ribs and bentwood seats."""
from math import cos, sin, tau, pi
from pathlib import Path
import sys

from scenery import (
    X, Y, Z, add, beam, box, cylinder, export, loft, mul, parts, plate,
    proxy, rod, shell, sub, tube, unit,
)

STRIPE = 'Canvas@4'
CLOTH = 'Linen@4'
WOOD = 'Teak@17'
CHAIR = 'Painted timber@26'
IRON = 'Lacquered steel@3'
METAL = 'Stainless@10'
GLASS = 'Bottle@15'
PAINT = {
    STRIPE: (182,52,36), CLOTH: (241,229,201), WOOD: (147,110,77),
    CHAIR: (31,78,66), IRON: (49,54,51), METAL: (175,179,164),
    GLASS: (75,105,89),
}


def shelter():
    def canvas(i, u, v, down=0.):
        a = (i+u)*tau/12
        pull = sin(pi*u)**1.37
        r = (1.527-.038*pull)*v
        z = 2.933 - .385*v - .199*v**2 - .068*pull*v - down
        return (r*cos(a),r*sin(a),z)

    for i in range(12):
        colour = STRIPE if i%2 else CLOTH
        previous = None
        for column in range(9):
            u = column/8
            points = [canvas(i,u,t) for t in (.044,.139,.312,.536,.823,1.)]
            points.append(canvas(i,u,1.,.112+.081*sin(pi*u)))
            if previous:
                for a,b,c,d in zip(previous,previous[1:],points[1:],points):
                    # Winding on both sides of the cloth permits over- and
                    # under-flight with the normal backface culling policy.
                    parts[colour].face((a,b,c,d))
                    parts[colour].face((d,c,b,a))
            previous = points
        tube(CLOTH,[(*canvas(i,0.,v,-.007),.012) for v in (.04,.19,.42,.67,1.)],5)
        tube(IRON,[(*canvas(i,0.,v,.013),.018) for v in (.04,.19,.42,.67,.992)],6)
        rod(METAL,(0.,0.,2.057),canvas(i,0.,.584,.033),.011,6)
    shell(WOOD,(0.,0.,0.),Z,[
        (.73,.037),(2.018,.037),(2.034,.061),(2.115,.061),(2.145,.037),
        (2.784,.037),(2.822,.095),(2.893,.095),(2.921,.083),(2.983,.031),(3.001,0.)
    ],12)
    proxy((0.,0.,1.821),(.073,.073,2.139),Z,True)
    # Split the sloping canopy so approaching under the rim is possible.
    for z,r,h in [(2.297,1.493,.154),(2.473,1.274,.179),(2.641,.922,.166),(2.805,.487,.183)]:
        proxy((0.,0.,z),(2*r,2*r,h),Z,True)


def chair(a,radius):
    x = (cos(a),sin(a),0.)
    y = (-sin(a),cos(a),0.)

    def p(u,v,z):
        return add(mul(x,radius + u),mul(y,v),(0.,0.,z))

    shell(CHAIR,p(0,0,.443),Z,[(-.037,0.),(-.031,.179),(-.009,.229),(.021,.233),
                               (.038,.199),(.038,0.)],16)
    for sign in (-1,1):
        for end in (-1,1):
            top = p(.108*end,.133*sign,.421)
            rod(WOOD,p(.167*end,.169*sign,.009),top,.019,7)
        tube(WOOD,[(*p(.138,.147*sign,.332),.017),(*p(.147,.163*sign,.556),.017),
                   (*p(.166,.173*sign,.74),.017),(*p(.19,.168*sign,.878),.016)],7)
    for h in (.699,.768,.837):
        tube(CHAIR,[(*p(.132 + .087*cos(j*.28), .215*sin(j*.28),h),.019)
                    for j in range(-4,5)],7,aspect=1.28)
    proxy(p(0.,0.,.435),(.441,.441,.067),Z,True)
    proxy(p(.181,0.,.688),(.212,.212,.414),Z,True)


def places():
    shell(IRON,(0.,0.,0.),Z,[(0.,0.),(.008,.279),(.026,.283),(.051,.241),
                            (.073,.116),(.124,.052),(.684,.052),(.71,.222)],16)
    shell(WOOD,(0.,0.,0.),Z,[(.702,0.),(.702,.547),(.721,.583),(.748,.586),
                            (.768,.567),(.768,0.)],32)
    proxy((0.,0.,.359),(.108,.108,.718),Z,True)
    proxy((0.,0.,.739),(1.163,1.163,.066),Z,True)
    for i,angle in enumerate([.067,1.608,3.271,4.573]):
        chair(angle,(.834,.899,.719,.865)[i])
        x = (cos(angle),sin(angle),0.)
        y = (-sin(angle),cos(angle),0.)
        plate = mul(x,.376)
        shell(CLOTH,plate,Z,[(.769,.077),(.789,.122),(.792,.109),(.778,.071),(.778,0.)],16)
        cylinder(GLASS,add(plate,mul(y,.203),mul(Z,.842)),Z,.047,.145,10)
        for side in (-1,1):
            box(METAL,add(plate,mul(y,.152*side),mul(Z,.772)),(.164,.019,.009),(x,y,Z))
    shell(GLASS,(.12,.105,0.),Z,[(.766,.054),(.987,.054),(1.039,.021),(1.114,.021),
                                  (1.124,.024),(1.132,0.)],10)
    cylinder(CLOTH,(.12,.105,.873),Z,.055,.098,10)


if __name__ == '__main__':
    shelter()
    places()
    output = Path(sys.argv[1]) if len(sys.argv)>1 else Path('target/parasol.glb')
    export(output, PAINT, 'Bohuslan seaside dining')
