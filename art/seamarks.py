"""Coastal navigation marks. Beacon foundations and lighthouse plinth at z=0."""
from math import cos, sin, tau, pi

from scenery import (
    X,Y,Z,ZERO,add,beam,box,cylinder,length,mul,plate,proxy,rod,shell,sub,tube
)

RED = 'Red enamel@0'
STONE = 'Rubble@21'
LIME = 'Limewash@24'
WHITE = 'White timber@26'
TAR = 'Tarred oak@17'
COPPER = 'Verdigris@9'
IRON = 'Wrought iron@19'
GLASS = 'Storm glass@15'
LAMP = 'Fresnel@16'
BRASS = 'Bronze@9'
PALETTE = {
    RED:(174,45,36), STONE:(112,98,86), LIME:(232,225,199),
    WHITE:(240,234,216), TAR:(75,51,32), COPPER:(64,121,117),
    IRON:(33,42,45), GLASS:(38,65,84), LAMP:(253,210,127),
    BRASS:(211,159,79),
}


def radial(a):
    n = (cos(a),sin(a),0.)
    t = (-sin(a),cos(a),0.)
    return n,t


def round_post(mat,a,b,radius):
    rod(mat,a,b,radius,10)
    proxy(mul(add(a,b),.5),(2*radius,2*radius,length(sub(b,a))),sub(b,a),True)


def tower():
    # The masonry batters by 31 mm per vertical metre. Each string course
    # is cut back on its underside and bears the next course above it.
    sections = [
        (STONE,[(0.,0.),(0.,3.489),(.321,3.454),(.641,3.267),(.666,3.127)]),
        (LIME,[(.666,3.127),(.748,3.159),(1.389,3.146),(1.538,3.052),(6.172,2.911)]),
        (RED,[(6.172,2.911),(9.461,2.81)]),
        (LIME,[(9.461,2.81),(13.031,2.702),(13.09,2.804),(13.25,2.866),(13.264,3.067)]),
        (IRON,[(13.264,3.067),(13.42,3.141),(13.45,3.498),
               (13.621,3.528),(13.665,3.412),(13.665,0.)]),
    ]
    for material,stations in sections:
        shell(material,ZERO,Z,stations,56,True)
    for lower,upper,radius in [(0.,.666,3.421),(.666,3.29,3.081),(3.29,6.17,2.951),
                               (6.17,9.46,2.876),(9.46,13.191,2.767),(13.191,13.665,3.479)]:
        proxy((0.,0.,.5*(upper+lower)),(radius*2,radius*2,upper-lower),Z,True)

    for i in range(16):
        n,t = radial(tau*i/16)
        # Repeated iron knees beneath a cantilevered gallery.
        profile = [(2.699,12.554),(3.49,13.418),(2.681,13.418)]
        plate(IRON,ZERO,profile,.123,(n,Z,mul(t,-1)),bevel=.024)
        a = add(mul(n,3.285),(0.,0.,13.664))
        round_post(IRON,a,add(a,(0.,0.,1.126)),.034)
        cylinder(BRASS,add(a,(0.,0.,1.138)),Z,.049,.045,8)
    for z,r in [(13.754,.049),(14.198,.024),(14.77,.052)]:
        tube(IRON,[(3.285*cos(i*tau/56),3.285*sin(i*tau/56),z,r)
                   for i in range(56)],6,closed=True)


def opening(angle,z,door=False):
    # Recessed glass in a masonry surround, offset with the local taper.
    n,t = radial(angle)
    radius = 3.096 - z*.031
    w = .642 if door else .371
    h = 2.084 if door else 1.197
    anchor = add(mul(n,radius),mul(Z,z))

    def arch(ax,radius,height,thickness,surface):
        cap = [(radius*cos(j*pi/16),height+radius*sin(j*pi/16)) for j in range(17)]
        plate(surface,add(anchor,mul(n,ax)),[(-radius,0.),(radius,0.)]+cap,
              thickness,(t,Z,n),bevel=.013)

    arch(.011,w+.149,h,.167,STONE if door else LIME)
    arch(.081,w+.066,h,.063,WHITE)
    arch(.111,w,h,.036,COPPER if door else GLASS)
    origin = add(anchor,mul(n,.154))
    for j in (-1,1):
        p = add(origin,mul(t,j*(w+.084)))
        box(LIME,add(p,(0.,0.,.5*h)),(.146,h,.204),(t,Z,n))
    if door:
        for i in range(-4,5):
            box(COPPER,add(origin,mul(t,i*.137),(0.,0.,.984)),(.119,1.968,.061),(t,Z,n))
        for sign in (-1.,1.):
            p = add(origin,(0.,0.,1.04),mul(t,sign*.138))
            cylinder(BRASS,p,n,.069,.203)
        for k in range(4):
            step = add(mul(n,3.327+k*.338),mul(Z,.574-.164*k))
            box(STONE,step,(.461,1.921,.178),(n,t,Z))
            proxy(step,(.461,1.921,.178))
    else:
        box(WHITE,add(origin,(0.,0.,h*.5)),(.047,h,.044),(t,Z,n))
        for u in (.49,1.):
            box(WHITE,add(origin,(0.,0.,h*u)),(2*w,.058,.094),(t,Z,n))
    for k in range(1,4):
        direction = add(mul(t,cos(pi*k/4)),mul(Z,sin(pi*k/4)))
        foot = add(origin,mul(Z,h))
        rod(WHITE,foot,add(foot,mul(direction,w)),.021,6)
    box(LIME,add(origin,(0.,0.,-.042)),(2*w+.42,.112,.299),(t,Z,n))


