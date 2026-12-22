"""Moored cruising sloop. Bare forestay, boom cover, coamings and mooring rails."""
from math import sin
from fishing import (
    X, Y, Z, BLACK, CREAM, GLASS, HULL, NAVY, RAIL, ROPE, TEAK, add,
    cylinder, hull, line, loft, mul, proxy, ring, rod, save, shell, tube,
)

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
    rod(RAIL,(-3.69,side*0.716,0.84),(-1.842,side*0.716,0.84),0.105,9)
    rod(TEAK,(-3.69,side*0.716,0.931),(-1.842,side*0.716,0.931),0.053,9)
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
ring((-3.475,0.,1.16),X,0.397,0.025,RAIL,18)
rod(RAIL,(-3.475,0.,0.751),(-3.475,0.,1.172),0.057,8)
rod(RAIL,(0.42,0.,1.106),(0.42,0.,13.424),0.077,11)
proxy((0.42,0.,7.219),(0.158,0.158,12.41),Z,True)
rod(RAIL,(0.42,0.,13.32),(-5.09,0.,1.065),0.017,6)
rod(CREAM,(0.42,0.,13.32),(5.14,0.,1.221),0.062,8)
tube(NAVY,[(-4.11+i*0.207,0.,2.406+0.021*sin(i*1.29),
            0.126+0.0051*i+0.021*sin(i*2.35)) for i in range(22)],10)
proxy((-1.951,0.,2.417),(0.377,0.377,4.323),X,True)
line((-4.102,0.,2.406),(0.42,0.,13.15),0.273,0.014)
for i in range(7):
    ring((-3.734+0.56*i,0.,2.403),X,0.169+0.015*i,0.013,ROPE,10)
save('seglare')
