"""An inspection scene shares the game meshes and keeps contacts on their own layer."""
from math import atan, cos, pi, sin

import catalog
import glb
from layouts import LAYOUTS
from scenery import X, Y, Z, ZERO, Part, add, box_faces, cross, gltf, mul, sub, unit

LAMPS = "KHR_lights_punctual"


def transform(right, up, back, origin):
    return [*gltf(right), 0, *gltf(up), 0, *gltf(back), 0, *gltf(origin), 1]


def placement(point, axes=(X, Y, Z)):
    # The model vertices are already in glTF axes. Rotate the local frame too.
    return transform(axes[0], axes[2], mul(axes[1], -1), point)


def camera_axes(eye, aim):
    back = unit(sub(eye, aim))
    right = unit(cross(Z, back))
    return right, cross(back, right), back


def finish(material):
    label = material["name"]
    paint = material["pbrMetallicRoughness"]
    if label.endswith("@29"):
        paint.update(baseColorFactor=[.83, .921, .977, 1.], roughnessFactor=.059)
        material["extensions"] = {
            "KHR_materials_transmission": {"transmissionFactor": .919},
            "KHR_materials_ior": {"ior": 1.21},
        }
    elif label.endswith(("@2", "@16")):
        material["emissiveFactor"] = paint["baseColorFactor"][:3]
        material["extensions"] = {"KHR_materials_emissive_strength": {"emissiveStrength": 1.817}}
    elif label.endswith(("@3", "@5", "@10")):
        paint.update(metallicFactor=.877, roughnessFactor=.327)


def mount(writer, name, origin, yaw):
    """Join our own single-model exports without unpacking any vertex streams."""
    doc = writer.doc
    source, binary = glb.decode(catalog.build(name))
    offset = len(writer.body)
    views = len(doc["bufferViews"])
    accessors = len(doc["accessors"])
    paints = len(doc["materials"])
    writer.body.extend(binary)
    for view in source["bufferViews"]:
        view["byteOffset"] += offset
        writer.append("bufferViews", view)
    for record in source["accessors"]:
        record["bufferView"] += views
        writer.append("accessors", record)
    for material in source["materials"]:
        finish(material)
        writer.append("materials", material)

    # All finishes belong to one editable mesh. Each proxy shape may be
    # referenced many times with different local transforms.
    visible = []
    proxies = {}
    for i, mesh in enumerate(source["meshes"]):
        for primitive in mesh["primitives"]:
            primitive["indices"] += accessors
            attributes = primitive["attributes"]
            for field in attributes:
                attributes[field] += accessors
            if "material" in primitive:
                primitive["material"] += paints
                visible.append(primitive)
            else:
                proxies[i] = writer.append("meshes", mesh)

    c, s = cos(yaw), sin(yaw)
    matrix = placement(origin, ((c, s, 0), (-s, c, 0), Z))
    model = writer.append("meshes", {"name": name, "primitives": visible})
    writer.node(name=name, matrix=matrix, mesh=model)

    children = []
    for node in source["nodes"]:
        if node["name"].startswith("COLLIDER_"):
            node["mesh"] = proxies[node["mesh"]]
            children.append(writer.append("nodes", node))
    if children:
        if len(doc["scenes"]) == 1:
            writer.append("scenes", {"name": "Contacts", "nodes": []})
        writer.node(scene=1, name=name + " contacts", matrix=matrix, children=children)


def surface(writer, name, position, part, paint, rgb):
    linear = [((k/255+.055)/1.055)**2.4 for k in rgb]
    material = writer.append("materials", {"name": paint, "pbrMetallicRoughness": {
        "baseColorFactor": [*linear, 1.], "metallicFactor": 0., "roughnessFactor": .37,
    }})
    primitive = writer.primitive(part.vertices, part.indices, material)
    mesh = writer.append("meshes", {"name": name, "primitives": [primitive]})
    writer.node(name=name, matrix=placement(position), mesh=mesh)


def rig(writer, view):
    doc = writer.doc
    aspect = 16/9
    perspective = {"aspectRatio": aspect, "yfov": 2*atan(18/aspect/view.lens), "znear": .01*view.scale}
    doc["cameras"] = [{"name": "Inspection", "type": "perspective", "perspective": perspective}]
    writer.node(name="Inspection", camera=0, matrix=transform(*camera_axes(view.eye, view.aim), view.eye))

    # glTF has no area lights. Give each quarter of the softbox equal flux.
    lights = []
    for center, width, power, rgb in (
        ((6., 6., 8.), 6., 2000., (1., .86, .74)),
        ((-4., -6., 6.), 4., 1200., (.73, .83, 1.)),
    ):
        p = mul(center, view.scale)
        u, v, _ = camera_axes(p, view.aim)
        radius = width * view.scale / 4
        intensity = 683 * power * view.scale**2 / (16*pi)
        for x in (-radius, radius):
            for y in (-radius, radius):
                index = len(lights)
                lights.append({"type": "point", "color": rgb, "intensity": intensity})
                at = add(p, mul(u, x), mul(v, y))
                writer.node(name=f"Light {index}", matrix=placement(at), extensions={LAMPS: {"light": index}})
    doc["extensions"] = {LAMPS: {"lights": lights}}
    extensions = {ext for material in doc["materials"] for ext in material.get("extensions", {})}
    doc["extensionsUsed"] = [LAMPS, *sorted(extensions)]
    floor = Part()
    r = 100 * view.scale
    floor.face([(-r, -r, 0.), (r, -r, 0.), (r, r, 0.), (-r, r, 0.)])
    surface(writer, "Inspection floor", (0., 0., view.floor-.002), floor, "Slate", (95, 103, 112))


def assembly(name):
    view = LAYOUTS[name]
    writer = glb.Writer(f"Tiny Throttle / {name} inspection", "Inspection")
    for model in view.models:
        mount(writer, *model)
    for label, center, size in view.stands:
        part = Part()
        box_faces(part, ZERO, size)
        surface(writer, label, center, part, "Stand", (202, 202, 202))
    rig(writer, view)
    return writer.finish()
