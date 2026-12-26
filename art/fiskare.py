"""Coastal net cutter. Raked, projecting bridge over a short working deck."""
from math import cos, sin, tau

from finish import Decals
from coast import fit
from scenery import bezier, frame
from fishing import (
    X, Y, Z, BLACK, COPPER, CREAM, GLASS, HULL, LAMP, NAVY, NET, OAK,
    RAIL, RED, ROPE, SEA, TEAK, WINDOW, add, beam, box, cylinder, hull, line, loft,
    mul, parts, plate, proxy, ring, rod, save, shell, sub, tube, unit,
)


def glazing(a, b, rise):
    """The bridge splays as it rises. Roll two gaskets around each light."""
    base_z, top_z = 2.163, 3.054
    outward = unit((b[1]-a[1], a[0]-b[0], 0.))
    center = (1.018, 0)
    def point(u,v,depth):
        x,y = add(mul(a,1-u),mul(b,u))
        w = v*rise
        return add((x+(x-center[0])*w,y*(1.+w),base_z+v*(top_z-base_z)),mul(outward,depth))

    paths = []
    for pad, offset in [(0.,0.), (0.036,0.), (0.059,0.041), (0.089,0.041), (0.11,0.014)]:
        k = pad
        r = 0.071
        contour = [(k+r,k), (1-k-r,k), (1-k,k+r), (1-k,1-k-r),
                   (1-k-r,1-k), (k+r,1-k), (k,1-k-r), (k,k+r)]
        paths.append([point(u,v,offset) for u,v in contour])
    for outer,inner,material in zip(paths,paths[1:],(CREAM,TEAK,RAIL,BLACK)):
        for i in range(len(outer)):
            parts[material].face((outer[i-1],outer[i],inner[i],inner[i-1]))
    parts[WINDOW].face(paths[-1])
    reveal = [add(p, mul(outward, -0.051)) for p in paths[-1]]
    for j in range(len(reveal)):
        parts[TEAK].face((paths[-1][j-1], paths[-1][j], reveal[j], reveal[j-1]))
    rod(CREAM,point(0,-0.01,0),point(0,1.015,0),0.065,8)
    if a[0]>2.52:
        rod(BLACK,point(0.39,1.05,0.095),point(0.66,0.27,0.092),0.016,6)
        rod(BLACK,point(0.63,0.64,0.093),point(0.69,0.17,0.093),0.024,6)
    if b[1] == a[1] and abs(a[1]) > 1.:
        # Clamped metal eyebrow. A rolled drip edge holds rain away
        # from the rubber seal and stops short of the corner post.
        tube(RAIL, [(*point(u, 1.011, v), 0.023) for u, v in
                    [(0.064, 0.033), (0.113, 0.107), (0.904, 0.107), (0.947, 0.033)]], 6)
    for u, v in ((0.114, 0.071), (0.877, 0.071), (0.877, 0.93), (0.114, 0.93)):
        cylinder(BLACK, point(u, v, 0.046), (*outward[:2], -0.126), 0.014, 0.012, 6)


