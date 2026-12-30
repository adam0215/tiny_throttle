"""Blender 5.3 writer for a single verified workspace. All offsets belong to its DNA."""
from dataclasses import dataclass
import hashlib
from math import pi, sqrt
from pathlib import Path
import struct

from inspection import camera_axes
from scenery import add, length, mul, oriented, sub

LAYOUT = Path(__file__).with_name("workshop") / "layout.blend"
DIGEST = "bbb5f0191eae422347a93f2853ad9bbbd4687e0f3a8dfff8b6c141c722b52814"
HEADER = b"BLENDER17-01v0503"
RECORD = struct.Struct("<4sIQQQ")

# Start of each group of blocks, including the ID's private data.
VIEWPORT, SCENE, LAYER, COLLECTION = 355, 770, 1034, 1047
CAMERA, OBJECT, CAMERA_DATA = 1052, 1055, 1058
MESH, WORLD, MATERIAL, MATERIAL_END, DNA = 1099, 1121, 1135, 1216, 1297


def link(owner, index):
    # File-local IDs in a range disjoint from all template references.
    return 0x4000000000000000 + (owner << 20) + (index << 4)


@dataclass
class Block:
    code: bytes
    kind: int
    identifier: int
    count: int
    data: bytearray

    def put(self, offset, fmt, *values):
        struct.pack_into("<" + fmt, self.data, offset, *values)

    def label(self, name):
        raw = name.encode()
        if not 0 < len(raw) < 256 or b"\0" in raw:
            raise ValueError(f"Invalid Blender name {name}")
        # Preserve the ID's two-byte type prefix.
        self.put(42, "256s", raw)

    def emit(self, out):
        out.extend(RECORD.pack(self.code, self.kind, self.identifier, len(self.data), self.count))
        out.extend(self.data)


def read_layout(data):
    if hashlib.sha256(data).hexdigest() != DIGEST:
        raise ValueError(f"Restore the Blender 5.3 workspace at {LAYOUT}")
    blocks = []
    pos = len(HEADER)
    while pos < len(data):
        code, kind, key, size, count = RECORD.unpack_from(data, pos)
        pos += RECORD.size
        blocks.append(Block(code, kind, key, count, bytearray(data[pos:pos+size])))
        pos += size
    return blocks


def rotation(axes):
    """Blender stores quaternions in WXYZ order. Use the largest diagonal near half turns."""
    a = axes
    trace = sum(a[i][i] for i in range(3))
    if trace > 0:
        s = 2 * sqrt(1 + trace)
        return s/4, (a[1][2]-a[2][1])/s, (a[2][0]-a[0][2])/s, (a[0][1]-a[1][0])/s
    i = max(range(3), key=lambda k: a[k][k])
    j, k = (i+1) % 3, (i+2) % 3
    s = 2 * sqrt(1 + a[i][i] - a[j][j] - a[k][k])
    q = [(a[j][k]-a[k][j])/s, 0., 0., 0.]
    q[i+1], q[j+1], q[k+1] = s/4, (a[i][j]+a[j][i])/s, (a[k][i]+a[i][k])/s
    return tuple(q)


def focus(viewport, meshes):
    low, high = [float("inf")]*3, [float("-inf")]*3
    for mesh in meshes:
        basis = [mul(axis, k) for axis, k in zip(mesh.axes, mesh.scale)]
        for p in mesh.points:
            world = add(mesh.origin, oriented(basis, p))
            low = list(map(min, low, world))
            high = list(map(max, high, world))
    viewport.put(840, "f", max(.1, 1.45*length(sub(high, low))))
    viewport.put(856, "3f", *mul(add(low, high), -.5))


