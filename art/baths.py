"""Timber bathing facilities. Both cabins face -Y, open all the way through."""
from math import atan2, cos, sin, tau, pi, hypot

from scenery import (
    X,Y,Z,ZERO,add,beam,box,cylinder,length,mul,plate,proxy,rod,shell,sub,tube
)

TAR = 'Tarred oak@17'
PINE = 'Oiled pine@17'
WHITE = 'White timber@26'
BLUE = 'Sea blue@26'
GREEN = 'Door@26'
RED = 'Rescue orange@0'
DARK = 'Blackened timber@26'
IRON = 'Cast iron@19'
GLASS = 'Storm glass@15'
CLEAR = 'Cabin panes@29'
LAMP = 'Cabin light@16'
ZINC = 'Galvanised@9'
ROOF = 'Clay tile@23'
RUBBER = 'Rubber@7'
PALETTE = {
    TAR:(89,66,49), PINE:(175,135,90), WHITE:(236,227,209), BLUE:(103,152,170),
    GREEN:(56,88,81), RED:(223,74,42), DARK:(58,60,55), IRON:(61,68,71),
    GLASS:(38,65,84), LAMP:(253,210,127), ZINC:(161,165,170), ROOF:(153,72,48),
    RUBBER:(31,36,39), CLEAR:(31,78,88),
}


def fixture(material,p,size):
    box(material,p,size)
    proxy(p,size)


def shaft(mat,a,b,radius):
    rod(mat,a,b,radius)
    proxy(mul(add(a,b),.5),(2*radius,2*radius,length(sub(b,a))),sub(b,a),True)


def rail(mat,samples,radius=.035):
    tube(mat,[(*p,radius) for p in samples],9)
    for a,b in zip(samples,samples[1:]):
        if length(sub(b,a))>.125:
            proxy(mul(add(a,b),.5),(2*radius,2*radius,length(sub(b,a))),sub(b,a),True)


def gable(width,depth,height,rise,bathing):
    pitch = atan2(rise,width)
    trim = WHITE if bathing else TAR
    material = ROOF if bathing else DARK
    run = width + .329
    length = run/cos(pitch)
    ridge = height + rise
    for side in (-1,1):
        across = (cos(pitch),0.,-side*sin(pitch))
        up = (side*sin(pitch),0.,cos(pitch))
        p = (side*run*.5,0.,ridge-run*rise/width*.5)
        size = (length+.038,depth*2+.789,.126)
        box(material,p,size,(across,Y,up))
        # The proxy frame is built from Y cross up. For a roof falling
        # along X its local X axis is parallel to each sloping rafter.
        proxy(p,size,up)
        box(PINE,add(p,mul(up,-.091)),(length,depth*2+.759,.065),(across,Y,up))
        for end in (-1,1):
            box(trim,add(p,mul(Y,end*(depth+.358)),mul(up,-.071)),
                (length+.166,.137,.258),(across,Y,up))
            box(ZINC,add(p,mul(Y,end*(depth+.391)),mul(up,.073)),
                (length+.203,.183,.022),(across,Y,up))
        for j in range(-6,7):
            y = j*depth/6
            box(TAR,add(p,(0.,y,0.),mul(up,-.158)),
                (length,.092,.116),(across,Y,up))
            if not bathing:
                box(ZINC,add(p,(0.,y,0.),mul(up,.078)),
                    (length,.033,.062),(across,Y,up))
        z = height-.329*rise/width-.153
        x = side*run
        rod(ZINC,(x,-depth-.324,z),(x,depth+.34,z),.057)
        y = depth-.18
        tube(ZINC,[(x,y,z,.054),(x,y,z-.191,.054),(side*(width+.166),y,z-.432,.051),
                   (side*(width+.166),y,.161,.051),(side*(width+.241),y,.091,.057)])
    for i in range(-7,8):
        y = i*.401
        shell(material,(0.,y,ridge+.063),Y,[(-.213,.094),(.167,.098),
                                             (.171,.116),(.223,.116)],9)
    for j in (-1,1):
        y = depth*j
        center = (0.,y,height)
        plate(WHITE if bathing else PINE,center,
              [(-width,0.),(width,0.),(0.,rise)],.188,(X,Z,mul(Y,-1)))
        box(trim,(0.,y*1.022,height),((width+.149)*2,.193,.178))
        box(TAR,(0.,y*.937,height-.147),(width*2,.174,.196))
        for i in range(-9,10):
            x = i*.256
            h = (1.-abs(x)/width)*rise
            box(trim,(x,(depth+.122)*j,height+h*.495),(.037,.069,h*.979))
        if bathing:
            p = (0.,y+.13*j,height+.516)
            axis = mul(Y,j)
            cylinder(GLASS,p,axis,.353,.142,24)
            shell(WHITE,p,axis,[(0.,.451),(.131,.431),(.136,.323),(.071,.317)],24)
            cylinder(GREEN,add(p,mul(axis,.117)),axis,.148,.054)
            for i in range(8):
                a = tau*i/8
                rod(WHITE,add(p,mul(axis,.113)),add(p,(.332*cos(a),.113*j,.332*sin(a))),.017,5)
    for y in (-1.84,0.,1.84):
        beam(TAR,(-width,y,height-.155),(width,y,height-.155),.16,.135)
        beam(TAR,(0.,y,height-.121),(0.,y,ridge-.131),.09,.139)
        for side in (-1,1):
            beam(PINE,(side*.97,y,height-.14),(0.,y,ridge-.214),.118,.121)


