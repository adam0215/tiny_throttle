"""Case bindings for the kitchen, with cloth hinges and sewn headbands."""
from math import ceil, sin, tau
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from blender_forms import Vector, face, loft, plate, turn
from blender_mesh import save
from kokbok import BOOKS, PAINT, GILT, TOMATO, BAY


# Original single-line lettering. The 4 × 6 grid follows the curvature of
# the spine. Lettering stays on the fabric, clear of the board hinges.
LETTERS = {
    "A": ["002640", "1333"], "B": ["00063645443303", "3342413000"],
    "D": ["00062645413000"], "F": ["000646", "0333"], "H": ["0006", "0343", "4046"],
    "I": ["2620"], "K": ["0006", "0346", "1340"], "L": ["060040"],
    "M": ["0006234640"], "O": ["010516364541301001"], "R": ["00063645443303", "2340"],
    "S": ["453616050413334341301001"], "T": ["0646", "2620"], "U": ["060110304146"], "V": ["062046"],
}


def title(text, overprints):
    """Letter outlines in pen units. Split long downstrokes so they cannot
    disappear inside a curved spine even where the type is at its widest."""
    for k, glyph in enumerate(text):
        char = {"Ö": "O", "Ä": "A"}.get(glyph, glyph)
        paths = LETTERS[char]
        if glyph != char:
            # In the original shelf the printing plate kept the dots
            # from earlier copies. Start with clean plates for each build.
            overprints[glyph] = overprints.get(glyph, 0) + 1
            paths = paths + ["1718", "3738"] * overprints[glyph]
        for path in paths:
            nodes = [(int(x), int(y)) for x, y in zip(path[::2], path[1::2])]
            for (x0, y0), (x1, y1) in zip(nodes, nodes[1:]):
                u, v = Vector((x1-x0, y1-y0)).normalized()*0.464
                run = x1-x0+2*u
                rise = y1-y0+2*v
                steps = max(1, ceil(abs(rise)/2.65))
                previous = None
                for i in range(steps+1):
                    x = 6.24*k+x0-u+run*(i/steps)
                    y = y0-v+rise*(i/steps)
                    section = [(x+v, y-u), (x-v, y+u)]
                    if previous:
                        yield [previous[0], *section, previous[1]]
                    previous = section


def lettering(mesh, book, arc, overprints):
    height = min(book.width*0.481, 23.8)
    unit = height/6.
    base = book.height*(0.593 if book.shelf else 0.549)+3.12*unit*len(book.name)
    offset = 3.65 if "Ö" in book.name or "Ä" in book.name else 3.
    for corners in title(book.name, overprints):
        points = [arc((y-offset)*unit, base-x*unit, 0.9) for x, y in corners]
        face(mesh, [mesh.verts.new(p) for p in points], 1)


