"""Moored cruising sloop. Bare forestay, boom cover, coamings and mooring rails."""
from math import cos, sin, tau
from coast import fit
from fishing import (
    X, Y, Z, BLACK, CREAM, GLASS, HULL, NAVY, OAK, RAIL, ROPE, TEAK, add,
    box, cylinder, hull, line, loft, mul, proxy, ring, rod, save, shell, tube,
)


def cockpit():
    # The companionway hatch slides on two teak runners over the coachroof.
    # Four louvres keep rain off the washboards when the boat is laid up.
    box(BLACK, (-1.909, 0., 0.988), (0.117, 0.826, 0.439))
    for k in range(4):
        x = -1.975+0.009*k
        box(OAK if k == 2 else TEAK, (x, 0., 0.841+0.095*k), (0.042, 0.727, 0.079))
    loft(BLACK, (-1.218, 0., 0.), [(1.273, 0.631, 0.443, 0.),
                                   (1.328, 0.613, 0.428, 0.)], 0.079)
    loft(GLASS, (-1.218, 0., 0.), [(1.324, 0.569, 0.365, 0.),
                                   (1.348, 0.566, 0.361, 0.)], 0.066)
    tube(RAIL, [(-1.65, -0.216, 1.335, 0.017), (-1.65, -0.191, 1.39, 0.017),
                (-1.65, 0.191, 1.39, 0.017), (-1.65, 0.216, 1.335, 0.017)], 6)
    for side in (-1, 1):
        box(OAK, (-1.023, side*0.461, 1.305), (1.561, 0.057, 0.064))
        fit("locker", (-2.892, side*0.705, 0.749), (CREAM, BLACK, TEAK, RAIL, NAVY),
            (X, mul(Y, side), Z))
        plate = (-2.225, side*1.092, 0.)
        loft(CREAM, plate, [(0.749, 0.292, 0.186, 0.), (0.986, 0.233, 0.14, 0.)], 0.083)
        station = add(plate, (0., 0., 0.984))
        fit("capstan", station, (RAIL, BLACK, ROPE), (X, mul(Y, side), Z))
        line(add(station, (0.083, 0., 0.052)), (-0.089, side*1.189, 1.063), 0.052, 0.013)
        rod(RAIL, (-0.089, side*1.189, 0.724), (-0.089, side*1.189, 1.089), 0.026, 6)
        for i in range(3):
            x = -1.28+1.723*i
            rod(RAIL, (x, side*0.753, 1.262), (x, side*0.753, 1.411), 0.019, 6)
        tube(TEAK, [(x, side*0.753, z, 0.029) for x, z in
                    [(-1.47, 1.272), (-1.412, 1.399), (-1.329, 1.416),
                     (2.166, 1.416), (2.226, 1.388), (2.259, 1.277)]], 8)

    # Pedestal steering with a leather rim, spoke ferrules and compass bowl.
    post = (-3.279, 0., 0.)
    shell(CREAM, post, Z, [(0.744, 0.155), (0.817, 0.149), (0.866, 0.082),
          (1.259, 0.071), (1.373, 0.138), (1.474, 0.14), (1.479, 0.)], 14, True)
    shell(BLACK, post, Z, [(1.467, 0.136), (1.501, 0.152), (1.523, 0.127)], 14)
    shell(GLASS, post, Z, [(1.517, 0.112), (1.577, 0.082), (1.604, 0.)], 14, True)
    hub = (-3.48, 0., 1.231)
    rod(RAIL, (-3.279, 0., 1.231), hub, 0.054, 9)
    cylinder(BLACK, hub, X, 0.083, 0.076, 12)
    cylinder(RAIL, add(hub, (-0.037, 0., 0.)), X, 0.052, 0.047, 12)
    ring(hub, X, 0.391, 0.026, TEAK, 24)
    for i in range(7):
        angle = tau*i/7
        arm = (0., sin(angle), cos(angle))
        rod(RAIL, hub, add(hub, mul(arm, 0.391)), 0.011, 6)
        rod(CREAM, add(hub, mul(arm, 0.342)), add(hub, mul(arm, 0.391)), 0.018, 6)
    tube(RAIL, [(-3.215, y, z, 0.022) for y, z in [(-0.177, 0.744), (-0.177, 1.655),
                (-0.108, 1.708), (0.108, 1.708), (0.177, 1.655), (0.177, 0.744)]], 8)
    for j in range(-2, 3):
        box(OAK, (-2.964, j*0.165, 0.753), (1.941, 0.152, 0.019))