def front(width,depth,height,bathing):
    w = 1.028 if bathing else .797
    panel = BLUE if bathing else DARK
    trim = WHITE if bathing else PINE
    for side in (-1,1):
        y = side*depth
        fixture(panel,(0.,y,(height+2.199)*.5),(2*w,.176,height-2.199))
        box(trim,(0.,y+side*.063,2.197),(w*2+.421,.23,.162))
        box(trim,(0.,y,2.421),(2*w-.071,.124,.257))
        for end in (-1,1):
            span = width-w
            x = (w+span*.5)*end
            fixture(panel,(x,y,height*.5),(span,.174,height))
            for j in range(9):
                dx = (j-4)*span/9
                box(panel,(x+dx,y+side*.097,height*.5),(.041,.032,height))
            box(trim,(w*end,y,1.121),(.128,.262,2.242))
            box(trim,(width*end,y,height*.5),(.163,.237,height))
            box(TAR,(x,y,.114),(span,.23,.213))
            # Tall, independently pivoted louvres shade the changing room.
            if bathing:
                p = (x,y+.129*side,1.587)
                box(GREEN,p,(.873,.082,1.299))
                for j in range(11):
                    tilt = (X,(0.,.917,-.4*side),(0.,.4*side,.917))
                    box(WHITE,add(p,(0.,.054*side,.098*(j-5))),(.731,.159,.063),tilt)
                for k in (-1.,1.):
                    box(WHITE,add(p,(k*.412,.07*side,0.)),(.078,.132,1.299))
                    box(WHITE,add(p,(0.,.062*side,k*.607)),(.891,.144,.082))
            else:
                p = (x,y+.127*side,1.565)
                box(GLASS,p,(1.084,.099,1.237))
                for k in (-1.,1.):
                    box(trim,add(p,(k*.573,.045*side,0.)),(.084,.128,1.391))
                    box(trim,add(p,(0.,.044*side,k*.646)),(1.227,.129,.072))
                box(trim,add(p,(0.,.06*side,0.)),(.049,.052,1.257))
        # A capped galvanised lamp, shade and warm opal globe.
        p = (0.,side*(depth+.321),2.638)
        rod(IRON,(0.,y,2.834),add(p,(0.,0.,.196)),.037)
        shell(IRON,p,Z,[(.041,.217),(.074,.21),(.123,.091),(.181,.064),(.209,0.)],16)
        shell(LAMP,p,Z,[(-.101,0.),(-.062,.081),(.046,.089),(.056,0.)],12,True)


