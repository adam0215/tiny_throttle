#!/usr/bin/env python3
"""Köket, in metres. Chair tenons, rolled rims and hems remain in the near mesh."""
from math import cos, sin, tau, pi, copysign
from pathlib import Path
import sys

from scenery import (
    X, Y, Z, ZERO, add, sub, mul, unit, length, cross, parts, bezier, tube, cylinder, shell,
    proxy, loft, box, export,
)

OAK = "Oiled oak@17"
STAIN = "Fumed oak@17"
BLACK = "Black green lacquer@26"
IVORY = "Ivory enamel@4"
BRASS = "Polished brass@5"
BRUSHED = "Brushed brass@10"
SOCKET = "Bakelite@0"
OPAL = "Opal diffuser@16"
CREAM = "Unbleached linen@7"
RUST = "Madder stripe@7"
PALE = "Linen piping@7"
PLASTER = "Lime render@6"
STEEL = "Brush polished steel@5"
BONE = "Hand glazed stoneware@23"
LEAF = "Fresh cut@0"
OLIVE = "Olive green@0"
CREST = "Meadow flower@4"

PALETTE = {
    OAK: (192, 146, 95), STAIN: (139, 94, 58), BLACK: (35, 36, 31),
    IVORY: (246, 239, 218), BRASS: (251, 204, 119),
    BRUSHED: (225, 175, 95), SOCKET: (27, 29, 28), OPAL: (255, 223, 178),
    CREAM: (218, 204, 174), RUST: (171, 75, 49), PALE: (252, 240, 218),
    PLASTER: (237, 228, 203), STEEL: (164, 170, 172),
    BONE: (226, 205, 176), LEAF: (86, 123, 51), OLIVE: (130, 149, 74),
    CREST: (252, 243, 212),
}


def between(a, b, t):
    return add(a, mul(sub(b, a), t))


def support(a, b, diameter):
    axis = sub(b, a)
    proxy(between(a, b, .5), (diameter, diameter, length(axis)), axis, True)


def surface(paint, rows, *, closed=True, reverse=False, both=False):
    """Connect successive cross sections, with a continuous normal at the seam."""
    across = len(rows[0])

    def normal(i, j):
        a = rows[i][j-1 if closed else max(0, j-1)]
        b = rows[i][(j+1) % across if closed else min(across-1, j+1)]
        c = rows[max(0, i-1)][j]
        d = rows[min(len(rows)-1, i+1)][j]
        return unit(cross(sub(b, a), sub(d, c)))

    normals = [[normal(i, j) for j in range(across)] for i in range(len(rows))]
    for i, row in enumerate(rows[1:]):
        for j in range(across if closed else across-1):
            k = (j+1) % across
            ids = ((i, j), (i, k), (i+1, k), (i+1, j))
            color = paint(i, j) if callable(paint) else paint
            for flip in ([False, True] if both else [reverse]):
                ordered = ids[::-1] if flip else ids
                parts[color].face(
                    [rows[m][n] for m, n in ordered],
                    [mul(normals[m][n], -1 if flip else 1) for m, n in ordered],
                )


def leg(a, b, radius, paint=BLACK):
    """A tapered turning with a small shoulder below the mortise."""
    length_m = length(sub(b, a))
    shell(paint, a, sub(b, a), [
        (t*length_m, r*radius)
        for t, r in [(0, 0), (0, .63), (.007, .73), (.04, .75), (.34, .87),
                     (.69, 1.), (.857, 1.045), (.902, .956), (.946, .92), (1., .92), (1., 0)]
    ], 16, True)
    support(a, b, 1.84*radius)
    cylinder(SOCKET, a, Z, .66*radius, .005, 12)


