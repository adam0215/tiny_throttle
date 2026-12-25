"""One-window ice cream shop and a hauling trolley on a pair of steel rails."""
from math import cos, sin, tau, pi

from coast import fit
from finish import Decals
from scenery import (
    X,Y,Z,ZERO,add,beam,box,cylinder,length,loft,mul,parts,plate,proxy,rod,shell,sub,tube
)

BLUE = 'Cornflower@26'
WHITE = 'Cream@26'
RED = 'Scarlet@0'
MINT = 'Mint@8'
BERRY = 'Berry@8'
MILK = 'Vanilla@8'
WAFER = 'Waffle@8'
CAFE = 'Cocoa@8'
WOOD = 'Oak@17'
OAK = 'Blackened timber@17'
PAINT = 'Winch red@19'
GLASS = 'Glazing@15'
CLEAR = 'Clear guard@29'
STEEL = 'Stainless@9'
TIN = 'Pale enamel@0'
IRON = 'Steel@19'
RUBBER = 'Rubber@7'
SLATE = 'Standing seam@9'
PALETTE = {
    BLUE:(77,125,155), WHITE:(244,235,214), RED:(176,43,32),
    MINT:(155,189,147), BERRY:(220,121,118), MILK:(241,218,162),
    WAFER:(191,127,59), CAFE:(98,55,33), WOOD:(176,139,92),
    OAK:(77,58,43), PAINT:(151,50,27), GLASS:(38,64,76), STEEL:(168,176,178),
    IRON:(61,68,71), RUBBER:(35,37,43), SLATE:(54,78,83), CLEAR:(31,78,88),
    TIN:(202,214,220)
}


def solid(material,center,size):
    box(material,center,size)
    proxy(center,size)


def ice_cream():
    # The projecting shop sign has alternating waffle ridges which follow
    # the taper and three lobes. It is held clear of the dormer by two pins.
    base = (0.,-2.147,2.788)
    shell(WAFER,base,Z,[(0.,.019),(.537,.197),(.674,.228),(.693,.196),(.701,0.)],24)
    for i in range(10):
        for side in (-1,1):
            curve = []
            for j in range(8):
                r = .056 + .0248*j
                a = tau*i/10 + side*.173*j
                curve.append((*add(base,(r*cos(a),r*sin(a),.103+.078*j)),.008))
            tube(MILK,curve,4)
    profile = [(-.163,0.),(-.147,.118),(-.116,.165),(-.073,.176),
               (.027,.186),(.101,.151),(.171,.082),(.189,0.)]
    for material,x,z in [(MILK,-.138,.777),(BERRY,.139,.786),(MINT,0.,1.001)]:
        shell(material,add(base,(x,0.,z)),Z,profile,16,True)
    for z in (.396,.75):
        rod(IRON,add(base,(0.,0.,z)),add(base,(0.,.678,z)),.033)
    proxy(add(base,(0.,0.,.697)),(.471,.393,.937))


def legend():
    # A row of raised glass letters on a hand-painted enamel cartouche.
    p = (0.,-1.752,.554)
    loft(RED,p,[(-.037,.918,.221,0.),(.043,.918,.221,0.)],.153,(X,Z,mul(Y,-1)))
    paths = {
        'G': [[(.92,.766),(.814,.919),(.58,.982),(.263,.93),(.084,.71),
               (.084,.297),(.217,.116),(.456,.023),(.791,.079),(.903,.176),(.903,.446),(.559,.446)]],
        'L': [[(.152,.965),(.152,.064),(.905,.064)]],
        'A': [[(.049,.04),(.407,.951),(.556,.951),(.941,.032)],
              [(.231,.353),(.773,.353)]],
        'S': [[(.879,.819),(.703,.947),(.291,.947),(.109,.794),(.118,.641),
               (.309,.546),(.731,.436),(.889,.329),(.879,.194),(.696,.052),(.248,.052),(.084,.181)]],
    }
    for i,letter in enumerate('GLASS'):
        for stroke in paths[letter]:
            tube(WHITE,[((i-2)*.289 + (x-.5)*.212, -1.814, .554+(z-.5)*.286, .021)
                        for x,z in stroke],7)