def rig(layout, view):
    # In a Blender scene the two softboxes can retain their true emitting area.
    w, x, y, z = rotation(camera_axes(view.eye, view.aim))
    layout[VIEWPORT].put(824, "5f", w, -x, -y, -z, 15*view.scale)
    layout[VIEWPORT].put(856, "3f", *mul(view.aim, -1))
    eyes = view.eye, mul((-4, -6, 6), view.scale), mul((6, 6, 8), view.scale)
    for i, eye in enumerate(eyes):
        layout[CAMERA+i].put(744, "3f", *eye)
        layout[CAMERA+i].put(828, "4f", *rotation(camera_axes(eye, view.aim)))
    layout[CAMERA_DATA].put(436, "f", view.lens)
    for i, power, width in ((1073, 1200, 4), (1086, 2000, 6)):
        energy = power * view.scale**2
        layout[i].put(440, "f", energy)
        layout[i].put(464, "f", width * view.scale)
        layout[i].put(560, "f", energy*4/pi)


def palettes(meshes):
    paints, names, slots = [], set(), []
    for mesh in meshes:
        indices = []
        for paint in mesh.paints:
            for i, (_, existing) in enumerate(paints):
                if existing == paint:
                    break
            else:
                i = len(paints)
                name = paint["name"]
                while name in names:
                    name += f".{i}"
                names.add(name)
                paints.append((name, paint))
            indices.append(i)
        slots.append(indices)
    return paints, slots


def packed(fmt, values):
    return struct.pack(f"<{len(values)}{fmt}", *values)


def columns(mesh):
    # One value per point, face corner, face or edge according to the
    # attribute's domain. Face-loop offsets are stored separately.
    yield len(mesh.points), packed("f", [v for p in mesh.points for v in p])
    yield len(mesh.vertices), packed("I", mesh.vertices)
    yield len(mesh.corners), packed("I", mesh.corners)
    yield len(mesh.slots), bytes([1])*len(mesh.slots)
    yield len(mesh.edges), packed("I", [v for edge in mesh.edges for v in edge])
    yield len(mesh.slots), packed("I", mesh.slots)