def pinnstol():
    # Concave saddle. The back is 46 mm narrower than the waterfall edge.
    def seat(r, h, angle):
        def power(v):
            return copysign(abs(v)**.677, v)
        u, v = power(cos(angle)), power(sin(angle))
        return (.232*r*u*(1.+.098*r*v), .218*r*v, h+r*r*(.011*u*u-.008*v))

    sections = [(.052, .412), (.47, .413), (.82, .417), (.931, .421),
                (.974, .426), (.994, .431), (1., .438), (.998, .443),
                (.982, .450), (.951, .453), (.864, .454), (.72, .451),
                (.57, .446), (.34, .442), (.17, .441), (.052, .441)]
    rows = [[seat(r, h, tau*j/48) for j in range(48)] for r, h in sections]
    surface(OAK, rows)
    parts[OAK].face(rows[0][::-1])
    parts[OAK].face(rows[-1])
    proxy((0, 0, .438), (.42, .405, .045))

    for sign in (-1, 1):
        for end in (-1, 1):
            a = (.208*sign, .201*end, .0025)
            b = (.151*sign, .132*end, .442)
            leg(a, b, .0202)
            cylinder(STAIN, add(b, (0, 0, .013-.005*end)), Z, .0105, .0018, 18)
        a = (.184*sign, -.175, .185)
        b = (.184*sign, .175, .185)
        tube(BLACK, [(*a, .011), (.184*sign, 0, .185, .014), (*b, .011)], 12)
        support(a, b, .024)

    # Seven bowed spindles splay towards the steam-bent back.
    def crest(t):
        return (.236*t, -.273+.091*t*t, .897-.036*t*t)

    for i in range(-3, 4):
        t = i/3
        foot = (.165*t, -.18+.046*t*t, .437)
        top = crest(.91*t)
        r = .0134 if abs(i) == 3 else .0091
        tube(BLACK, bezier((*foot, 1.11*r), (
            (*add(foot, (.007*t, -.014, .147)), .862*r),
            (*add(top, (-.021*t, .043, -.145)), .856*r), (*top, r), 7,
        )), 12)
        support(foot, top, 2*r)

    # A continuous oval crest, with radiused ends and flush brass pins.
    curve = [(-1.07, .002), (-1.061, .008), (-1.04, .012)]
    curve += [(i/16, .014+.003*(1-(i/16)**2)) for i in range(-16, 17)]
    curve += [(1.04, .012), (1.061, .008), (1.07, .002)]
    tube(BLACK, [(*crest(t), radius) for t, radius in curve], 16, aspect=1.84)
    for i in range(-3, 3):
        support(crest(i*.35), crest((i+1)*.35), .044)
    for t in [-.912, .912]:
        cylinder(BRASS, add(crest(t), (0, .013, 0)), Y, .005, .006, 16)


def pall():
    # Turned oak top, softly hollowed, carried by a splayed lacquered frame.
    shell(OAK, ZERO, Z, [(.605, 0), (.605, .153), (.606, .172), (.613, .18),
                         (.626, .184), (.639, .181), (.644, .175), (.646, .160),
                         (.645, .136), (.642, .110), (.638, .059), (.637, 0)], 48, True)
    proxy((0, 0, .626), (.36, .36, .042), Z, True)
    for x in (-1, 1):
        for y in (-1, 1):
            leg((.158*x, .158*y, .0025), (.089*x, .089*y, .613), .0207)
        for t, z in [(.134, .219), (.133, .243)]:
            p = (t*x, -t, z)
            q = (t*x, t, z)
            if z > .22:
                p, q = (p[1], p[0], z), (q[1], q[0], z)
            tube(BLACK, [(*p, .0105), (*q, .0105)], 12)
            support(p, q, .021)