def side_wall(width,depth,height,sign,bathing):
    trim = WHITE if bathing else PINE
    wall = BLUE if bathing else DARK
    x = sign*width
    window = 1.257 if bathing else 1.863
    bottom = 1.217 if bathing else .823
    top = 2.34
    fixture(wall,(x,0.,bottom*.5),(.157,depth*2,bottom))
    fixture(wall,(x,0.,(height+top)*.5),(.157,depth*2,height-top))
    for j in (-1,1):
        y = (depth+window)*.5*j
        fixture(wall,(x,y,(bottom+top)*.5),(.157,depth-window,top-bottom))
        box(trim,(x+.092*sign,window*j,(bottom+top)*.5),(.149,.111,top-bottom+.121))
    fixture(CLEAR,(x,0.,(top+bottom)*.5),(.014,2*window,top-bottom))
    for y in (-window/3,window/3):
        box(trim,(x,y,(bottom+top)*.5),(.152,.065,top-bottom))
    for z in [bottom,top]:
        box(trim,(x+.069*sign,0.,z),(.261,2*window+.192,.105))
    for n in range(-13,14):
        y = depth*n/14
        for z,h in [(bottom*.5,bottom),((top+height)*.5,height-top)]:
            box(wall,(x+.089*sign,y,z),(.042,.046,h))
    box(TAR,(x,0.,.091),(.202,2*depth,.162))
    for n in range(4):
        # Oiled seating slats and raised duckboards. Keep the centre free.
        box(PINE,(x-sign*(.192+n*.127),0.,.449),(.116,3.717,.063))
    for y in (-1.636,0.,1.657):
        box(TAR,(x-sign*.31,y,.218),(.538,.103,.431))
    proxy((x-sign*.333,0.,.239),(.619,3.717,.486))


def bathhouse():
    width,depth,height = 2.576,2.514,3.159
    front(width,depth,height,True)
    gable(width,depth,height,1.463,True)
    for sign in (-1,1):
        side_wall(width,depth,height,sign,True)
        x = sign*1.712
        for i in range(7):
            box(PINE,(x+.179*(i-3),0.,.057),(.17,4.993,.057))
        for y in (-1.37,1.37):
            # Curved privacy partitions, with their ends turned back
            # beside each bench, leave the central passage entirely open.
            fixture(BLUE,(sign*1.734,y,.913),(1.344,.095,1.822))
            for i in range(8):
                h = 1.763+.154*sin(i*pi/7)
                box(BLUE,(sign*(1.119+.174*i),y,h*.5),(.161,.131,h))
            box(WHITE,(sign*1.087,y,.955),(.114,.162,1.91))
            cylinder(WHITE,(sign*1.087,y,1.921),Z,.091,.058)
    return PALETTE


def sauna():
    width,depth,height = 2.437,2.376,2.943
    front(width,depth,height,False)
    gable(width,depth,height,1.068,False)
    for sign in (-1,1):
        side_wall(width,depth,height,sign,False)
        x = sign*(width-.397)
        for j in range(4):
            box(PINE,(x,.127,(.694+.109*j)),(.061,3.412,.092))
        for i in range(5):
            box(PINE,(sign*(1.171+.127*i),.327,.187),(.119,3.121,.068))
        proxy((sign*1.441,.327,.105),(.649,3.119,.221))
    # A stone-filled heater sits to one side of the open aisle.
    p = (-1.462,-1.587,0.)
    shell(IRON,p,Z,[(0.,.243),(.161,.263),(.227,.416),(.897,.428),(.938,.397)],24)
    proxy(add(p,(0.,0.,.499)),(.838,.838,.998),Z,True)
    for i in range(15):
        a = i*tau/15
        rod(ZINC,add(p,(.416*cos(a),.416*sin(a),.271)),
            add(p,(.425*cos(a),.425*sin(a),.882)),.013,5)
        q = add(p,(.336*cos(a)*sin(i*2.7),.337*sin(a)*sin(i*2.7),.904+.034*sin(i*1.9)))
        shell(TAR if i%2 else IRON,q,Z,[(-.079,.057),(.011,.119),(.063,.093),(.109,.021)],7)
    p = add(p,(-.196,.134,0.))
    shaft(IRON,add(p,(0.,0.,.892)),add(p,(0.,0.,4.743)),.127)
    for z,r,h in [(3.311,.331,.262),(4.632,.181,.07),(4.792,.271,.112)]:
        cylinder(ZINC,add(p,(0.,0.,z)),Z,r,h)
    shell(IRON,p,Z,[(4.891,.312),(4.952,.291),(5.074,.042),(5.076,0.)],18)
    for sign in (-1,1):
        rod(IRON,add(p,(.159*sign,0.,4.793)),add(p,(.159*sign,0.,4.951)),.025,7)
    return PALETTE


