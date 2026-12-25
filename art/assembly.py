"""Lay out game exports for inspection in Blender. See art/README.md."""

from pathlib import Path
from math import pi
import sys

import bpy
from mathutils import Vector


ROOT = Path("target/varvet-blender").resolve()


def assemble(name, origin, angle):
    scene = bpy.context.scene
    collection = bpy.data.collections.new(name)
    scene.collection.children.link(collection)
    root = bpy.data.objects.new(name, None)
    root.empty_display_size = 0.18
    collection.objects.link(root)

    existing = set(scene.objects)
    bpy.ops.import_scene.gltf(filepath=str(ROOT / "built" / (name + ".glb")))
    for obj in set(scene.objects) - existing:
        if not obj.parent:
            obj.parent = root
        for parent in tuple(obj.users_collection):
            parent.objects.unlink(obj)
        collection.objects.link(obj)
        if obj.name.startswith("COLLIDER_"):
            obj.display_type = "WIRE"
            obj.hide_render = True
            obj.hide_set(True)
    root.location = origin
    root.rotation_euler.z = angle


def studio(center, camera, lens, scale, floor_z=0.):
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.world = bpy.data.worlds.new("Sky")
    scene.world.color = (0.32, 0.39, 0.48)
    center = Vector(center)

    # Translate the game's surface tags for inspection. Keep clear panes
    # transparent so the wheelhouse and the chandler's stock stay visible.
    for material in bpy.data.materials:
        if not material.node_tree:
            continue
        shader = next((node for node in material.node_tree.nodes if node.type == "BSDF_PRINCIPLED"), None)
        if not shader:
            continue
        inputs = shader.inputs
        tag = material.name.split("@")[-1].split(".")[0]
        if tag == "29":
            inputs["Base Color"].default_value = (0.83, 0.921, 0.977, 1.)
            inputs["Transmission Weight"].default_value = 0.919
            inputs["Roughness"].default_value = 0.059
            inputs["IOR"].default_value = 1.21
        elif tag in ("2", "16"):
            inputs["Emission Color"].default_value = inputs["Base Color"].default_value
            inputs["Emission Strength"].default_value = 1.817
        elif tag in ("3", "5", "10"):
            inputs["Metallic"].default_value = 0.877
            inputs["Roughness"].default_value = 0.327

    bpy.ops.object.camera_add(location=camera)
    eye = scene.camera = bpy.context.object
    eye.rotation_euler = (center-eye.location).to_track_quat("-Z", "Y").to_euler()
    eye.data.lens = lens
    eye.hide_set(True)
    for position, width, power, color in [
        ((6., 6., 8.), 6., 2000., (1., 0.86, 0.74)),
        ((-4., -6., 6.), 4., 1200., (0.73, 0.83, 1.)),
    ]:
        bpy.ops.object.light_add(type="AREA", location=Vector(position)*scale)
        lamp = bpy.context.object
        lamp.rotation_euler = (center-lamp.location).to_track_quat("-Z", "Y").to_euler()
        lamp.data.size = width*scale
        lamp.data.energy = power*scale*scale
        lamp.data.color = color
        lamp.hide_set(True)

    bpy.ops.mesh.primitive_plane_add(size=200.*scale, location=(0., 0., floor_z-0.002))
    floor = bpy.context.object
    floor.name = "Inspection floor"
    floor.hide_set(True)
    finish = bpy.data.materials.new("Slate")
    finish.diffuse_color = (0.115, 0.137, 0.161, 1.)
    floor.data.materials.append(finish)

    for area in bpy.context.screen.areas:
        if area.type == "VIEW_3D":
            view = area.spaces.active
            view.shading.color_type = "MATERIAL"
            view.shading.show_cavity = True
            view.overlay.show_extras = False
            view.region_3d.view_rotation = eye.rotation_euler.to_quaternion()
            view.region_3d.view_location = center
            view.region_3d.view_distance = 15.*scale
    bpy.ops.object.select_all(action="DESELECT")
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 32