def pendel():
    # Shallow spun enamel, rolled edge and a brass E27 cap.
    shell(IVORY, ZERO, Z, [(.109, .032), (.105, .064), (.098, .099),
                            (.086, .142), (.072, .181), (.071, .192), (.074, .194),
                            (.077, .193), (.081, .181), (.096, .141), (.108, .099),
                            (.114, .064), (.116, .036), (.117, 0)], 64, True)
    shell(BRASS, ZERO, Z, [(.106, 0), (.107, .037), (.115, .039), (.126, .039),
                           (.128, .035), (.131, .029), (.133, .028), (.136, .026),
                           (.139, .026), (.14, .027), (.144, .026), (.177, .026),
                           (.179, .027), (.184, .026), (.19, .019), (.192, .012),
                           (.203, .010), (.21, .006), (.21, 0)], 32, True)
    cylinder(BRUSHED, (0, 0, .105), Z, .023, .009, 32)
    shell(OPAL, ZERO, Z, [(0, 0), (.002, .013), (.007, .021), (.015, .029),
                           (.026, .035), (.039, .036), (.049, .034), (.055, .031),
                           (.067, .022), (.079, .016), (.101, .016), (.103, 0)], 32, True)
    proxy((0, 0, .087), (.382, .382, .035), Z, True)
    proxy((0, 0, .102), (.068, .068, .204), Z, True)


def spiskapa():
    # A lime-plastered coving with a concave sweep and two graded cornices.
    # -Y faces into the room. Keep the rear edge flat against the tile.
    def profile(material, levels):
        loft(material, ZERO, [(z, half, depth/2, -depth/2) for z, half, depth in levels], .007)
    profile(IVORY, [
        (.006, .643, .549), (.012, .649, .555), (.024, .649, .555),
        (.029, .638, .544), (.033, .632, .538), (.082, .632, .538),
        (.088, .637, .545), (.093, .643, .552), (.096, .643, .552),
        (.098, .640, .549), (.103, .641, .55), (.112, .652, .561),
        (.125, .652, .561), (.132, .629, .539),
    ])
    proxy((0, -.274, .066), (1.29, .548, .132))
    section = []
    for i in range(25):
        t = i/24
        z = .13 + 1.162*t
        x = .362 + .255*(1-t)**1.89
        d = .356 + .169*(1-t)**2.12
        if i % 4 == 2:
            proxy((0, -d/2, z), (2*x, d, 1.162/6))
        section.append((z, x, d))
    profile(PLASTER, section)
    profile(IVORY, [
        (1.285, .361, .355), (1.298, .371, .368), (1.306, .371, .368),
        (1.316, .393, .384), (1.324, .395, .386), (1.336, .401, .391),
        (1.355, .426, .413), (1.369, .431, .419), (1.375, .432, .420),
        (1.379, .447, .435), (1.391, .447, .435), (1.401, .453, .441),
        (1.411, .459, .447), (1.433, .459, .447),
    ])
    proxy((0, -.210, 1.36), (.853, .42, .146))
    box(STEEL, (0, -.303, .005), (.934, .359, .010))
    for sign in (-1, 1):
        x = .207*sign
        box(SOCKET, (x, -.279, -.0003), (.393, .277, .003))
        for i in range(-18, 19):
            box(STEEL, (x+i*.0105, -.279, -.002), (.0072, .273, .006))
        cylinder(BRUSHED, (sign*.517, -.398, .003), Z, .041, .014, 24)
        cylinder(OPAL, (sign*.517, -.398, -.004), Z, .033, .006, 24)
        box(STEEL, (x, -.370, -.006), (.051, .02, .006))
    for i in range(-2, 3):
        cylinder(SOCKET, (i*.022, -.451, -.001), Z, .0071, .003, 16)


def skalkopp():
    # Cast half-moon cup pull. Its lower lip stands proud of the door.
    rows = []
    for a in range(10):
        theta = 1.553*a/9
        rows.append([(.045*cos(pi*i/24), -.031*sin(pi*i/24)*cos(theta),
                      .037*sin(pi*i/24)*sin(theta)) for i in range(25)])
    # Keep end normals well defined at the two fixing ears.
    for j,row in enumerate(rows):
        row[0] = (.045, -.0005, .0001*j)
        row[-1] = (-.045, -.0005, .0001*j)
    surface(BRASS, rows, closed=False, reverse=True)
    tube(BRUSHED, [(*p, .00165) for p in rows[0]], 8)
    tube(BRUSHED, [(*p, .0021) for p in rows[-1]], 8)
    for sign in (-1,1):
        cylinder(BRASS, (.0465*sign, -.003, .005), Y, .0058, .006, 12)
        cylinder(BRUSHED, (.0465*sign, -.006, .005), Y, .003, .002, 12)
    proxy((0, -.012, .014), (.092, .021, .03))


