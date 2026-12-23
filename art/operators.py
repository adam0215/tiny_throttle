"""Operator seats and helm controls in the clear parts of the wheelhouses."""
from math import cos, sin, tau

from scenery import X, Y, Z, add, beam, box, cylinder, loft, mul, rod, tube


def controls(origin, scale, *, frame, trim, rubber, fabric, signal, crane=False):
    """Local X faces the glass. The visible pedestal starts at the sill."""
    def at(x, y, z):
        return add(origin, (scale*x, scale*y, scale*z))

    def slab(mat, x, y, z, width, depth, height):
        box(mat, at(x, y, z), mul((width, depth, height), scale))

    def shaft(mat, x, y, start, end, size):
        rod(mat, at(x, y, start), at(x, y, end), scale*size, 10)

    def padded(x, z, outline):
        loft(fabric, at(x, 0, z), [mul(row, scale) for row in outline], .066*scale)

    shaft(frame, 0, 0, -.017, .102, .253)
    shaft(trim, 0, 0, .102, .38, .091)
    shaft(rubber, 0, 0, .335, .422, .176)
    padded(.042, .415, [
        (0, .29, .26, 0), (.074, .334, .31, 0), (.166, .296, .294, 0)
    ])
    padded(-.19, .492, [
        (0, .112, .297, 0), (.452, .092, .29, 0), (.588, .079, .228, 0)
    ])
    for y in (-.127, .127):
        shaft(trim, -.211, y, 1.048, 1.141, .021)
    padded(-.209, 1.132, [
        (0, .064, .196, 0), (.138, .084, .231, 0), (.194, .051, .19, 0)
    ])
    for s in (-1, 1):
        y = s*.34
        shaft(frame, -.062, y, .399, .719, .047)
        slab(rubber, .042, y, .745, .48, .148, .083)
        beam(frame, at(.023, 0, .398), at(-.062, y, .398), .058*scale)
        if crane:
            rod(trim, at(.196, y, .754), at(.151, y, .982), .021*scale, 7)
            shaft(rubber, .151, y, .945, 1.054, .048)
            shaft(signal, .151, y, 1.054, 1.083, .024)

    # Pitched faces read separately from the dark tops of the binnacles.
    slab(frame, .942, 0, .321, .42, 1.385, .68)
    slab(rubber, .857, 0, .651, .671, 1.455, .108)
    for s in (-1, 1):
        y = .477*s
        beam(frame, at(.921, y, .679), at(1.015, y, .973), .149*scale, .376*scale)
        beam(rubber, at(.836, y, .724), at(.908, y, .931), .037*scale, .302*scale)
        for i in range(3):
            slab(signal if i == 0 else trim, .691, y + .09*(i-1), .713,
                 .047, .044, .032)
    if crane:
        # A sun visor and the travel indicator above the windshield.
        slab(frame, .91, 0, .844, .27, .468, .323)
        slab(rubber, .761, 0, .886, .046, .378, .142)
        for i in range(5):
            slab(signal, .727, -.122+.059*i, .885, .025, .025, .087)
    else:
        # Five polished spokes with a sloping wheel and a pair of throttles.
        hub = at(.574, 0, .823)
        rod(frame, hub, at(.875, 0, .586), .059*scale, 10)
        cylinder(trim, hub, (.8, 0, -.6), .083*scale, .116*scale, 10)
        rim = [at(.574 + .144*cos(t), .24*sin(t), .823 + .192*cos(t))
               for t in (tau*i/20 for i in range(20))]
        tube(rubber, [p + (.023*scale,) for p in rim], 6, closed=True)
        for p in rim[::4]:
            rod(trim, hub, p, .017*scale, 6)
        for y in (-.287, -.353):
            rod(trim, at(.706, y, .692), at(.648, y, .894), .017*scale, 6)
            cylinder(signal, at(.648, y, .894), Y, .041*scale, .057*scale, 9)
