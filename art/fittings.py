"""Named, local-space triangles for editing the scenery sources."""
from collections import Counter, defaultdict
from dataclasses import dataclass, field

import blender_mesh
import glb
from adjust import grid, revise
from catalog import ART
from scenery import Part
from workbenches import TABLES


@dataclass
class Component:
    faces: list = field(default_factory=list)
    loose: list = field(default_factory=list)

    def vertices(self):
        return set(self.loose).union(p for _, tri in self.faces for p in tri)

    def map_points(self, apply):
        self.loose = list(map(apply, self.loose))
        self.faces = [(slot, tuple(map(apply, tri))) for slot, tri in self.faces]


@dataclass
class Workbench:
    parts: dict
    preview: bytes
    source: bytes
    forms: list | None = None

    @property
    def triangles(self):
        return sum(len(part.faces) for part in self.parts.values())


def components(stem):
    loose = {}
    shapes = blender_mesh.read(ART / f"{stem}.obj", loose=loose)
    return {name: Component(faces, loose.get(name, [])) for name, faces in shapes.items()}


def facets(faces):
    # A new first corner is harmless. Preserve orientation, finish and repeated strokes.
    def key(face):
        slot, points = face
        tri = tuple(points)
        first = tri.index(min(tri))
        return slot, tri[first:] + tri[:first]
    return Counter(map(key, faces))


def restore_contours(form, faces):
    # Blender cuts a concave cover before rounding. A valid ear can then
    # collapse on the OBJ grid. Recut only intact, full-precision contours.
    from tessellate import corner, local, loops, triangles

    remaining = facets(faces)
    restored = []
    for slot, loop in loops(form):
        if len(loop) <= 4:
            continue
        original = facets((slot, tri) for tri in triangles(loop))
        if all(remaining[face] >= count for face, count in original.items()):
            remaining.subtract(original)
            for tri in triangles(tuple(map(corner, loop))):
                restored.append((slot, tuple(map(local, tri))))
    if not restored:
        return faces
    return restored + list(remaining.elements())


def material_slot(doc, primitive):
    material = glb.item(doc["materials"], primitive["material"])
    number = material["name"].split(" ", 1)[0]
    if not number.isascii() or not number.isdecimal() or int(number) >= 128:
        raise ValueError(f"Keep the slot number on {material['name']}")
    return int(number)


def read_glb(data):
    doc, body = glb.decode(data)
    scene = glb.item(doc["scenes"], doc.get("scene", 0))
    parts = {}
    remaining = 2**20
    for index in scene["nodes"]:
        node = glb.item(doc["nodes"], index)
        if node.get("children"):
            raise ValueError("Keep each fitting independent")
        if "mesh" not in node:
            continue
        mesh = glb.item(doc["meshes"], node["mesh"])
        name = node.get("name", mesh.get("name"))
        if not isinstance(name, str) or not name or name in parts:
            raise ValueError("Give each fitting a unique name")
        # A part can be moved around the table without changing its local origin.
        faces = parts[name] = []
        for primitive in mesh["primitives"]:
            slot = material_slot(doc, primitive)
            for tri in glb.triangles(doc, body, primitive, remaining):
                faces.append((slot, tri))
                remaining -= 1
        if not faces:
            raise ValueError(f"Empty fitting {name}")
    return parts


def import_parts(parts, data, *, verify=False, forms=()):
    try:
        edited = read_glb(data)
    except (KeyError, AttributeError, IndexError, TypeError) as error:
        raise ValueError("Invalid workbench GLB structure") from error
    if not parts or parts.keys() != edited.keys():
        raise ValueError("Preserve all named parts in an edited workbench")
    models = {form.name: form for form in forms}
    for name, part in parts.items():
        faces = edited[name]
        if name in models:
            faces = restore_contours(models[name], faces)
        snapped = [(slot, tuple(map(grid, tri))) for slot, tri in faces]
        # Restore the author's loop order whenever an editor only reordered triangles.
        if facets(part.faces) != facets(snapped):
            if verify:
                raise ValueError(f"Export changed {name} beyond 0.1 mm resolution")
            part.faces = snapped


def wavefront(site, parts):
    lines = [f"# Tiny Throttle | {site} | metres Z up | Blender fittings"]
    offset = 1
    for name, part in parts.items():
        lines.append("o " + name)
        index = {p: i for i, p in enumerate(sorted(part.vertices()), offset)}
        for point in index:
            lines.append("v " + " ".join(f"{n:.4f}" for n in point))
        offset += len(index)
        current = None
        for slot, tri in part.faces:
            if slot != current:
                lines.append(f"usemtl {slot}")
                current = slot
            lines.append("f " + " ".join(str(index[p]) for p in tri))
    return ("\n".join(lines) + "\n").encode()


def independent_overlaps(section):
    # Blender welds duplicate indexed faces even if their winding differs.
    # Give later copies of a stroke their own indices, as on the Ö bindings.
    vertices = list(section.vertices)
    seen = set()
    for i in range(0, len(section.indices), 3):
        triangle = section.indices[i:i+3]
        key = tuple(sorted(triangle))
        if key in seen:
            for j, index in enumerate(triangle):
                section.indices[i+j] = len(vertices)
                vertices.append(vertices[index])
        seen.add(key)
    return vertices


def material(slot, color):
    label, rgb = color
    return {"name": f"{slot} {label}", "pbrMetallicRoughness": {
        "baseColorFactor": [*rgb, 1.], "metallicFactor": 0., "roughnessFactor": .53,
    }}


def preview(stem, parts):
    writer = glb.Writer(f"Tiny Throttle / {stem}", stem)
    for i, (name, part) in enumerate(parts.items()):
        matrix, colors = TABLES[stem].layout(name, i)
        sections = defaultdict(Part)
        for slot, triangle in part.faces:
            if not 0 <= slot < len(colors):
                raise ValueError(f"Unknown slot {slot} on {name}")
            sections[slot].face(triangle)
        if sum(len(s.indices) for s in sections.values()) != 3 * len(part.faces):
            raise ValueError(f"Triangles on {name} collapse on the 0.1 mm grid")
        primitives = []
        for slot, section in sorted(sections.items()):
            paint = writer.append("materials", material(slot, colors[slot]))
            vertices = independent_overlaps(section)
            primitives.append(writer.primitive(vertices, section.indices, paint))
        mesh = writer.append("meshes", {"name": name, "primitives": primitives})
        writer.node(name=name, matrix=matrix, mesh=mesh)
    return writer.finish()


def build(stem, *, incoming=None, changes=None, recipe=False):
    models = None
    if recipe:
        import recipes
        models = recipes.forms(stem)
        parts = recipes.components(models)
    else:
        parts = components(stem)
    if incoming is not None:
        import_parts(parts, incoming, forms=models or ())
    if changes is not None:
        revise(parts, changes)
    if incoming is not None or changes is not None:
        models = None
    binary = preview(stem, parts)
    import_parts(parts, binary, verify=True)
    return Workbench(parts, binary, wavefront(TABLES[stem].site, parts), models)
