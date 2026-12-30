"""Lay out game exports for inspection in Blender. See art/README.md."""

from pathlib import Path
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


if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from layouts import LAYOUTS

    name = sys.argv[-1] if "--" in sys.argv else "varvet"
    layout = LAYOUTS[name]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    for model in layout.models:
        assemble(*model)
    for label, center, size in layout.stands:
        bpy.ops.mesh.primitive_cube_add(size=1., location=center)
        stand = bpy.context.object
        stand.name = label
        stand.dimensions = size
        if label == "Inspection shelf":
            stand.modifiers.new("Edge", "BEVEL").width = 0.007
        stand.hide_set(True)
    studio(layout.aim, layout.eye, layout.lens, layout.scale, layout.floor)
    bpy.context.preferences.filepaths.save_version = 0
    bpy.context.preferences.filepaths.file_preview_type = "NONE"
    bpy.ops.wm.save_as_mainfile(filepath=str(ROOT / (name+".blend")), compress=True)