def wheelhouse():
    """The sight line through the raked windows crosses the wheel and binnacle."""
    loft(TEAK, (2.24, 0., 0.), [(2.14, 0.323, 1.034, 0.),
                               (2.35, 0.36, 1.107, 0.)], 0.119)
    loft(BLACK, (2.24, 0., 0.), [(2.35, 0.373, 1.108, 0.),
                                (2.38, 0.373, 1.108, 0.)], 0.129)
    # Turned spokes on a lightly inclined steering column.
    hub = (1.84, -0.173, 2.441)
    axis = unit((-1., 0., 0.39))
    rod(RAIL, (2.09, -0.173, 2.344), hub, 0.041)
    ring(hub, axis, 0.238, 0.019, TEAK)
    cylinder(RAIL, hub, axis, 0.058, 0.077)
    for k in range(8):
        a = tau * (k + 0.26) / 8
        radial = (-axis[2] * sin(a), cos(a), axis[0] * sin(a))
        rod(RAIL, hub, add(hub, mul(radial, 0.24)), 0.012, 6)
        rod(TEAK, add(hub, mul(radial, 0.232)), add(hub, mul(radial, 0.278)), 0.018, 6)
    shell(RAIL, (2.30, -0.27, 2.38), Z,
          [(0., 0.108), (0.084, 0.098), (0.11, 0.123), (0.13, 0.108)], 16)
    shell(GLASS, (2.30, -0.27, 2.51), Z, [(0., 0.105), (0.053, 0.08), (0.069, 0.)], 16)
    # Two throttles, a hooded chart plotter and its swivelling bracket.
    for j in range(2):
        tip = (2.074 + j * 0.036, -0.734 - j * 0.055, 2.537)
        rod(RAIL, (2.14, tip[1], 2.37), tip, 0.012, 7)
        cylinder((RED, BLACK)[j], tip, Y, 0.033, 0.048, 8)
    fit("plotter", (2.15, 0.54, 2.59), (NAVY, BLACK, SEA, RAIL, CREAM))
    chart = Decals((2.084, 0.54, 2.59), mul(Y, -1), (0.157, 0., 1.))
    chart.patch(OAK, [(-0.18, 0.017), (-0.112, 0.042), (-0.074, 0.096), (-0.18, 0.096)])
    chart.patch(OAK, [(-0.019, -0.062), (0.073, -0.089), (0.101, -0.036),
                      (0.08, -0.02), (0.039, -0.007)])
    chart.patch(CREAM, [(-0.089, -0.044), (-0.046, -0.039), (-0.03, 0.024)])
    chart.stripe(NAVY, 0.146, 0., 0.049, 0.201)
    for k in range(3):
        cylinder((RED, RAIL, CREAM)[k], chart.point(0.148, k*0.055-0.057, 0.006),
                 chart.normal, 0.019, 0.02, 7)
    for y in (0.035, 0.184):
        center = (2.148, y, 2.413)
        axis = (-0.688, 0., 0.725)
        shell(RAIL, center, axis, [(-0.101, 0.071), (0.046, 0.071), (0.059, 0.061)], 10)
        cylinder(CREAM, add(center, mul(axis, 0.062)), axis, 0.051, 0.012, 10)
        spindle = add(center, mul(axis, 0.073))
        rod(RED, spindle, add(spindle, (0.021, y*0.216-0.017, 0.02)), 0.008, 5)

    # Padded pilot chair and belted head rest. The cabin floor is just below
    # the tops of the coamings. Use a dark headliner for bounce and parallax.
    cylinder(RAIL, (1.13, -0.18, 2.24), Z, 0.056, 0.163)
    fit("pilot", (1.13, -0.18, 2.294), (NAVY, BLACK, CREAM, RAIL))
    shell(BLACK, (1.13, -0.18, 2.167), Z,
          [(0., 0.179), (0.029, 0.172), (0.047, 0.084), (0.053, 0.05)], 12)
    for y in (-0.067, -0.293):
        rod(RAIL, (0.915, y, 2.774), (0.915, y, 2.851), 0.012, 7)
    loft(BLACK, (0.915, -0.18, 0.), [(2.838, 0.063, 0.168, 0.),
                                    (2.94, 0.058, 0.148, 0.)], 0.055)
    box(TEAK, (1.037, 0., 3.03), (3.17, 2.381, 0.038))
    for y in (-0.74, 0.74):
        rod(OAK, (-0.42, y, 2.971), (2.527, y, 2.971), 0.025, 8)
        for x in (-0.41, 2.521):
            rod(RAIL, (x, y, 2.965), (x, y, 3.03), 0.022, 6)
    # Headset radio and curled cable hang from the aft panel.
    box(BLACK, (-0.456, 0.44, 2.934), (0.243, 0.415, 0.157))
    box(LAMP, (-0.327, 0.51, 2.934), (0.018, 0.148, 0.043))
    line((-0.41, 0.27, 2.87), (-0.45, 0.04, 2.789), 0.211, 0.013, BLACK)
    box(NAVY, (-0.45, 0.051, 2.806), (0.073, 0.091, 0.143))