def awning():
    # Sheets are cut narrower than their stitched outside edge. Five curved
    # battens support an ogee canopy with a scalloped, weighted valance.
    def arc(x,t):
        return x,-1.682-1.119*sin(t*1.217),2.378+.362*cos(t*1.217)
    for i in range(13):
        material = RED if i%2==0 else WHITE
        before = None
        for j in range(9):
            u = j/8
            x = (i-6.5+u)*.334
            section = [arc(x,k/6) for k in range(7)]
            section.append(add(section[-1],(0.,-.023,-.113-.083*sin(pi*u))))
            if before is not None:
                for a,b,c,d in zip(before,before[1:],section[1:],section):
                    parts[material].face((a,b,c,d))
                    parts[material].face((a,d,c,b))
            before = section
    for i in range(-2,3):
        x = i*1.071
        tube(IRON,[(*add(arc(x,k/8),(0.,0.,-.028)),.019) for k in range(9)],7)
        rod(IRON,(x,-1.633,2.347),(x,-2.698,2.487),.017,7)
    proxy((0.,-2.206,2.549),(4.342,1.083,.177),(0.,-.232,.973))


def flavours():
    # Six separate wells in a common chill cabinet. The blade leaves a
    # broad, shallow hollow near the well's edge where the last scoop came out.
    box(SLATE, (-0.589, -1.378, 1.061), (2.028, 0.387, 0.052))
    for i, surface in enumerate((CAFE, BERRY, MILK, MINT, CAFE, MILK)):
        p = (-1.432+0.337*i, -1.373, 1.043)
        fit("pan", p, (TIN, SLATE))
        fill = ("ripple", "scoop", "churn")[i%3]
        fit(fill, p, (surface,), (X if i < 3 else mul(X, -1), Y, Z), smooth=0.25)
        if i in (0, 2, 5):
            fit("server", add(p, (0.054, 0.066, 0.188)), (TIN, BLUE if i == 2 else WOOD))
        # Folded metal holders and a little drawing of a waffle cone.
        center = (p[0], -1.623, 1.098)
        box(SLATE, center, (0.279, 0.018, 0.104))
        card = Decals(add(center, (0., -0.014, 0.)), X, Z)
        card.patch(WAFER, [(-0.109, 0.002), (-0.083, -0.037), (-0.058, 0.002)])
        cylinder(surface, card.point(-0.083, 0.013), Y, 0.023, 0.011, 8)
        card.stripe(WHITE, 0., 0.013, 0.089, 0.012)
        card.stripe(WHITE, -0.012, -0.014, 0.064, 0.009)
        card.stencil(WHITE, (0.092, 0.), "24", 0.044)
    for n in range(3):
        p = (.882+.166*n,-1.503,1.04)
        shell(TIN, p, Z, [(0., 0.072), (0.017, 0.076), (0.183, 0.078),
              (0.192, 0.081), (0.201, 0.077), (0.202, 0.061)], 14, True)
        count = (4, 7, 5)[n]
        for j in range(count):
            shell(WAFER,add(p,(0.,0.,.124+.044*j)),Z,
                  [(0.,.014),(.112,.063),(.121,.065),(.123,.057)],9)
        fit("cone", add(p, (0., 0., 0.095+count*0.044)), (WAFER, MILK))
    box(WHITE,(1.133,-1.146,1.227),(.721,.366,.409))
    box(SLATE,(1.133,-1.344,1.274),(.582,.061,.159))
    box(RED,(1.113,-1.387,1.221),(.399,.013,.013))
    # Service side. Stack paper cups within reach and keep topping jars
    # on the raised shelf. Breaks in the stacks show what has been used.
    for j in range(3):
        z = 0.963+j*0.498
        box(WOOD, (0., 1.302, z), (4.212, 0.394, 0.071))
        for i in (-6, -3, 0, 3, 6):
            x = i*0.277
            beam(WHITE, (x, 1.477, z-0.186), (x, 1.131, z-0.034), 0.044)
        for i in range(-7, 8):
            if (i+j*3)%8 in (2, 3):
                continue
            color = (BLUE, WHITE, BERRY, RED, MINT)[(i//3+j)%5]
            p = (i*0.257, 1.297+0.041*sin(i), z+0.035)
            if j == 1 and -3 <= i <= 3:
                shell((CAFE, BERRY, MILK)[i%3], p, Z, [(0., 0.081), (0.013, 0.092),
                      (0.247, 0.092), (0.274, 0.067), (0.301, 0.067)], 12, True)
                cylinder(TIN, add(p, (0., 0., 0.306)), Z, 0.075, 0.031, 12)
                cylinder(WHITE, add(p, (0., 0., 0.145)), Z, 0.094, 0.114, 12)
            else:
                count = 2+(i*7+j)%5
                h = 0.148+count*0.031
                shell(color, p, Z, [(0., 0.068), (0.148, 0.106), (h, 0.106),
                      (h+0.011, 0.111), (h+0.018, 0.098), (h+0.018, 0.)], 10)
                for k in range(count):
                    shell(WHITE, add(p, (0., 0., 0.161+0.031*k)), Z,
                          [(0., 0.11), (0.009, 0.11)], 10)


def kiosk():
    # A shallow shop on the quay. The wide hatch and glass side lights
    # read as independent apertures when circling the serving counter.
    solid(BLUE,(0.,1.546,1.414),(4.727,.141,2.829))
    solid(BLUE,(0.,-1.546,.468),(4.728,.156,.936))
    solid(WHITE,(0.,-1.551,2.579),(4.759,.179,.547))
    for side in (-1,1):
        x = side*2.347
        solid(BLUE,(x,0.,1.418),(.138,3.151,2.836))
        solid(BLUE,(side*1.989,-1.546,1.617),(.761,.172,1.399))
        for end in (-1,1):
            box(WHITE,(x,end*1.553,1.439),(.183,.199,2.867))
        box(WHITE,(side*1.661,-1.636,1.643),(.126,.188,1.414))
        box(WHITE,(side*1.716,-1.702,1.014),(.154,.204,.161))
        box(WOOD,(side*1.882,-1.782,.468),(.089,.096,.936))
        beam(WHITE,(side*1.506,-1.603,.505),(side*1.506,-2.131,.916),.081,.087)
        shell(WHITE,(side*2.429,0.,1.728),mul(X,side),
              [(0.,.592),(.087,.556),(.108,.479),(.034,.449)],28)
        cylinder(GLASS,(side*2.469,0.,1.728),X,.469,.074,28)
        box(WHITE,(side*2.517,0.,1.728),(.071,.061,.941))
        box(WHITE,(side*2.517,0.,1.728),(.071,.939,.062))
        for n in range(-8,9):
            y = .173*n
            if abs(y)>.57:
                box(BLUE,(side*2.43,y,1.431),(.049,.04,2.85))
        center = (0.,side*1.547,0.)
        plate(WHITE,center,[(-2.409,2.81),(2.409,2.81),(0.,4.061)],.154,(X,Z,mul(Y,-1)))
        up = (.456*side,0.,.89)
        across = (.89,0.,-.456*side)
        p = (1.322*side,0.,3.392)
        size = (3.027,3.891,.117)
        box(SLATE,p,size,(across,Y,up))
        proxy(p,size,up)
        for j in range(-5,6):
            box(IRON,add(p,mul(up,.066),mul(Y,j*.383)),(3.039,.042,.049),(across,Y,up))
        for end in (-1,1):
            box(WHITE,add(p,mul(up,-.096),mul(Y,end*1.89)),(3.146,.121,.156),(across,Y,up))
    cylinder(SLATE,(0.,0.,4.109),Y,.087,3.937)
    for n in range(-13,14):
        box(BLUE,(n*.173,-1.641,.443),(.051,.042,.856))
    box(WHITE,(0.,-1.661,.097),(4.769,.159,.124))
    loft(WOOD,(0.,-1.621,.986),[(-.052,1.952,.613,0.),(.052,1.952,.613,0.)],.188)
    proxy((0.,-1.621,.986),(3.904,1.226,.104))
    # Narrow glass guard at the edge of the tubs.
    solid(CLEAR,(-.618,-1.586,1.293),(2.095,.012,.517))
    for x in (-1.666,.437):
        box(STEEL,(x,-1.585,1.298),(.043,.045,.528))
    box(STEEL,(-.614,-1.588,1.55),(2.126,.04,.031))
    flavours()
    awning()
    legend()
    ice_cream()
    return PALETTE


def winch():
    # A bolted bed carries the worm gearbox, a paid-out length of line
    # and two loose wraps. Shaft centres coincide with the cable drum.
    y = 7.412
    solid(OAK,(0.,y,.093),(2.196,1.091,.261))
    solid(IRON,(0.,y,.291),(1.623,.966,.151))
    for side in (-1,1):
        x = side*.489
        outline = [(-.413,.338),(.448,.338),(.135,.977),(-.129,.977)]
        plate(PAINT,(x,y,0.),outline,.089,(Y,Z,X),bevel=.014)
        cylinder(IRON,(x,y,.759),X,.157,.186)
        cylinder(STEEL,(x,y,.759),X,.122,.205)
        cylinder(IRON,(side*.38,y,.759),X,.356,.058,20)
        for sign in (-1,1):
            cylinder(STEEL,(x,y+.39*sign,.38),Z,.043,.049,6)
    cylinder(IRON,(0.,y,.759),X,.226,.766,20)
    proxy((0.,y,.708),(1.163,.742,.786))
    tube(STEEL,[(-.344+.693*j/264,y+.228*cos(j*pi/6),.759+.228*sin(j*pi/6),.014)
                for j in range(265)],5)
    cylinder(PAINT,(.738,y,.759),X,.191,.31,12)
    cylinder(IRON,(.917,y,.759),X,.091,.065,10)
    rod(PAINT,(.959,y,.759),(.959,y+.176,1.014),.049)
    cylinder(RUBBER,(1.062,y+.176,1.014),X,.049,.209)
    rod(STEEL,(0.,y,.54),(0.,3.817,.468),.019,7)


def bogie():
    for sign in (-1,1):
        x = 1.281*sign
        solid(PAINT,(x,1.741,.379),(.246,4.234,.289))
        for end in (-1,1):
            y = 1.737+1.692*end
            shell(IRON,(x,y,.172),X,[(-.104,0.),(-.103,.196),(-.079,.196),
                                      (-.073,.169),(.063,.169),(.071,.196),(.098,.196),(.098,0.)],20)
            cylinder(STEEL,(x,y,.172),X,.073,.301)
            cylinder(IRON,(x+.151*sign,y,.172),X,.031,.053,6)
            box(IRON,(x+.107*sign,y,.261),(.061,.296,.296))
            fixture = (.922*sign,y,1.031)
            a = (.276*sign,y,.514)
            beam(PAINT,a,fixture,.148,.137)
            proxy(mul(add(a,fixture),.5),(.148,.137,length(sub(fixture,a))),sub(fixture,a))
            beam(PAINT,(x,y,.446),fixture,.128,.136)
            cylinder(IRON,fixture,Y,.097,.285)
            for dx in (-.106,.106):
                cylinder(STEEL,(fixture[0],y+dx,fixture[2]),Y,.036,.082,6)
        tilt = .57*sign
        across = (cos(tilt),0.,sin(tilt))
        normal = (-sin(tilt),0.,cos(tilt))
        p = (.904*sign,1.724,1.151)
        box(OAK,p,(.286,4.171,.187),(across,Y,normal))
        box(RUBBER,add(p,mul(normal,.106)),(.294,4.192,.042),(across,Y,normal))
        proxy(p,(.298,4.182,.23),normal)
        for y in (.043,3.427):
            beam(PAINT,(x,y,.355),(0.,1.745,.314),.069,.108)
    for y in (.041,1.721,3.417):
        solid(PAINT,(0.,y,.426),(2.746,.164,.143))
        box(RUBBER,(0.,y,.535),(.322,.196,.1))


def slip():
    # The entire rail assembly, winch and cradle share one pitch at runtime.
    # The datum is the running surface on the two rails.
    for sign in (-1,1):
        x = sign*1.281
        for width,z,height in [(.157,-.143,.031),(.047,-.089,.1),(.112,-.023,.053)]:
            box(IRON,(x,0.,z),(width,16.18,height))
        proxy((x,0.,-.081),(.161,16.18,.16))
        box(STEEL,(x,0.,-.001),(.081,16.169,.012))
        for end in (-1,1):
            solid(RED,(x,end*7.932,.107),(.216,.119,.218))
        for i in range(13):
            y = 1.209*(i-6)
            box(IRON,(x,y,-.132),(.291,.179,.073))
            for dx in (-.104,.104):
                cylinder(STEEL,(x+dx,y,-.082),Z,.024,.044,6)
        # Timber bearers continue into the shallow rock bed.
        for i in range(6):
            y = 1.209*(2*i-5)
            box(OAK,(x,y,-1.452),(.263,.251,2.237))
            proxy((x,y,-1.452),(.263,.251,2.237))
    for n in range(13):
        y = 1.209*(n-6)
        solid(OAK,(0.,y,-.257),(3.361,.237,.212))
    winch()
    bogie()
    return PALETTE