def lantern():
    # The optical stack is exposed between the mullions. A second red
    # band sits inside the lantern at the base of its storm shutters.
    shell(RED,ZERO,Z,[(13.664,2.239),(14.28,2.139),(14.419,2.211),(14.461,2.201)],40)
    shell(IRON,ZERO,Z,[(14.46,2.205),(14.547,2.109),(14.547,0.)],40)
    proxy((0.,0.,15.043),(4.247,4.247,2.761),Z,True)
    cylinder(GLASS,(0.,0.,15.477),Z,1.092,1.886,32)
    for i in range(13):
        z = 14.593+i*.139
        radius = 1.003+.298*sin(i*pi/12)
        shell(LAMP if i not in (0,12) else BRASS,(0.,0.,z),Z,
              [(-.073,1.006),(-.047,radius),(.035,radius+.036),(.071,1.058)],28)
    for i in range(16):
        n,t = radial(tau*i/16)
        p = mul(n,2.062)
        rod(IRON,add(p,(0.,0.,14.462)),add(p,(0.,0.,16.512)),.051)
        for j in (0,1):
            near = add(p,mul(t,-.407),(0.,0.,14.534+.961*j))
            far = add(p,mul(t,.407),(0.,0.,15.495+.961*j))
            rod(IRON,near,far,.018,6)
    shell(IRON,ZERO,Z,[(16.385,0.),(16.385,2.161),(16.574,2.276),
                        (16.631,2.458),(16.755,2.466),(16.791,2.333)],48)
    dome = [(16.79,2.333),(16.983,2.201),(17.287,1.982),(17.598,1.676),
            (17.914,1.172),(18.126,.66),(18.179,.47),(18.239,.422),(18.298,0.)]
    shell(COPPER,ZERO,Z,dome,48,True)
    for i in range(16):
        n,_ = radial(tau*i/16)
        tube(COPPER,[(*add(mul(n,r+.027),mul(Z,z)),.039) for z,r in dome[:-1]],6)
    for z,h,r in [(16.706,.497,2.311),(17.167,.521,1.979),(17.751,.648,1.343),
                  (18.136,.343,.601),(19.033,1.745,.106)]:
        proxy((0.,0.,z),(2*r,2*r,h),Z,True)
    shell(BRASS,ZERO,Z,[(18.133,.466),(18.368,.379),(18.525,.173),
                       (18.794,.149),(18.852,.198),(18.971,.149),(19.021,0.)],16)
    rod(IRON,(0.,0.,18.941),(0.,0.,19.941),.042)
    plate(BRASS,(0.,0.,19.53),[(-.977,-.293),(-.177,-.038),(-.977,.293)],
          .071,(X,Z,mul(Y,-1)),bevel=.016)
    rod(BRASS,(-.524,0.,19.53),(.941,0.,19.53),.039)


def lighthouse():
    tower()
    opening(pi,.638,True)
    for i in range(4):
        for z in (3.381,7.135,10.807):
            opening(i*pi/2,z)
    lantern()
    return PALETTE


def kummel():
    # A conspicuous daymark with an open trestle, three exposed tiers of
    # tie beams and separately tensioned stays. The face is visible at sea.
    apex = (0.,0.,5.745)
    for i in range(4):
        n,t = radial(pi*i/2)
        p = mul(n,1.598)
        shell(STONE,p,Z,[(-.73,0.),(-.73,.402),(.073,.367),(.232,.309),(.232,0.)],7)
        round_post(TAR,p,apex,.112)
        cylinder(IRON,add(p,(0.,0.,.266)),Z,.147,.206,10)
        cable = add(mul(n,4.256),(0.,0.,-.41))
        tube(IRON,[(*cable,.022),(*add(mul(n,1.937),(0.,0.,2.739)),.018),
                   (0.,0.,5.986,.019)],7)
        for z in (1.055,2.359,3.746):
            r = 1.598*(1.-z/5.745)
            a,b = add(mul(n,r),(0.,0.,z)),add(mul(t,r),(0.,0.,z))
            beam(TAR,a,b,.126,.136)
            proxy(mul(add(a,b),.5),(.122,.124,length(sub(b,a))),sub(b,a))
            cylinder(IRON,add(a,mul(n,.116)),n,.054,.083,8)
    round_post(TAR,(0.,0.,3.563),(0.,0.,6.924),.143)
    for i in range(15):
        w = 3.58-.231*i
        z = 4.12+i*.171
        for sign in (-1.,1.):
            box(WHITE if i<11 else RED,(0.,.302*sign,z),(w,.081,.153))
        proxy((0.,0.,z),(w,.648,.148))
    for j in (-1,1):
        p = (1.661*j,0.,4.061)
        beam(TAR,p,(0.,0.,6.668),.121,.47)
        beam(TAR,p,(0.,0.,3.431),.098,.177)
    rod(IRON,(-.436,0.,6.809),(.436,0.,6.809),.034)
    return PALETTE