def bridge():
    # The lower cabin has a rolled coaming and a varnished sill. The bright
    # edge of the spray cowl casts a continuous shadow over the steering lights.
    c=(1.018,0.,0.)
    loft(CREAM,c,[(0.76,1.904,1.348,0.),(1.017,1.882,1.342,0.),(2.07,1.772,1.268,0.)],0.285)
    loft(HULL,c,[(0.79,1.919,1.364,0.),(1.105,1.889,1.355,0.)],0.291)
    loft(TEAK,c,[(2.054,1.833,1.300,0.),(2.132,1.843,1.314,0.),(2.181,1.787,1.268,0.)],0.203)
    lights = [(2.718,-0.807), (2.718,0.), (2.718,0.807), (2.318,1.207),
              (1.403,1.207), (0.5,1.207), (-0.31,1.207), (-0.677,0.871),
              (-0.677,0.), (-0.677,-0.871), (-0.31,-1.207), (0.5,-1.207),
              (1.403,-1.207), (2.318,-1.207)]
    for i,b in enumerate(lights):
        glazing(lights[i-1],b,0.105)
    wheelhouse()
    loft(CREAM,c,[(3.043,1.956,1.431,0.),(3.136,2.117,1.512,0.),(3.178,2.09,1.49,0.)],0.409)
    loft(HULL,c,[(3.137,2.144,1.534,0.),(3.231,2.121,1.504,0.),(3.272,2.039,1.45,0.)],0.437)
    loft(CREAM,c,[(3.257,2.029,1.449,0.),(3.345,1.905,1.337,0.),(3.4,1.456,0.939,0.)],0.435)
    proxy((1.018,0,2.031),(3.691,2.61,2.502))
    proxy((1.018,0,3.221),(4.13,2.946,0.209))
    for sign in (-1,1):
        for x in (0.47,1.318,2.164):
            p = (x,sign*1.314,1.625)
            out = unit((0.,sign,0.065))
            shell(TEAK,p,out,[(-0.02,0.218),(0.039,0.218),(0.042,0.144)],18)
            ring(add(p,mul(out,0.056)),out,0.167,0.026,RAIL,18)
            cylinder(GLASS,add(p,mul(out,0.044)),out,0.154,0.03,18)
        p = (-0.346, sign*1.386, 1.601)
        fit("krans_far", p, (RED, CREAM, ROPE), (X, mul(Y, -sign), Z))
        for dx in (-0.135, 0.135):
            tube(RAIL, [(p[0]+dx, y*sign, z, 0.018) for y, z in
                        [(1.264, 1.937), (1.331, 1.871), (1.456, 1.87), (1.463, 1.977)]], 7)
        # Two overlapping louvres keep rain and spray out of the
        # enclosed engine compartment under the helm.
        box(NAVY, (1.304, sign*1.301, 1.894), (1.17, 0.064, 0.141))
        for z in (1.864, 1.921):
            box(CREAM, (1.304, sign*1.353, z), (1.082, 0.051, 0.022))
        for x in (0.818, 1.786):
            cylinder(RAIL, (x, sign*1.347, 1.895), Y, 0.023, 0.032, 6)
        for x in (0.25,2.28):
            rod(RAIL,(x,sign*1.543,1.081),(x,sign*1.543,1.447),0.028,6)
        rod(RAIL,(0.25,sign*1.543,1.447),(2.28,sign*1.543,1.447),0.027,6)
        # Enamel name plate on the coaming, numerals aligned to the outward normal.
        box(NAVY,(1.38, sign*1.351, 1.342),(1.093,0.056,0.289))
        Decals((1.38,sign*1.396,1.342),mul(X,-sign),Z).stencil(CREAM,(0,0),"214",0.214)
    # Companionway and latch facing the winch.
    box(TEAK,(-0.864,0.,1.761),(0.127,0.865,1.945))
    box(HULL,(-0.944,0.,1.789),(0.065,0.704,1.814))
    cylinder(RAIL,(-0.98,0.,2.245),X,0.256,0.033,16)
    cylinder(GLASS,(-1.007,0.,2.245),X,0.221,0.036,16)
    rod(RAIL,(-1.044,0.287,1.66),(-1.044,0.103,1.66),0.025,7)