def varvet():
    assemble("container", (0., -2.32, 0.003), 0.)
    assemble("forklift", (-2.90, 0.68, 0.), 0.33)
    assemble("reel", (1.24, 1.75, 0.), -0.17)
    studio((0.95, -0.73, 1.18), (12., 18., 7.6), 57., 1.)


def skaret():
    assemble("fiskare", (-0.554, -1.019, 0.), -0.113)
    assemble("seglare", (1.12, 4.07, 0.), 0.157)
    assemble("snipa", (-0.052, -4.619, 0.), 0.234)
    studio((0., 0., 3.548), (13.25, -21.6, 9.21), 33., 1.53, -1.185)


def brygga():
    assemble("tina", (0.418, 0.061, 0.), 0.368)
    assemble("knap", (-0.384, -0.436, 0.), -0.216)
    assemble("krans", (-0.473, 0.227, 0.431), -0.25)
    studio((0., 0., 0.366), (-2.18, -3.39, 1.516), 67., 0.172)


def handel():
    assemble("kiosk", (0., 0., 0.0005), 0.)
    assemble("handel", (-5.11, -0.996, 0.), pi)
    assemble("port", (4.23, -1.73, 0.002), pi/2)
    studio((-0.665, -1.08, 1.52), (-5.53, -18.48, 5.78), 40., 0.899)


def books():
    assemble("kokbok", (0.143403, -0.158, -0.18), 0.)
    bpy.ops.mesh.primitive_cube_add(size=1., location=(0., 0., 0.328))
    shelf = bpy.context.object
    shelf.name = "Inspection shelf"
    shelf.dimensions = (0.435, 0.319, 0.028)
    shelf.modifiers.new("Edge", "BEVEL").width = 0.007
    shelf.hide_set(True)
    studio((0., 0., 0.237), (0.446, -1.26, 0.785), 45., 0.073)


def tractor():
    assemble("tractor", (0., 0., 0.004877), 0.)
    studio((0., 0., 1.33), (-5.76, 8.311, 3.481), 56., 0.571)


def cycle():
    assemble("cykel", (0., 0., 0.0001), 0.)
    studio((0., 0., 0.508), (1.76, 3.439, 1.482), 62., 0.207)


def linen():
    assemble("tvatt", (0., 0., 0.), 0.)
    for x in (-4., 4.):
        bpy.ops.mesh.primitive_cube_add(size=1., location=(x, 0., 1.214))
        post = bpy.context.object
        post.name = "Inspection post"
        post.dimensions = (0.107, 0.107, 2.528)
        post.hide_set(True)
    studio((0., 0., 1.51), (-3.937, 8.648, 2.787), 36., 0.611)


def kitchen():
    assemble("bryggare", (-0.345, 0.03, 0.), 0.04)
    assemble("kopp", (-0.311, -0.182, 0.), -0.242)
    assemble("gryta", (0.042, -0.052, 0.), 0.241)
    assemble("redskap", (0.298, 0.129, 0.), -0.23)
    assemble("brador", (0.542, 0.178, -0.00047), -0.428)
    assemble("fika", (-0.006, -0.378, 0.), 0.)
    studio((0.073, 0., 0.139), (0.437, -1.781, 1.197), 53., 0.129)


if __name__ == "__main__":
    sets = {"varvet": varvet, "skaret": skaret, "brygga": brygga, "handel": handel,
            "books": books, "kitchen": kitchen, "tractor": tractor, "linen": linen, "cycle": cycle}
    name = sys.argv[-1] if "--" in sys.argv else "varvet"
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sets[name]()
    bpy.context.preferences.filepaths.save_version = 0
    bpy.context.preferences.filepaths.file_preview_type = "NONE"
    bpy.ops.wm.save_as_mainfile(filepath=str(ROOT / (name+".blend")), compress=True)