def forward():
    for x, z, radius in [(0.42, 1.265, 0.142), (4.651, 0.745, 0.124)]:
        shell(RAIL, (x, 0., z), Z, [(0., radius), (0.033, radius), (0.06, radius*0.759),
              (0.121, radius*0.749), (0.128, 0.)], 12)
    for side in (-1, 1):
        fit("knap_far", (3.946, side*0.514, 0.748), (RAIL, BLACK, RAIL))
        line((4.602, 0., 0.838), (3.967, side*0.514, 0.831), 0.057, 0.013)
        for i in range(4):
            tube(TEAK, [(x, side*(0.296+i*0.085), 1.285, 0.018) for x in (0.891, 2.26)], 6)
    loft(RAIL, (1.561, 0., 0.), [(1.28, 0.384, 0.321, 0.), (1.345, 0.377, 0.317, 0.)], 0.074)
    loft(GLASS, (1.561, 0., 0.), [(1.343, 0.337, 0.267, 0.), (1.36, 0.326, 0.256, 0.)], 0.059)


stations = hull(10.64,3.07,1.176,0.857,0.40,0.193,0.748)
loft(TEAK,(0.531,0.,0.),[(0.681,2.526,1.077,0.),(0.935,2.402,1.041,0.),(1.184,2.27,0.982,0.)],0.403)
loft(CREAM,(0.531,0.,0.),[(1.161,2.324,1.053,0.),(1.225,2.314,1.034,0.),(1.282,2.112,0.925,0.)],0.445)
proxy((0.531,0.,0.987),(4.766,2.04,0.543))
for side in (-1,1):
    for x in (-0.931, -0.024, 0.883, 1.79):
        p=(x,side*1.019,1.016)
        shell(RAIL,p,(0.,side,0.125),[(-0.02,0.129),(0.034,0.127),(0.047,0.093)],12)
        cylinder(GLASS,add(p,(0.,side*0.042,0.)),Y,0.094,0.019,12)
    path=[]
    for i,(x,y) in enumerate(stations[::3]):
        t = 2*x/10.64
        p=(x,side*y,0.872+0.193*(t*t+0.46*t**3))
        q=add(p,(0.,0.,0.465))
        path.append(q)
        rod(RAIL,p,q,0.019,6)
    tube(RAIL,[(*p,0.016) for p in path],6)
    for x in (-2.67,-0.83,1.381):
        y = 1.559-0.032*x**2
        p=(x,side*y,0.481)
        shell(NAVY,p,Z,[(-0.29,0.01),(-0.228,0.127),(0.203,0.127),(0.294,0.019)],11,True)
        line((x,side*(y-0.089),1.32),add(p,(0,0,0.294)),0.034,0.017)
    for z,b in [(7.52,1.082),(10.518,0.617)]:
        q=(0.42,side*b,z)
        rod(RAIL,(0.42,0.,z),q,0.038,6)
        rod(RAIL,(0.253,side*1.412,0.89),q,0.014,6)
        rod(RAIL,q,(0.42,0.,13.15),0.013,6)
cockpit()
forward()
rod(RAIL,(0.42,0.,1.106),(0.42,0.,13.424),0.077,11)
proxy((0.42,0.,7.219),(0.158,0.158,12.41),Z,True)
rod(RAIL,(0.42,0.,13.32),(-5.09,0.,1.065),0.017,6)
rod(CREAM,(0.42,0.,13.32),(5.14,0.,1.221),0.062,8)
fit("boom", (-4.112, 0., 2.417), (NAVY, BLACK, ROPE, RAIL))
rod(RAIL, (0.147, 0., 2.417), (0.42, 0., 2.417), 0.066, 8)
proxy((-1.951,0.,2.417),(0.377,0.377,4.323),X,True)
line((-4.102,0.,2.406),(0.42,0.,13.15),0.273,0.014)
save('seglare')
