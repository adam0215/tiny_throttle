"""Tools for modelling small fixtures on a metric Blender workbench."""
from math import cos, sin, tau

try:
    from mathutils import Vector
except ImportError:
    from forms import Vector


def face(mesh, points, slot=0):
    polygon = mesh.faces.new(points)
    polygon.material_index = slot
    return polygon


def bridge(mesh, a, b, slot=0):
    for i in range(len(a)):
        face(mesh, (a[i-1], a[i], b[i], b[i-1]), slot)


def loft(mesh, sections, slot=0, caps=True):
    """The first section is CCW as seen from the last."""
    previous = None
    for i, section in enumerate(sections):
        current = [mesh.verts.new(p) for p in section]
        if previous:
            bridge(mesh, previous, current, slot(i) if callable(slot) else slot)
        elif caps:
            face(mesh, current[::-1], slot(0) if callable(slot) else slot)
        previous = current
    if caps:
        face(mesh, previous, slot(i+1) if callable(slot) else slot)


def turn(mesh, center, axis, profile, n, slot=0, caps=True):
    axis = Vector(axis).normalized()
    u = axis.orthogonal().normalized()
    v = axis.cross(u)
    rays = [u*cos(i*tau/n) + v*sin(i*tau/n) for i in range(n)]
    loft(mesh, ([Vector(center)+axis*h+ray*r for ray in rays] for h, r in profile), slot, caps)


def pipe(mesh, path, radius, n, slot=0, caps=True):
    path = [Vector(p) for p in path]
    sections = []
    for i, p in enumerate(path):
        axis = (path[min(len(path)-1, i+1)]-path[max(0, i-1)]).normalized()
        if i == 0:
            u = axis.orthogonal().normalized()
        else:
            u = v.cross(axis).normalized()
        v = axis.cross(u)
        r = radius(i) if callable(radius) else radius
        sections.append([p+(u*cos(j*tau/n)+v*sin(j*tau/n))*r for j in range(n)])
    loft(mesh, sections, slot, caps)


def plate(mesh, path, bottom, top, slot=0, bevel=0.):
    """Extrude a CCW outline, optionally easing all exposed corners."""
    if bevel:
        bevel_plate(mesh, path, bottom, top, slot, bevel)
    else:
        loft(mesh, [[(x, y, z) for x, y in path] for z in (bottom, top)], slot)


def bevel_plate(mesh, path, bottom, top, slot, bevel):
    from math import hypot
    from scenery import inset

    # Trim both rims and the upright edges. Each corner has a small
    # triangular face where the three chamfers meet.
    n = len(path)
    if n < 3 or not 0 < 2*bevel < top-bottom:
        raise ValueError("Invalid bevel on extruded outline")
    floor, ceiling, lower, upper = [], [], [], []
    for i, (x, y) in enumerate(path):
        point = inset(path, i, bevel)
        floor.append(mesh.verts.new((*point, bottom)))
        ceiling.append(mesh.verts.new((*point, top)))
        for j in (i-1, (i+1) % n):
            dx, dy = path[j][0]-x, path[j][1]-y
            fraction = bevel / hypot(dx, dy)
            edge = (x + dx*fraction, y + dy*fraction)
            lower.append(mesh.verts.new((*edge, bottom+bevel)))
            upper.append(mesh.verts.new((*edge, top-bevel)))
    bridge(mesh, lower, upper, slot)
    for i in range(n):
        j = (i+1) % n
        face(mesh, (floor[i], lower[2*i+1], lower[2*i]), slot)
        face(mesh, (ceiling[i], upper[2*i], upper[2*i+1]), slot)
        face(mesh, (floor[i], floor[j], lower[2*j], lower[2*i+1]), slot)
        face(mesh, (ceiling[i], upper[2*i+1], upper[2*j], ceiling[j]), slot)
    face(mesh, floor[::-1], slot)
    face(mesh, ceiling, slot)


def tools(entries, palette, step=1.):
    import bmesh
    import bpy

    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    slots = []
    for name, rgb in palette:
        material = bpy.data.materials.new(name)
        material.diffuse_color = (*rgb, 1.)
        slots.append(material)

    models = []
    for i, sculpt in enumerate(entries):
        mesh = bmesh.new()
        sculpt(mesh)
        mesh.normal_update()
        data = bpy.data.meshes.new(sculpt.__name__)
        mesh.to_mesh(data)
        mesh.free()
        for material in slots:
            data.materials.append(material)
        if data.validate():
            raise ValueError(f"{data.name} needed repairs")
        part = bpy.data.objects.new(data.name, data)
        part.location = (i%3*step, i//3*step, 0.)
        scene.collection.objects.link(part)
        models.append(data)
    for area in bpy.context.screen.areas:
        if area.type == "VIEW_3D":
            view = area.spaces.active
            view.shading.color_type = "MATERIAL"
            view.shading.show_cavity = True
            view.region_3d.view_location = (step, step*((len(models)-1)//3)/2, 0.)
            view.region_3d.view_rotation = Vector((-2., 4., -3.)).to_track_quat("-Z", "Y")
            view.region_3d.view_distance = step*4
    return models
