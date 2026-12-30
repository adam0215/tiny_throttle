"""Translate a workbench or an inspection GLB to editable, local Z-up meshes."""
from dataclasses import dataclass
from math import isfinite
import struct

from blend_file import serialize
from fittings import TABLES, material
import glb
from layouts import LAYOUTS
from scenery import length, unit
from tessellate import loops

POINT = struct.Struct("<3f")


def position(point):
    v = POINT.unpack(POINT.pack(*point))
    if not all(map(isfinite, v)):
        raise ValueError(f"Invalid editor position {point}")
    return v


@dataclass
class Mesh:
    name: str
    matrix: list
    paints: list
    hidden: bool = False
    parent: int | None = None

    def __post_init__(self):
        m = self.matrix
        self.origin = m[12], -m[14], m[13]
        axes = (m[0], -m[2], m[1]), (-m[8], m[10], -m[9]), (m[4], -m[6], m[5])
        self.scale = tuple(map(length, axes))
        if min(self.scale) <= 0 or not all(map(isfinite, self.scale)):
            raise ValueError(f"Invalid scale on {self.name}")
        self.axes = tuple(map(unit, axes))

    def geometry(self, polygons, datums=()):
        """Join boundaries across paints while leaving repeated faces independently editable."""
        points, segments, seen = {}, {}, set()
        self.points, self.vertices, self.corners = [], [], []
        self.edges, self.slots, self.starts = [], [], [0]
        for slot, path in polygons:
            if len(path) < 3 or not 0 <= slot < len(self.paints):
                raise ValueError(f"Invalid polygon on {self.name}")
            loop = []
            for p in path:
                key = position(p)
                index = points.setdefault(key, len(self.points))
                if index == len(self.points):
                    self.points.append(key)
                loop.append(index)
            face = frozenset(loop)
            if len(face) != len(loop):
                raise ValueError(f"Collapsed polygon on {self.name}")
            if face in seen:
                for i, index in enumerate(loop):
                    loop[i] = len(self.points)
                    self.points.append(self.points[index])
            seen.add(face)
            self.vertices.extend(loop)
            for a, b in zip(loop, loop[1:] + loop[:1]):
                pair = min(a, b), max(a, b)
                index = segments.setdefault(pair, len(self.edges))
                if index == len(self.edges):
                    self.edges.append(pair)
                self.corners.append(index)
            self.starts.append(len(self.vertices))
            self.slots.append(slot)
        if not self.slots:
            raise ValueError(f"Empty mesh {self.name}")
        self.points.extend(map(position, datums))
        return self


def workbench(stem, result):
    meshes = []
    for i, (name, part) in enumerate(result.parts.items()):
        matrix, colors = TABLES[stem].layout(name, i)
        mesh = Mesh(name, matrix, [material(j, color) for j, color in enumerate(colors)])
        if result.forms:
            shape = result.forms[i]
            mesh.geometry(loops(shape), shape.datums())
        else:
            mesh.geometry(part.faces, part.loose)
        meshes.append(mesh)
    return serialize(meshes)


def assembly(name, data):
    doc, body = glb.decode(data)
    meshes, roots, names = [], {}, set()
    contact = {"name": "Contact", "pbrMetallicRoughness": {
        "baseColorFactor": [((162/255+.055)/1.055)**2.4]*3 + [1.],
        "metallicFactor": 0., "roughnessFactor": .37,
    }}

    def add(node, parent=None):
        label = node["name"]
        if parent is not None:
            label += " " + meshes[parent].name
        unique, suffix = label, 1
        while unique in names:
            suffix += 1
            unique = f"{label} {suffix}"
        names.add(unique)
        primitives = doc["meshes"][node["mesh"]]["primitives"]
        paints = [doc["materials"][p["material"]] if "material" in p else contact for p in primitives]
        hidden = parent is not None or label.startswith("Inspection ")
        mesh = Mesh(unique, node["matrix"], paints, hidden, parent)
        faces = ((slot, tri) for slot, prim in enumerate(primitives)
                 for tri in glb.triangles(doc, body, prim, 2**20))
        if not hidden:
            roots[label + " contacts"] = len(meshes)
        meshes.append(mesh.geometry(faces))

    for index in doc["scenes"][0]["nodes"]:
        node = doc["nodes"][index]
        if "mesh" in node:
            add(node)
    for scene in doc["scenes"][1:]:
        for index in scene["nodes"]:
            group = doc["nodes"][index]
            parent = roots[group["name"]]
            for child in group["children"]:
                add(doc["nodes"][child], parent)
    return serialize(meshes, LAYOUTS[name])