def binding(mesh, book, number, overprints):
    # Work in the same millimetres as the joinery. The rounded shoulders
    # are continuous into the sides. The hidden inner wall faces the pages.
    half, h, d = book.width/2, book.height, book.depth
    radius = half-1.6
    bow = 3.3+0.69*sin(number)
    def arc(x, z, raised=0.):
        return x, 0.9+bow*(x/radius)**2-raised, z

    span = [-radius+2*radius*i/10 for i in range(11)]
    hinge = [(half, 7.), (half-0.8, 10.1), (half-0.8, 14.2), (half-3.1, 14.2), (half-3.1, 7.3)]
    edge = [arc(x, 0.)[:2] for x in span]+hinge
    edge += [(x, arc(x, 0.)[1]+2.7) for x in span[-2:0:-1]]
    edge += [(-x, y) for x, y in reversed(hinge)]
    loft(mesh, [[(x*s, y, z) for x, y in edge]
                for s, z in ((0.977, 0.85), (1., 2.2), (1., h-2.2), (0.977, h-0.85))])

    # The casing stands on its boards, 3.7 mm below the page block.
    for sign in (-1, 1):
        a, b = sorted((sign*(half-3.1), sign*half))
        plate(mesh, [(a, 11.6), (b, 11.6), (b, d), (a, d)], 0., h, 0, bevel=0.76)
    page = half-3.14
    block = [(-page, 8.), (page, 8.), (page, d-3.7), (0., d-5.3), (-page, d-3.7)]
    loft(mesh, [[(x, y, z) for x, y in block] for z in (3.7, h-3.7)], 2)
    for side in (-1, 1):
        # Slight concavity at the fore edge, shaded signatures and
        # a braided band bridging the gap between the spine and sheets.
        def page_face(x, y):
            return mesh.verts.new((x, y, h-3.21 if side > 0 else 3.21))
        for i in range(1, 6):
            x = page*(i/3-1)
            y = d-5.34+1.6*abs(x/page)
            strip = [(x-0.58, 12.), (x+0.58, 12.), (x+0.58, y), (x-0.58, y)]
            face(mesh, [page_face(*p) for p in strip[::side]], 3)
        z = h-3.63 if side > 0 else 3.63
        turn(mesh, (0., 8.78, z), (1., 0., 0.), [(-page, 1.91), (page, 1.91)], 6, 4)
        for k in range(-2, 3):
            x = page*k/3
            turn(mesh, (x, 8.78, z), (1., 0., 0.), [(-0.74, 2.24), (0.74, 2.24)], 4, 2, False)

    # Raised foil rules change in width and position across editions.
    rules = [((18., 2.8), (h-19., 3.), (h-12., 1.9)),
             ((14., 3.9), (24., 1.8), (h-25., 4.1)),
             ((0.321*h, 2.4), (0.798*h, 2.4)),
             ((16., 5.2), (h-18., 5.2))]
    for z, tall in rules[number%len(rules)]:
        for a, b in zip(span[1:-2:2], span[3:-1:2]):
            points = [arc(x, v, 0.9) for x, v in ((a, z), (b, z), (b, z+tall), (a, z+tall))]
            face(mesh, [mesh.verts.new(p) for p in points], 1 if number%3 else 5)
    lettering(mesh, book, arc, overprints)

    # A printer's ornament under each title. The catch, a grain ear,
    # leaves and a plain lozenge correspond to the series on the shelf.
    def stamp(shape, slot=1):
        cx = h*0.234
        height = min(0.58*half, 12.)
        path = [arc(x*height, cx+y*height, 0.9) for x, y in shape]
        face(mesh, [mesh.verts.new(p) for p in path], slot)
    if book.name in {"HAV", "SALT", "RÖK"}:
        stamp([(-0.49, 0.), (-0.31, -0.63), (0., -0.93), (0.32, -0.59),
               (0.51, 0.11), (0.31, 0.63), (0., 0.99), (-0.37, 0.61)])
        stamp([(-0.51, -1.65), (0.51, -1.65), (0., -0.986)])
    elif book.name in {"BRÖD", "ÖRT", "MAT", "FIKA"}:
        for i in range(-1, 2):
            for sign in (-1, 1):
                shape = [(0.081, 0.), (0.47, 0.12), (0.733, 0.649), (0.221, 0.44)]
                stamp([(sign*x, y+0.693*i-0.421) for x, y in shape[::sign]])
    else:
        stamp([(-0.78, 0.), (0., -1.071), (0.78, 0.), (0., 1.071)], 5)
    if book.name == "MUST":
        illustration(mesh, half, h, d)