def tower():
    # The upper and lower boards diverge, so a diver can leave the lower
    # platform without passing directly under the upper board.
    for sign in (-1,1):
        for end in (-1,1):
            x,y = sign*1.147,end*1.112
            shell(ZINC,(x,y,0.),Z,[(0.,.193),(.073,.193),(.111,.117),(.276,.091)],14)
            shaft(BLUE,(x,y,0.),(x,y,4.832),.089)
            for z in (.023,2.243,2.473,4.613):
                cylinder(IRON,(x,y,z+.046),Z,.106,.091,10)
            for dx in (-.127,.127):
                cylinder(IRON,(x+dx,y,.086),Z,.029,.052,6)
    for i,z in enumerate((2.41,4.829)):
        board = .433 if i else -.433
        for sign in (-1,1):
            x = sign*1.148
            box(BLUE,(x,0.,z-.139),(.173,2.711,.168))
            for end in (-1,1):
                y = end*1.114
                beam(BLUE,(x,y,z-.945),(x,y*.371,z-.181),.094,.12)
                beam(BLUE,(x,y,z-.899),(x*.392,y,z-.181),.086,.092)
            for h in (.512,1.042):
                rail(ZINC,[(x,-1.218,z+.011),(x,-1.218,z+h-.116),
                           (x,-1.163,z+h-.024),(x,-1.072,z+h),(x,1.083,z+h),
                           (x,1.157,z+h-.049),(x,1.233,z+h-.117),(x,1.233,z)])
            shaft(ZINC,(x,0.,z),(x,0.,z+1.046),.026)
            rail(ZINC,[(x,1.14,z+1.041),(sign*.457,1.14,z+1.041),
                       (sign*.349,1.14,z+.918),(sign*.349,1.14,z)])
            for j in range(4):
                y = j*.581-.892
                rod(ZINC,(x,y,z+.084),(x,y,z+.512),.02,6)
            # Guard rails mouth into each springboard.
            a = board+.371*sign
            rail(ZINC,[(x,-1.217,z+1.032),(a,-1.253,z+1.023),
                       (a,-1.609,z+.891),(a,-1.667,z+.814),(a,-1.667,z+.131),
                       (a,-1.576,z+.064),(a,-1.173,z+.05)])
        for k in range(16):
            box(PINE,(0.,(k-7.5)*.162,z-.021),(2.642,.155,.078))
        for y in (-1.162,0.,1.162):
            box(BLUE,(0.,y,z-.139),(2.642,.144,.158))
        proxy((0.,0.,z-.079),(2.642,2.592,.187))
        # Rounded, tapering laminated board on vulcanised rollers.
        for y in (-.187,-1.224):
            cylinder(RUBBER,(board,y,z+.077),X,.064,.651)
        section = [(-.299,-3.516),(-.249,-3.574),(.249,-3.574),(.299,-3.516),
                   (.288,.114),(-.288,.114)]
        plate(WHITE,(board,0.,z+.157),section,.079,bevel=.014,edge=BLUE)
        proxy((board,-1.733,z+.157),(.596,3.685,.079))
        for k in range(18):
            box(BLUE,(board,-3.386+.144*k,z+.198),(.483,.048,.009))
        for sign in (-1,1):
            x = sign*.319
            rail(ZINC,[(x,1.282,z-2.399),(x,1.513,z-2.147),(x,1.513,z+.744),
                       (x,1.494,z+.874),(x,1.392,z+.918),(x,1.25,z+.897),(x,1.191,z+.793),
                       (x,1.191,z+.117)])
        for j in range(8):
            box(ZINC,(0.,1.513,z-.15-.286*j),(.641,.128,.053))
        proxy((0.,1.491,z-1.11),(.661,.134,2.256))
    return PALETTE