def blandare():
    # Classic bridge mixer with a swan neck and ceramic quarter-turn levers.
    shell(BRUSHED, ZERO, Z, [(0,0), (0,.036), (.004,.037), (.009,.036),
                              (.011,.032), (.016,.031), (.021,.027),
                              (.029,.026), (.034,.024), (.037,.024),
                              (.039,.026), (.045,.026), (.049,.024),
                              (.119,.024), (.125,.027), (.131,.027), (.134,.025),
                              (.136,.021), (.147,.019), (.15,.016), (.151,0)], 32, True)
    support(ZERO, (0,0,.149), .052)
    points = [(0,0,.14,.0125), (0,0,.284,.0125)]
    points += [(0, .122*(cos(pi*i/32)-1.), .284+.122*sin(pi*i/32), .0125) for i in range(1,33)]
    points += [(0,-.244,.239,.0125)]
    tube(BRASS, points, 24)
    curve = points[:1]+points[1:-1:4]+points[-1:]
    for a,b in zip(curve, curve[1:]):
        support(a[:3], b[:3], .026)
    shell(BRUSHED, (0,-.244,0), Z, [(.227,.011),(.227,.014),(.229,.015),(.236,.015),
                                    (.239,.013),(.244,.014),(.249,.014),(.251,.012)], 24, True)
    cylinder(SOCKET, (0,-.244,.228), Z, .011, .001, 24)
    for sign in (-1,1):
        shell(BRASS, (0,0,.087), mul(X,sign), [(.019,.019),(.032,.019),(.037,.016),
            (.045,.016),(.049,.019),(.054,.019),(.057,.014),(.058,.014),(.061,.019),
            (.073,.019),(.079,.016),(.081,.012),(.083,0)], 24, True)
        q=(.068*sign,0,.087)
        shell(BRASS, q, (0,-.15,1), [(0,.006),(.025,.006),(.03,.005),(.082,.005),
            (.096,.007),(.101,.007),(.104,.005),(.105,0)], 16, True)
        support(q, add(q,(0,-.015,.104)), .012)
    support((-.079,0,.087), (.079,0,.087), .038)


def lopare():
    # A striped, washed-linen runner. Its weave rolls over a 38 mm oak slab.
    edge = [.154, .161, .164, .174, .184, .188, .194, .211, .222, .226]
    widths = [-x for x in edge[::-1]] + [i*.017 for i in range(-8,9)] + edge
    end = [(.503,.003), (.518,.002), (.524,.0018), (.528,.001), (.53,-.01),
           (.531,-.04), (.534,-.09), (.535,-.14), (.535,-.18), (.534,-.215),
           (.535,-.228), (.536,-.231)]
    sections = [(-y,z) for y,z in end[::-1]] + [(i*.042,.003) for i in range(-11,12)] + end

    def cloth(x, y, z):
        t = max(0, -z/.23)
        waves = sin(57*x+y*6+t*3)+.25*sin(83*x-.8*y+5*t)
        hem = max(0, abs(x)-.216)
        return (x + .004*t*sin(12*x+t), y + .009*t*waves,
                z + .0013*waves + .013*t*sin(36*x+y*4) + .238*hem)

    def stripe(i, j):
        if i in (0, len(sections)-2):
            return PALE
        x = abs(.5*(widths[j]+widths[j+1]))
        if .161 < x < .164 or .174 < x < .184 or .188 < x < .194:
            return BLACK
        return CREAM if x < .221 else PALE

    surface(stripe, [[cloth(x,y,z) for x in widths] for y,z in sections], closed=False, both=True)
    for sign in (-1, 1):
        proxy((0, .534*sign, -.114), (.449,.012,.229))