class Project:
    def __init__(self):
        self.layout = read_layout(LAYOUT.read_bytes())
        self.blocks = []
        self.paint_links = {self.layout[i].identifier: i for i in range(MATERIAL, MATERIAL_END)}

    def copy(self, index, owner, payload=None):
        sample = self.layout[index]
        data = bytearray(sample.data if payload is None else payload)
        block = Block(sample.code, sample.kind, link(owner, index), sample.count, data)
        self.blocks.append(block)
        return block

    def members(self, index, field, meshes, camera):
        first = index+1
        count = len(meshes) + (3 if camera else 0)
        head = self.layout[index]
        head.put(field, "QQ", link(0, first), link(count-1, first))
        self.blocks.append(head)
        for i in range(count):
            hidden = i >= len(meshes) or meshes[i].hidden
            sample = first+1 if index == LAYER and hidden else first
            entry = self.copy(sample, i)
            entry.identifier = link(i, first)
            target = link(i, OBJECT) if i < len(meshes) else self.layout[CAMERA+i-len(meshes)].identifier
            entry.put(0, "QQQ", link(i+1, first) if i+1 < count else 0, link(i-1, first) if i else 0, target)

    def object(self, i, mesh):
        obj = self.copy(OBJECT, i)
        obj.label(mesh.name)
        if mesh.parent is not None:
            obj.put(496, "Q", link(mesh.parent, OBJECT))
            obj.put(1054, "B", 2)  # Wire display for revealed contact shapes.
            obj.put(1084, "I", 4)  # Exclude contacts from renders.
        if mesh.hidden:
            obj.data[1040:1042] = self.layout[CAMERA].data[1040:1042]
        obj.put(560, "Q", link(i, MESH))
        count = len(mesh.paints)
        obj.put(720, "QQI", link(i, OBJECT+1), link(i, OBJECT+2), count)
        obj.put(744, "3f", *mesh.origin)
        obj.put(768, "3f", *mesh.scale)
        obj.put(828, "4f", *rotation(mesh.axes))
        self.copy(OBJECT+1, i, bytes(8 * count))
        self.copy(OBJECT+2, i, bytes(count))

    def mesh(self, i, mesh, slots):
        shell = self.copy(MESH, i)
        shell.label(mesh.name)
        shell.put(424, "Q", link(i, MESH+1))
        shell.put(432, "4I", len(mesh.points), len(mesh.edges), len(mesh.slots), len(mesh.vertices))
        shell.put(448, "QQ", link(i, MESH+21), link(i, MESH+2))
        shell.put(1618, "H", len(slots))
        self.copy(MESH+1, i, packed("Q", [link(slot, MATERIAL) for slot in slots]))
        storage = self.copy(MESH+2, i)
        for col, (count, data) in enumerate(columns(mesh)):
            start = MESH + 3 + 3*col
            storage.put(24*col, "Q", link(i, start))
            storage.put(24*col+16, "Q", link(i, start+2))
            self.copy(start, i)
            self.copy(start+1, i, data)
            column = self.copy(start+2, i)
            column.put(0, "3Q", link(i, start+1), link(i, 2000+col), count)
        self.copy(MESH+21, i, packed("I", mesh.starts))

    def paint(self, owner, label, material):
        # Clone a Principled BSDF and its output node. Only relocate pointers
        # internal to this material. Preserve socket limits and subtypes.
        tree = {}
        for i in range(MATERIAL, MATERIAL_END):
            block = tree[i] = self.copy(i, owner)
            for offset in range(0, len(block.data)-7, 8):
                value, = struct.unpack_from("<Q", block.data, offset)
                if value and value in self.paint_links:
                    block.put(offset, "Q", link(owner, self.paint_links[value]))
        finish = material["pbrMetallicRoughness"]
        color = finish["baseColorFactor"]
        roughness = finish["roughnessFactor"]
        metallic = finish["metallicFactor"]
        tree[MATERIAL].label(label)
        tree[MATERIAL].put(420, "4f", *color)
        tree[MATERIAL].put(464, "ff", roughness, metallic)
        tree[1139].put(0, "4f", *color)
        tree[1141].put(4, "f", metallic)
        tree[1143].put(4, "f", roughness)
        if "emissiveFactor" in material:
            tree[1199].put(0, "3f", *material["emissiveFactor"])
        extensions = material.get("extensions", {})
        for key, prop, i in (("ior", "ior", 1145), ("transmission", "transmissionFactor", 1177),
                             ("emissive_strength", "emissiveStrength", 1201)):
            if (optics := extensions.get("KHR_materials_" + key)):
                tree[i].put(4, "f", optics[prop])


def serialize(meshes, view=None):
    if not meshes or len({mesh.name for mesh in meshes}) != len(meshes):
        raise ValueError("An editable scene needs uniquely named meshes")
    project = Project()
    layout, blocks = project.layout, project.blocks
    paints, slots = palettes(meshes)
    if view:
        rig(layout, view)
    else:
        focus(layout[VIEWPORT], meshes)
        layout[SCENE].put(416, "Q", 0)

    blocks.extend(layout[:LAYER])
    project.members(LAYER, 88, meshes, view)
    blocks.extend(layout[LAYER+5:COLLECTION])
    project.members(COLLECTION, 416, meshes, view)
    if view:
        blocks.extend(layout[CAMERA:OBJECT])
    for i, mesh in enumerate(meshes):
        project.object(i, mesh)
    if view:
        blocks.extend(layout[CAMERA_DATA:MESH])
    for i, mesh in enumerate(meshes):
        project.mesh(i, mesh, slots[i])
    blocks.extend(layout[WORLD:MATERIAL])
    for i, (name, paint) in enumerate(paints):
        project.paint(i, name, paint)
    blocks.extend(layout[DNA:])

    data = bytearray(HEADER)
    for block in blocks:
        block.emit(data)
    return data
