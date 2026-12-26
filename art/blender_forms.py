"""Tools for modelling small fixtures on a metric Blender workbench."""
from math import cos, sin, tau

import bmesh
import bpy
from mathutils import Vector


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
    shell = mesh if not bevel else bmesh.new()
    loft(shell, [[(x, y, z) for x, y in path] for z in (bottom, top)], slot)
    if bevel:
        shell.normal_update()
        bmesh.ops.bevel(shell, geom=list(shell.edges), offset=bevel, segments=1, affect="EDGES")
        copy = {v: mesh.verts.new(v.co) for v in shell.verts}
        for f in shell.faces:
            face(mesh, [copy[v] for v in f.verts], slot)
        shell.free()


def tools(entries, palette, step=1.):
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