def gardin():
    # Six rings pick up the sewn header. Gravity opens the pleats toward the floor.
    sections = [0,.003,.009,.019,.04]+[j/18 for j in range(1,18)]+[.962,.977,.992,.997,1]
    def pleat(x, t):
        a = tau*(5*x+.041*sin(3*t+9*x)+.028*t*sin(15*x+4*t))
        lift = (.011*sin(13*x)+.005*cos(a)+.008*x)*(1-t)**4
        ripple = (.043+.006*sin(2*t+13*x))*cos(a)+.007*cos(a*2)
        return ((x-.5)*(.31+.123*(1-t)**2)+.009*sin(4*t+6*x),
                ripple+.033*(1-t)+.014*(1-t)*sin(13*x+3*t), 2.682*t+lift)
    surface(lambda i,j: PALE if i in (0,1, len(sections)-2) else CREAM,
            [[pleat(i/70,t) for i in range(71)] for t in sections], closed=False, both=True)
    proxy((0, .018, 1.343), (.376, .111, 2.686))
    for j in range(6):
        x,y,z = pleat(j/5,1.)
        tube(BRASS, [(x, .024*sin(tau*i/16), 2.708+.024*cos(tau*i/16), .0025)
                     for i in range(16)], 7, closed=True)
        cylinder(BRASS, (x, .002, 2.683), Z, .004, .022, 10)
        cylinder(BRASS, (x, .026, 2.677), Y, .003, .064, 8)


def blomstervas():
    # Hand-thrown stoneware with a rolled neck and a pale foot.
    shell(BONE, ZERO, Z, [(0,0), (0,.056),(.006,.061),(.013,.06),(.02,.07),
        (.046,.081),(.083,.088),(.116,.088),(.142,.083),(.166,.072),(.181,.059),
        (.194,.048),(.204,.046),(.216,.048),(.221,.055),(.229,.058),(.233,.057),
        (.236,.052),(.234,.048),(.223,.046),(.216,.042),(.201,.041),(.181,.05),
        (.171,.06),(.169,0)], 44, True)
    shell(IVORY, ZERO, Z, [(.004,.061),(.008,.0615),(.011,.061),(.012,.06)], 36, True)
    cylinder(OLIVE,(0,0,.187),Z,.048,.002,24)
    proxy((0,0,.083), (.168,.168,.166), Z, True)
    proxy((0,0,.198), (.107,.107,.067), Z, True)
    for j in range(11):
        a = j*2.399
        radius = .045+.015*j
        height = .534-.013*j+.043*sin(j*4.)
        root = (.027*cos(a), .027*sin(a), .17)
        end = (radius*cos(a), radius*sin(a), height)
        path = list(bezier((*root,.00245),(
            (*add(root,(0,0,.154)),.00195),
            (end[0]*.91,end[1]*.9,height-.091,.00175),
            (*end,.0012), 8)))
        tube(LEAF, path, 6)
        for k in range(3,8):
            b = a + k*3.481
            x,y,z = path[k][:3]
            span = .051+.021*sin(b)
            def point(t,u):
                width = .011*(sin(t*pi)+.031)
                dx,dy = span*t,width*u
                return (x+dx*cos(b)-dy*sin(b), y+dx*sin(b)+dy*cos(b),
                        z+.023*sin(t*2.04)+.005*t-.0021*abs(u))
            surface(LEAF if k%2 else OLIVE,
                    [[point(t/5, u) for u in (-1.,0.,1.)] for t in range(6)],
                    closed=False, both=True)

        # Compound umbels. Five gently cupped lobes surround each pollen centre.
        for k in range(8):
            phi = k*2.4 + j
            length_m = .012+.0037*k
            seed = add(end,(length_m*cos(phi),length_m*sin(phi),.025+.016*cos(.4*k)))
            tube(OLIVE, [(*end,.0007), (*seed,.00046)], 4)
            for m in range(5):
                b = phi+m*tau/5
                q = seed if m == 0 else add(seed,(.006*cos(b),.006*sin(b),.002*sin(3*b)))
                r = .0038+.0009*sin(k*j+b)
                for n in range(5):
                    angle = b+tau*n/5
                    corners = [q]+[add(q, (r*cos(angle+u), r*sin(angle+u), .0015)) for u in (-.68,0,.68)]
                    parts[CREST if k%3 else IVORY].face(corners)
                    parts[CREST if k%3 else IVORY].face(corners[::-1])
    proxy((0,0,.322), (.107,.107,.176), Z, True)


