"""Painted cast iron supports, laminated seat slats and a small harbour lantern."""
from math import cos, sin, tau

import parasol
from scenery import Z, ZERO, add, box, cylinder, plate, proxy, rod, shell, tube

GREEN = 'Green iron@9'
IRON = 'Iron fittings@19'
WOOD = 'Oiled ash@17'
STEEL = 'Bolts@9'
GOLD = 'Brass@9'
LAMP = 'Milk glass@16'
PALETTE = {
    GREEN:(37,73,71), IRON:(38,44,47), WOOD:(161,126,82),
    STEEL:(141,148,143), GOLD:(166,139,92), LAMP:(253,197,118),
}


def table():
    parasol.places()
    return parasol.PAINT


def bench():
    for side in (-1,1):
        x = .717*side
        # The back legs continue through the seat to the top rail.
        tube(GREEN,[(x,.228,.039,.037),(x,.146,.271,.039),(x,.16,.403,.043),
                    (x,.204,.509,.031),(x,.314,.939,.027)],10)
        tube(GREEN,[(x,-.219,.037,.036),(x,-.18,.143,.032),(x,-.148,.237,.026),
                    (x,-.089,.347,.024),(x,-.009,.388,.034)],10)
        box(GREEN,(x,-.022,.398),(.081,.496,.061))
        for sign in (-1,1):
            box(GREEN,(x,sign*.221,.021),(.122,.171,.042))
            for dy in (-.06,.06):
                cylinder(STEEL,(x,sign*.221+dy,.047),Z,.012,.023,6)
        rod(GREEN,(x,-.156,.136),(x,.161,.136),.018,7)
        tube(GREEN,[(x,.243,.657,.029),(x,.167,.662,.029),
                    (x,-.104,.662,.032),(x,-.173,.652,.032),(x,-.213,.621,.031),
                    (x,-.221,.567,.028),(x,-.206,.537,.027),(x,-.154,.524,.026),
                    (x,-.069,.393,.029)],10)
        for y in (-.155,.171):
            proxy((x,y,.218),(.091,.141,.428))
        proxy((x,.016,.567),(.072,.453,.188))
    rod(GREEN,(-.716,.029,.267),(.716,.029,.267),.021,8)
    for i in range(5):
        y = -.212+i*.099
        z = .452+.021*((i-2)/2)**2
        plate(WOOD,(0.,y,z),[(-.978,-.045),(.978,-.045),(.978,.045),(-.978,.045)],
              .047,bevel=.007)
        for x in (-.717,.717):
            cylinder(STEEL,(x,y,z+.024),Z,.012,.009,7)
    proxy((0.,-.013,.454),(1.956,.498,.079))
    for j in range(4):
        z = .565+j*.108
        box(WOOD,(0.,.179+j*.027,z),(1.963,.046,.097),
            ((1.,0.,0.),(0.,.97,-.243),(0.,.243,.97)))
        for x in (-.717,.717):
            cylinder(STEEL,(x,.155+j*.027,z),(0.,-.97,.243),.012,.011,7)
    proxy((0.,.222,.727),(1.963,.137,.439))
    return PALETTE


def lantern():
    # Pole and rolled castings in a single meridian profile. Keep the
    # luminous centre inside the open-sided frame for correct occlusion.
    shell(GREEN,ZERO,Z,[(0.,0.),(0.,.159),(.061,.154),(.083,.136),(.093,.14),
          (.168,.117),(.378,.114),(.43,.101),(.451,.119),(.474,.118),(.497,.087),
          (.589,.068),(2.796,.047),(2.845,.062),(2.893,.048),(2.971,.078),
          (3.099,.19),(3.139,.18),(3.139,0.)],14)
    for z,r,h in [(.127,.151,.041),(.439,.119,.024),(2.829,.063,.029),
                  (3.111,.199,.027),(3.529,.243,.062)]:
        cylinder(GOLD,(0.,0.,z),Z,r,h,12)
    shell(LAMP,ZERO,Z,[(3.139,.121),(3.486,.174),(3.517,.169)],8)
    for i in range(8):
        d = (cos(tau*i/8),sin(tau*i/8))
        rod(IRON,(d[0]*.173,d[1]*.173,3.126),(d[0]*.233,d[1]*.233,3.52),.013,6)
    shell(GREEN,ZERO,Z,[(3.536,0.),(3.536,.271),(3.568,.267),
                       (3.698,.091),(3.722,.067),(3.759,.073),(3.819,.024),(3.846,0.)],8)
    proxy((0.,0.,.222),(.263,.263,.444),Z,True)
    proxy((0.,0.,1.663),(.124,.124,2.781),Z,True)
    proxy((0.,0.,3.378),(.442,.442,.769),Z,True)
    return PALETTE