def sling(fender, side, sign, stations):
    # Both ends of the sling pass through the bead. At the top they turn
    # around a thimble drilled into the actual gunwale, including its sheer.
    x = fender[0]+side*0.306
    for (a, ay), (b, by) in zip(stations, stations[1:]):
        if a <= x <= b:
            y = ay+(by-ay)*(x-a)/(b-a)
            break
    else:
        raise ValueError("Sling beyond the end of the gunwale")
    t = x/5.93
    lead = (x, sign*(y*1.014), 1.214+0.399*(t*t+0.46*t**3))
    cylinder(RAIL, lead, Y, 0.057, 0.067, 8)
    eye = add(lead, (0., sign*0.056, 0.))
    ring(eye, X, 0.052, 0.015, RAIL, 9)

    def tyre(dx, dy, dz):
        return add(fender, (side*dx, sign*dy, dz))

    def wrap(dy, dz):
        return add(eye, (0., sign*dy, dz))

    outside = tyre(0.167, 0.134, 0.347)
    inside = tyre(0.124, -0.084, 0.214)
    path = bezier(
        wrap(0.028, 0.018),
        (wrap(0.088, 0.014), tyre(0.227, 0.134, 0.456), outside, 4),
        (tyre(0.091, 0.134, 0.191), tyre(0.116, 0.096, 0.185),
         tyre(0.104, 0.052, 0.185), 3),
        (tyre(0.097, -0.033, 0.185), tyre(0.103, -0.054, 0.19), inside, 2),
        (tyre(0.167, -0.117, 0.292), wrap(-0.027, -0.117), wrap(-0.026, -0.026), 3),
    )
    tube(ROPE, [(*point, 0.016) for point in path], 5, closed=True)


def fishing_gear(stations):
    # Twin trawl gallows carry a grooved drum and the bridle blocks.
    for sign in (-1, 1):
        def p(x,y,z):
            return x,y*sign,z
        points = [p(-5.,1.432,0.827),p(-4.339,1.422,3.691),p(-4.245,1.272,3.89),p(-4.21,0.,3.89)]
        tube(HULL,[(*pos,0.103) for pos in points],10)
        a,b = points[:2]
        proxy(mul(add(a,b),0.5),(0.204,0.204,2.95),sub(b,a),True)
        rod(CREAM,p(-3.644,1.511,0.834),p(-4.315,1.422,3.528),0.064,8)
        line(p(-4.31,1.416,3.64),p(-0.318,1.417,3.201),0.231,0.023,BLACK)
        block = p(-4.327,1.121,3.692)
        cylinder(RED,block,Y,0.196,0.172,14)
        ring(block,Y,0.198,0.034,BLACK,14)
        cylinder(RAIL,block,Y,0.059,0.243,9)
        line(block,p(-3.089,0.849,1.481),0.156,0.018)
        box(SEA,p(-3.095,1.01,1.116),(0.784,0.157,0.837))
        cylinder(RED,p(-3.095,0.909,1.427),Y,0.595,0.071,22)
        cylinder(BLACK,p(-3.095,1.138,1.427),Y,0.201,0.258,12)
        for x in (-5.172,-2.323,0.032,2.844):
            y = {-5.172:1.55,-2.323:1.966,0.032:1.94,2.844:1.477}[x]
            fender=p(x,y+0.14,0.716+0.091*sin(x+sign))
            axis=unit((0.082,sign,0.086))
            fit("tyre", fender, (BLACK,), frame(axis))
            # The raised shoulder bead follows the old maximum width
            # exactly, including where the tyre is hung at a slight cant.
            shell(BLACK, fender, axis, [(0.116, 0.355), (0.122, 0.377),
                                        (0.115, 0.396)], 21, True)
            proxy(fender,(0.928,0.928,0.214),axis,True)
            for d in (-1, 1):
                sling(fender, d, sign, stations)
    proxy((-4.21,0.,3.89),(0.207,0.207,2.784),Y,True)
    # One irregular winding across the entire drum, interrupted by
    # pale header rope. The rounded shoulders finish inside the flanges.
    center = (-3.095, 0., 1.427)
    winding = []
    for i in range(18):
        y = 0.098*i - 0.846
        r = 0.518 + 0.017*sin(i*1.68)
        winding.extend(((y, r-0.037), (y+0.036, r), (y+0.082, r-0.016)))
    shell(NET, center, Y, winding, 17, True)
    for i in range(5):
        y = 0.373*i-0.763
        shell(ROPE, center, Y, [(y-0.028, 0.493), (y-0.019, 0.544),
              (y+0.019, 0.543), (y+0.028, 0.501)], 16, True)
    for side in (-1, 1):
        # Gearbox cover, four retaining bolts and a triangular brace.
        shell(HULL, center, Y, [(side*1.253, 0.165), (side*1.317, 0.165),
              (side*1.324, 0.147), (side*1.324, 0.)][::side], 12)
        for k in range(4):
            a = k*tau/4
            cylinder(RAIL, (-3.095+0.107*cos(a), side*1.332, 1.427+0.107*sin(a)), Y, 0.02, 0.031, 6)
        for sign in (-1, 1):
            beam(HULL, (-3.095+sign*0.509, side*1.073, 0.813), (-3.095, side*1.088, 1.413), 0.083)
    proxy((-3.095,0.,1.36),(1.18,1.18,2.19),Y,True)
    for i in range(10):
        p=(-2.188+0.053*sin(i*1.61),-1.42+0.304*i,1.157+0.086*cos(i*4.86))
        shell(RED if i%3 else CREAM,p,Z,[(-0.213,0.011),(-0.121,0.142),(0.046,0.163),
             (0.164,0.109),(0.193,0.034),(0.22,0.02)],9,True)
    line((-2.2,-1.57,1.43),(-2.2,1.57,1.43),0.23,0.021)