def ugn():
    # 60 cm built-in fan oven. The window opens onto a full-depth dark cavity.
    for sign in (-1,1):
        box(SOCKET, (.272*sign, .217, .242), (.064, .441, .48))
        box(STEEL, (.302*sign, -.003, .307), (.005, .006, .614))
        box(BLACK, (.271*sign, -.009, .239), (.062, .008, .472))
        for z in [.109, .157, .205, .253, .301, .349]:
            box(STEEL, (.237*sign,.214,z), (.008,.389,.004))
    box(SOCKET, (0, .426, .247), (.51,.042,.493))
    for z in [.033,.438]:
        box(SOCKET, (0,.212,z),(.515,.435,.068))
        box(BLACK, (0,-.008,z),(.488,.009,.067))
    # The cavity and handle are sealed by one proxy. The trim sits outside.
    proxy((0, .216, .309), (.611, .476, .62))
    shell(SOCKET, (0,.382,.246), Y, [(0,0),(0,.094),(.009,.109),(.025,.121)], 32, True)
    for i in range(24):
        a=tau*i/24
        x,z=.077*cos(a),.077*sin(a)
        box(BLACK, (x,.38,.246+z),(.034,.009,.002),((cos(a),0,sin(a)),Y,(-sin(a),0,cos(a))))
    box(BLACK,(0,.211,.12),(.478,.39,.025))
    for x in range(-13,14):
        cylinder(STEEL, (.017*x,.215,.246), Y, .002, .396, 6)
    for y in [.018,.404]:
        cylinder(STEEL, (0,y,.246), X, .003, .475, 8)
    for z in [.006,.466,.611]:
        box(STEEL, (0,-.015,z), (.593,.009,.004))
    box(SOCKET,(0,.023,.541), (.605,.073,.148))
    box(BLACK,(0,-.016,.545),(.598,.009,.111))
    for side in (-1,1):
        x=.191*side
        shell(STEEL,(x,-.018,.552),(0,-1,0), [(0,0),(0,.028),(.006,.029),(.009,.025),
            (.033,.025),(.035,.024),(.036,.021),(.036,0)], 24, True)
        cylinder(SOCKET, (x,-.054,.552), Y,.021,.003,24)
        box(IVORY, (x,-.056,.566),(.002,.003,.009))
        for j in range(-7,8):
            b=.347*j
            box(IVORY, (x+.036*sin(b),-.021,.552+.036*cos(b)),(.002,.002,.0035))
    box(STEEL,(0,-.022,.550),(.123,.003,.054))
    box(SOCKET,(0,-.024,.550),(.119,.003,.050))
    # A quiet seven-segment clock behind the smoked fascia.
    for digit,x in zip(['bc','afgcd','abcdg','abcdef'],[-.035,-.015,.015,.035]):
        for key,u,v in [('a',0,.012),('b',.006,.006),('c',.006,-.006),
                        ('d',0,-.012),('e',-.006,-.006),('f',-.006,.006),('g',0,0)]:
            if key in digit:
                shape=(.010,.002,.0016) if u == 0 else (.0016,.002,.010)
                box(IVORY,(x+u,-.026,.55+v), shape)
    for dz in [-.005,.005]:
        box(IVORY,(0,-.026,.55+dz),(.002,.002,.002))
    for x in [-.243,.243]:
        shell(STEEL,(x,0,.427),(0,-1,0),[(0,.017),(.016,.017),(.023,.011),
            (.053,.011),(.061,.014),(.065,.012)], 18, True)
        cylinder(BRASS, (x,-.023,.427), Y,.012,.003,16)
    shell(STEEL,(0,-.067,.427),X,[(-.264,0),(-.264,.011),(-.261,.013),
            (.261,.013),(.264,.011),(.264,0)], 24, True)
    cylinder(SOCKET,(0,-.067,.427),X,.0135,.455,24)
    support((-.263,-.067,.427),(.263,-.067,.427),.027)
    for x in range(-15,16):
        box(BLACK,(x*.017,-.015,.032),(.012,.008,.003))