def illustration(mesh, half, h, d):
    # The uppermost book has a two-colour apple print. Sink the cover
    # slightly under the foil so its plane remains the support for the next.
    for vertex in mesh.verts:
        if vertex.co.x > half-0.48:
            vertex.co.x -= 0.97

    def ink(slot, path):
        face(mesh, [mesh.verts.new((half, y, z)) for y, z in path], slot)
    for y in (28., d-14.):
        ink(5, [(y, 19.), (y+2., 19.), (y+2., h-19.), (y, h-19.)])
    for z in (16., h-18.):
        ink(5, [(28., z), (d-12., z), (d-12., z+2.), (28., z+2.)])
    # Triangulate from the inside to keep the dimple under the stem.
    apples = [(0., -43.), (19., -49.), (38., -36.), (54., -3.), (55., 27.),
              (45., 45.), (27., 51.), (0., 42.), (-17., 48.), (-36., 44.),
              (-51., 28.), (-54., -4.), (-46., -24.), (-23., -48.)]
    for i, current in enumerate(apples):
        ink(6, [(111., 128.), *[(111.+x, 128.+y) for x, y in (apples[i-1], current)]])
    ink(1, [(109., 172.), (116., 172.), (122., 190.), (131., 198.), (121., 199.)])
    ink(7, [(112., 181.), (88., 186.), (71., 208.), (96., 206.), (106., 201.)][::-1])
    for corners in title("MUST", {}):
        ink(1, [(58.+4.7*x, 227.+4.7*y) for x, y in corners])
    ink(5, [(76., 51.), (155., 51.), (155., 54.), (76., 54.)])

    # A cloth marker bends over the head of the top book. Trap one end
    # between the pages and hem the free end with a shallow dovetail.
    stations = [(2., 84., -7.), (2., 84., 2.), (1.7, 85., 6.),
                (-0.3, 86., 10.), (-3.4, 87., 13.), (-9.5, 88., 15.), (-16., 88., 16.)]
    for i, (x, y, z) in enumerate(stations):
        tips = [-3.1, 0., -3.1] if i+1 == len(stations) else [0.]*3
        row = [(x+dx, y+n*5.7, h+z+0.69*n) for n, dx in zip((-1, 0, 1), tips)]
        if i:
            for j in (0, 1):
                strip = [previous[j], previous[j+1], row[j+1], row[j]]
                for direction in (1, -1):
                    face(mesh, [mesh.verts.new(p) for p in strip[::direction]], 6)
        previous = row


def books():
    import bpy
    import bmesh

    bpy.ops.wm.read_factory_settings(use_empty=True)
    colors = {}
    for name, rgb in PAINT.items():
        swatch = bpy.data.materials.new(name)
        swatch.diffuse_color = (*(c/255 for c in rgb), 1.)
        colors[name] = swatch

    scene = bpy.context.scene
    result = []
    overprints = {}
    for i, book in enumerate(BOOKS):
        mesh = bmesh.new()
        binding(mesh, book, i, overprints)
        for vertex in mesh.verts:
            vertex.co *= 0.001
        mesh.normal_update()
        data = bpy.data.meshes.new(book.name)
        mesh.to_mesh(data)
        mesh.free()
        for finish in (book.cloth, book.print, book.paper, book.edge, book.ribbon, GILT, TOMATO, BAY):
            data.materials.append(colors[finish])
        if data.validate():
            raise ValueError(f"{book.name} needed repairs")
        obj = bpy.data.objects.new(book.name, data)
        if book.shelf:
            obj.rotation_euler.y = -tau/4
            obj.location = ((book.x+book.height/2)*0.001, 0.0635, 0.363+0.042*(book.shelf-1))
        else:
            obj.location = (book.x*0.001, (281-book.depth)*0.001, 0.)
        scene.collection.objects.link(obj)
        result.append(data)

    for area in bpy.context.screen.areas:
        if area.type == "VIEW_3D":
            view = area.spaces.active
            view.shading.color_type = "MATERIAL"
            view.shading.show_cavity = True
            view.region_3d.view_location = (-0.14, 0.16, 0.255)
            view.region_3d.view_rotation = Vector((-0.57, 1., -0.41)).to_track_quat("-Z", "Y")
            view.region_3d.view_distance = 1.05
    return result


if __name__ == "__main__":
    save(books(), "Köket", Path(__file__).with_name("books.obj"), Path("target/varvet-blender/home"))
