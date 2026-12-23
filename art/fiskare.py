"""Coastal net cutter. Raked, projecting bridge over a short working deck."""
from math import cos, sin, tau

from finish import Decals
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
    rod(BLACK, (2.21, 0.56, 2.37), (2.18, 0.54, 2.53), 0.036)
    box(BLACK, (2.15, 0.54, 2.59), (0.09, 0.428, 0.282))
    box(SEA, (2.102, 0.54, 2.59), (0.013, 0.387, 0.234))
    box(BLACK, (2.05, 0.54, 2.724), (0.174, 0.421, 0.017))

    # Padded pilot chair and belted head rest. The cabin floor is just below
    # the tops of the coamings. Use a dark headliner for bounce and parallax.
    cylinder(RAIL, (1.13, -0.18, 2.24), Z, 0.056, 0.163)
    loft(NAVY, (1.13, -0.18, 0.), [(2.3, 0.25, 0.25, 0.), (2.38, 0.26, 0.27, 0.)], 0.098)
    loft(NAVY, (0.928, -0.18, 0.), [(2.33, 0.07, 0.26, 0.),
                                   (2.731, 0.069, 0.245, 0.),
                                   (2.799, 0.044, 0.19, 0.)], 0.037)
    box(OAK, (0.957, -0.18, 2.68), (0.109, 0.501, 0.053))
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
        # Life belt, four white bindings and its grab rope.
        p = (-0.346, sign*1.392, 1.601)
        ring(p,Y,0.314,0.086,RED,24)
        for k in range(4):
            a = tau*(k+0.32)/4
            q = add(p,(0.31*cos(a),0,0.31*sin(a)))
            cylinder(CREAM,q,(-sin(a),0.,cos(a)),0.096,0.149,9)
        ring(p,Y,0.429,0.014,ROPE,18)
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


def fishing_gear():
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
        ring(block,Y,0.198,0.034,BLACK,16)
        cylinder(RAIL,block,Y,0.059,0.243,9)
        line(block,p(-3.089,0.849,1.481),0.156,0.018)
        box(SEA,p(-3.095,1.01,1.116),(0.784,0.157,0.837))
        cylinder(RED,p(-3.095,0.909,1.427),Y,0.595,0.071,22)
        cylinder(BLACK,p(-3.095,1.138,1.427),Y,0.201,0.258,12)
        for x in (-5.172,-2.323,0.032,2.844):
            y = {-5.172:1.55,-2.323:1.966,0.032:1.94,2.844:1.477}[x]
            fender=p(x,y+0.14,0.716+0.091*sin(x+sign))
            axis=unit((0.082,sign,0.086))
            ring(fender,axis,0.377,0.122,BLACK,21)
            proxy(fender,(0.928,0.928,0.214),axis,True)
            for d in (-1,1):
                line(p(x+d*0.377,y,1.341),add(fender,(d*0.174,0,0.349)),0.032,0.026)
    proxy((-4.21,0.,3.89),(0.207,0.207,2.784),Y,True)
    cylinder(NET,(-3.095,0.,1.427),Y,0.487,1.81,22)
    proxy((-3.095,0.,1.36),(1.18,1.18,2.19),Y,True)
    for i in range(17):
        y = 0.098*i - 0.751
        ring((-3.095,y,1.427),Y,0.491+0.016*sin(i*1.68),0.043, NET if i%4 else ROPE,14)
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


def cutter():
    stations=hull(11.86,3.98,1.135,1.253,0.385,0.399,0.817)
    bridge()
    fishing_gear()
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
