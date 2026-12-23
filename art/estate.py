#!/usr/bin/env python3
"""Long-roof estate car. The centre of each wheel arch follows its tyre."""
from math import cos, sin, tau, pi
from pathlib import Path
import sys

from scenery import (
    X, Y, Z, add, beam, box, cylinder, export, loft, mul, parts, plate,
    proxy, rod, shell, tube,
)

BODY = 'Enamel@0'
RUBBER = 'Rubber@7'
GLASS = 'Tint@15'
METAL = 'Brushed@9'
LAMP = 'Reflector@8'
RED = 'Tail lens@0'
AMBER = 'Indicator@0'
PAINT = {
    BODY: (36, 80, 71), RUBBER: (25, 27, 30), GLASS: (31, 51, 62),
    METAL: (164, 167, 174), LAMP: (237, 236, 220),
    RED: (147, 23, 16), AMBER: (204, 89, 15),
}
AXLES = (-1.428, 1.387)


def wheels():
    for x in AXLES:
        for side in (-1, 1):
            axis = mul(Y, side)
            center = (x, .781 * side, .326)
            shell(RUBBER, center, axis, [
                (-.103, 0), (-.103, .271), (-.097, .302), (-.075, .326),
                (.064, .326), (.089, .312), (.101, .284), (.102, .197),
                (.092, .183), (.092, 0)
            ], 32, True)
            shell(METAL, center, axis, [
                (.094, .215), (.111, .219), (.116, .211), (.11, .173),
                (.095, .164), (.095, .137), (.109, .112), (.116, .061), (.116, 0)
            ], 24)
            for i in range(10):
                a = tau * i / 10
                p = (x + .153*cos(a), side*.887, .326 + .153*sin(a))
                cylinder(RUBBER, p, axis, .024, .023, 8)
            cylinder(RUBBER, add(center, mul(axis,.119)), axis, .048, .012)
            cylinder(METAL, add(center, mul(axis,.126)), axis, .033, .009)
            arch = [(x-.377, side*.861,.195,.026)]
            for j in range(21):
                a = pi * (1.-j/20.)
                arch.append((x+.371*cos(a),side*.867,.326+.371*sin(a),.024))
            arch.append((x+.377,side*.861,.195,.026))
            tube(RUBBER, arch, 6)
            proxy(center, (.652,.652,.212), axis, True)


def body():
    # Sections travel from tail to nose. Their lower edge cuts out each
    # wheel arch in the actual body skin. The bonnet tapers in plan and side.
    xs = [-2.267,-2.236,-2.149,-1.92,-.75,.31,1.,1.93,2.104,2.191,2.236]
    for axle in AXLES:
        xs += [axle-.378, axle+.378]
        xs += [axle+.371*cos(pi*i/20) for i in range(21)]
    before = None
    for x in sorted(xs):
        d = min(abs(x-axle) for axle in AXLES)
        edge = .326+max(0.,.371**2-d**2)**.5 if d < .372 else .192
        cut = max(0.,abs(x)-2.07)
        h = .905 - .14*cut - max(0.,x-1.11)*.043
        y = .879-.53*cut
        section = [
            (y-.039, edge), (y-.016, .72), (y, .764),
            (y-.006,h-.071), (y-.028,h-.026), (y-.049,h), (0.,h+.016)
        ]
        section += [(-y,z) for y,z in section[-2::-1]]
        strip = [(x,y,z) for y,z in section]
        if before:
            for j in range(len(strip)-1):
                parts[BODY].face((before[j],before[j+1],strip[j+1],strip[j]))
        else:
            parts[BODY].face(strip[::-1])
        before = strip
    parts[BODY].face(before)
    box(RUBBER,(0.,0.,.252),(4.451,1.329,.121))
    proxy((0.,0.,.528),(4.49,1.73,.659))
    for side in (-1,1):
        for x in [-1.093,-.126,.965]:
            rod(RUBBER,(x,side*.846,.209),(x,side*.868,.758),.007,5)
        for x in (-.94,.014):
            plate(RUBBER,(x,side*.873,.766),[(-.113,-.024),(.113,-.024),(.113,.024),(-.113,.024)],
                  .029,(X,Z,mul(Y,-1)),bevel=.008)
            box(METAL,(x,side*.891,.774),(.159,.019,.016))
        box(RUBBER,(0,side*.873,.732),(4.214,.027,.05))
        box(METAL,(0,side*.862,.857),(4.181,.021,.018))
        box(RUBBER,(.557,side*.886,1.),(.149,.154,.055))
        loft(BODY,(.528,side*.962,1.051),[
            (-.079,.054,.084,0),(-.043,.093,.132,0),(.043,.09,.13,0),(.074,.05,.083,0)
        ],.029)
        box(GLASS,(.433,side*.97,1.054),(.016,.175,.084))