def krus():
    # A storage jar with an inset neck, ear handles and an oak lid.
    shell(BONE, ZERO, Z, [(0,0),(0,.062),(.006,.065),(.013,.066),(.028,.075),(.053,.081),
           (.092,.083),(.109,.079),(.124,.069),(.129,.058),(.134,.056),(.149,.057),
           (.154,.062),(.161,.062),(.165,.058),(.165,.055),(.16,.049),(.155,0)], 32, True)
    shell(STAIN,ZERO,Z,[(.161,.052),(.165,.056),(.173,.055),(.176,.052),(.179,0)],32,True)
    cylinder(BRASS,(0,0,.184),Z,.013,.012,16)
    for sign in [-1,1]:
        tube(BONE, [(sign*(.073+.024*sin(pi*i/12)),0,.105+.024*cos(pi*i/12),.007)
                    for i in range(13)], 8)
    proxy((0,0,.089),(.166,.166,.178),Z,True)


def herbarium():
    # An original two-colour block print of a swaying branch. The backing
    # sits against the wall and the oak frame comes 38 mm forward.
    paper, ink = PALE, BLACK
    box(paper,(0,-.012,.507),(.728,.024,1.014))
    box(CREAM,(0,-.0245,.507),(.564,.002,.831))
    proxy((0,-.019,.507),(.744,.038,1.024))
    for sign in (-1,1):
        box(STAIN, (.362*sign,-.021,.507),(.022,.042,1.024))
        box(STAIN, (0,-.021,.507+.501*sign),(.706,.042,.022))
        box(BRASS, (.349*sign,-.031,.507),(.003,.004,.985))
    cylinder(RUST,(.108,-.026,.71),Y,.117,.002,48)

    def xy(t):
        return (-.116+.189*t+.049*sin(6*t),-.028,.104+.766*t)
    tube(ink,[(*xy(i/24),.004-.002*i/24) for i in range(25)], 6)
    for j in range(12):
        t=.092+j*.072
        x,y,z=xy(t)
        side=1 if j%2==0 else -1
        span=min(.207+.056*cos(j),.269-side*x)
        leaf=OLIVE if j%3==0 else LEAF
        for i in range(12):
            def point(u,v):
                return (x+side*u*span,-.03,z+.053*sin(2.12*u)+.033*u+.037*v*sin(pi*u))
            contour=[point(i/12,-1),point((i+1)/12,-1),point((i+1)/12,1),point(i/12,1)]
            parts[leaf].face(contour[::side])
        tube(CREAM, [(*point(i/12,0)[:1],-.0315,point(i/12,0)[2],.0011)
                      for i in range(9)],4)


def save(name):
    xyz = [(x, -ny, z) for part in parts.values() for x, z, ny, *_ in part.vertices]
    xs, ys, zs = zip(*xyz)
    origin = [(min(xs)+max(xs))/2, (min(ys)+max(ys))/2, min(zs)]
    print(name, "base offset", [round(a, 6) for a in origin])
    used = {key: value for key, value in PALETTE.items() if key in parts}
    assert set(used) == set(parts)
    export(Path("target") / (name+".glb"), used, "Köket / "+name)


if __name__ == "__main__":
    objects = {fn.__name__: fn for fn in (pinnstol, pall, pendel, spiskapa, skalkopp, blandare, lopare, gardin, blomstervas, ugn, krus, herbarium)}
    name = sys.argv[1]
    objects[name]()
    save(name)