def rig():
    for x,top in [(-0.21,6.897),(4.134,4.545)]:
        low = 3.284 if x<0 else 0.819
        shell(TEAK,(x,0.,0.),Z,[(low,0.093),(low+0.25,0.129),(top-0.8,0.063),(top,0.041)],12)
        proxy((x,0.,(top+low)/2),(0.151,0.151,top-low),Z,True)
        cylinder(LAMP,(x,0.,top),Z,0.082,0.179,10)
        rod(RAIL,(x,-1.071,top-1.44),(x,1.071,top-1.44),0.043,7)
        for sign in (-1,1):
            line((x,0.,top-0.132),(x-0.213,sign*1.04,low+0.008),0.129,0.016,BLACK)
    line((-0.21,0.,6.461),(4.134,0.,4.448),0.42,0.014,BLACK)
    line((-0.21,0.,6.469),(-4.235,0.,3.913),0.364,0.018)
    cylinder(RAIL,(1.731,0.,3.636),Z,0.093,0.634,11)
    shell(CREAM,(1.731,0.,3.83),Z,[(0.,0.028),(0.03,0.361),(0.205,0.378),(0.274,0.331),(0.285,0.)],20)
    cylinder(NAVY,(1.731,0.,3.912),Z,0.382,0.047,20)
    for i in range(3):
        rod(RAIL,(0.43,0.49+i*0.25,3.296),(0.46+i*0.133,0.49+i*0.25,4.618+0.451*i),0.018,6)
    for k in range(4):
        ring((3.47,0.146,0.843+0.057*k),Z,0.419+0.031*sin(k*2),0.031,ROPE,20)
    fit("capstan", (4.72, 0., 0.819), (RAIL, BLACK, ROPE), (mul(X, 1.48), mul(Y, 1.48), mul(Z, 1.641)))
    for side in (-1, 1):
        for x, y in ((4.31, 0.786), (-4.906, 1.228)):
            fit("knap_far", (x, side*y, 0.817), (RAIL, BLACK, RAIL), (mul(X, 1.5), Y, mul(Z, 1.47)))
        # A pair of opposed compressor horns on a rubber-isolated foot.
        stand = (2.103, side*0.941, 3.465)
        cylinder(BLACK, (2.103, side*0.941, 3.365), Z, 0.084, 0.13, 9)
        shell(RAIL, stand, X, [(-0.117, 0.082), (0.066, 0.068), (0.17, 0.046),
              (0.321, 0.087), (0.374, 0.119), (0.406, 0.121), (0.413, 0.105)], 12)
        shell(BLACK, stand, X, [(0.406, 0.105), (0.321, 0.079), (0.26, 0.)], 12)


def cutter():
    stations=hull(11.86,3.98,1.135,1.253,0.385,0.399,0.817)
    bridge()
    fishing_gear(stations)
    rig()
    for sign in (-1,1):
        def stanchion(x,y):
            t=x/5.93
            return x,sign*y,1.27+0.399*(t*t+0.46*t**3)
        peak = [stanchion(*s) for s in stations[15:]]
        for x,y,z in peak[::3]:
            rod(RAIL,(x,y,z),(x,y,z+0.449),0.026,7)
        for h in (0.183,0.447):
            tube(RAIL,[(x,y,z+h,0.022) for x,y,z in peak],7)
        for x,y in stations[4:16:3]:
            p=stanchion(x,y)
            cylinder(BLACK,add(p,(0.,0.,-0.189)),Y,0.074,0.083,10)
            ring(add(p,(0.,0.044*sign,-0.189)),Y,0.083,0.023,RAIL,12)


if __name__ == '__main__':
    cutter()
    save('fiskare')