def cabin():
    # The upper cabin narrows in both axes. Black pillars divide the rear
    # quarterlight, door glass and swept front light at the correct rake.
    loft(GLASS,(0,0,0),[
        (.889,.827,1.538,.592),(.941,.822,1.483,.622),
        (1.428,.723,1.219,.797),(1.458,.706,1.184,.809)
    ],.062,(Y,mul(X,-1),Z))
    for side in (-1,1):
        y = side*.827
        for a,b,width,material in [
            (-2.116,-1.973,.105,BODY),(-1.093,-1.047,.062,RUBBER),
            (-.126,-.152,.106,RUBBER),(.936,.37,.09,BODY),
        ]:
            beam(material,(a,y,.878),(b,side*.721,1.465),.071,width)
        rod(METAL,(-2.01,side*.718,1.456),(.397,side*.718,1.456),.017,8)
        for x in (-1.768,-.114):
            box(RUBBER,(x,side*.571,1.568),(.152,.065,.096))
        tube(RUBBER,[(-1.85,side*.571,1.554,.027),(-1.731,side*.571,1.649,.026),
                     (-.135,side*.571,1.649,.026),(-.018,side*.571,1.556,.025)],8)
    loft(BODY,(-.823,0,0),[
        (1.426,1.284,.75,0),(1.482,1.279,.754,0),(1.528,1.244,.709,0),(1.552,1.137,.592,0)
    ],.121)
    for y in (-.406,.24):
        rod(RUBBER,(.86,y,.937),(.818,y+.28,.993),.012,7)
        rod(RUBBER,(.825,y+.046,.99),(.799,y+.505,1.003),.011,6)
    proxy((-.811,0.,1.176),(2.512,1.504,.694))
    proxy((.693,0.,1.038),(.719,1.541,.124),(.696,0.,.716))


def trim():
    for end in (-1,1):
        loft(RUBBER,(end*2.186,0,0),[
            (.227,.087,.746,0),(.302,.163,.871,0),(.438,.157,.899,0),(.502,.106,.855,0)
        ],.076)
        box(LAMP,(end*2.342,0.,.391),(.019,.512,.119))
        for i in range(6):
            box(RUBBER,(end*2.354,-.181+.074*i,.389),(.011,.042,.063))
    for side in (-1,1):
        # A dark bezel, vertically ribbed lens and two reflector bowls.
        center = side*.526
        axes = (Y,Z,X)
        plate(RUBBER,(2.243,center,.677),
              [(-.201,-.112),(.185,-.112),(.205,.107),(-.193,.107)],.068,axes,bevel=.014)
        for y in (center-.084,center+.084):
            shell(LAMP,(2.269,y,.679),X,[(.002,.083),(.009,.079),(.015,.039),(.007,0.)],14)
            cylinder(METAL,(2.278,y,.677),X,.035,.021,12)
        for i in range(-9,10):
            box(LAMP,(2.288,center+.019*i,.677),(.008,.009,.181))
        for z in (.584,.766):
            box(METAL,(2.285,center,z),(.011,.379,.014))
        box(METAL,(2.251,center,.822),(.021,.413,.023))
        box(AMBER,(2.198,side*.751,.674),(.128,.093,.191))
        box(RED,(-2.265,side*.627,.695),(.063,.233,.316))
        box(AMBER,(-2.304,side*.629,.738),(.029,.213,.069))
        box(LAMP,(-2.304,side*.629,.635),(.027,.213,.067))
        box(LAMP,(2.338,side*.562,.376),(.033,.196,.072))
    box(RUBBER,(2.249,0,.679),(.054,.589,.238))
    for z in (.556,.802):
        box(METAL,(2.287,0,z),(.019,.607,.012))
    for y in (-.297,.297):
        box(METAL,(2.287,y,.679),(.019,.016,.248))
    for i in range(-5,6):
        box(METAL,(2.284,i*.049,.686),(.015,.018,.201))
    cylinder(METAL,(2.297,0.,.684),X,.063,.017,16)
    cylinder(BODY,(2.307,0.,.684),X,.046,.009,16)
    rod(METAL,(-2.159,-.448,.963),(-2.149,.409,1.036),.009,7)
    box(RUBBER,(-2.177,-.31,.926),(.053,.081,.017))
    box(RED,(-2.111,0,1.448),(.038,.458,.035))
    box(RUBBER,(-2.286,0,.821),(.045,.344,.074))


if __name__ == '__main__':
    body()
    cabin()
    wheels()
    trim()
    output = Path(sys.argv[1]) if len(sys.argv)>1 else Path('target/estate.glb')
    export(output, PAINT, 'Bohuslan estate')
