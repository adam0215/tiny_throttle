"""Small, self-contained glTF 2.0 files for the modelling tools."""
import json
from pathlib import Path
import struct
import tempfile


def publish(path, data):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=path.parent) as scratch:
        staged = Path(scratch) / path.name
        staged.write_bytes(data)
        staged.replace(path)


def decode(data):
    if len(data) < 28 or struct.unpack_from("<4sII", data) != (b"glTF", 2, len(data)):
        raise ValueError("Expected a complete glTF 2.0 binary")
    size, kind = struct.unpack_from("<I4s", data, 12)
    at = 20 + size
    if kind != b"JSON" or size % 4 or at + 8 > len(data):
        raise ValueError("Invalid GLB JSON chunk")
    length, kind = struct.unpack_from("<I4s", data, at)
    if kind != b"BIN\0" or length % 4 or at + 8 + length != len(data):
        raise ValueError("Invalid GLB binary chunk")
    doc = json.loads(data[20:at])
    if not isinstance(doc, dict) or not isinstance(doc.get("asset"), dict) or doc["asset"].get("version") != "2.0":
        raise ValueError("Expected a glTF 2.0 asset")
    buffers = doc.get("buffers")
    if not isinstance(buffers, list) or len(buffers) != 1 or not isinstance(buffers[0], dict):
        raise ValueError("Expected a single embedded GLB buffer")
    span = buffers[0].get("byteLength")
    if "uri" in buffers[0] or type(span) is not int or not 0 < span <= length or length - span > 3:
        raise ValueError("Expected a single embedded GLB buffer")
    return doc, memoryview(data)[at + 8:at + 8 + span]


def encode(doc, data):
    doc = dict(doc, buffers=[{"byteLength": len(data)}])
    text = json.dumps(doc, allow_nan=False, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    body = bytes(data) + b"\0" * (-len(data) % 4)
    return (struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(body))
            + struct.pack("<I4s", len(text), b"JSON") + text
            + struct.pack("<I4s", len(body), b"BIN\0") + body)


class Writer:
    """One buffer shared by indexed, flat or smooth parts in one or more scenes."""

    def __init__(self, generator, name=None):
        self.body = bytearray()
        scene = {"nodes": []}
        if name:
            scene["name"] = name
        self.doc = {
            "asset": {"version": "2.0", "generator": generator},
            "scene": 0, "scenes": [scene], "nodes": [],
            "meshes": [], "accessors": [], "bufferViews": [], "materials": [],
        }

    def append(self, key, item):
        items = self.doc[key]
        items.append(item)
        return len(items) - 1

    def node(self, scene=0, **values):
        self.doc["scenes"][scene]["nodes"].append(self.append("nodes", values))

    def accessor(self, values, indices=False):
        start = len(self.body)
        if indices:
            self.body.extend(struct.pack(f"<{len(values)}I", *values))
        else:
            lane = struct.Struct("<3f")
            for point in values:
                self.body.extend(lane.pack(*point))
        view = self.append("bufferViews", {"buffer": 0, "byteOffset": start, "byteLength": len(self.body)-start})
        record = {"bufferView": view, "count": len(values),
                  "type": "SCALAR" if indices else "VEC3", "componentType": 5125 if indices else 5126}
        if not indices:
            record["min"] = list(map(min, zip(*values)))
            record["max"] = list(map(max, zip(*values)))
        return self.append("accessors", record)

    def primitive(self, vertices, indices, material=None):
        attributes = {"POSITION": self.accessor([v[:3] for v in vertices]),
                      "NORMAL": self.accessor([v[3:] for v in vertices])}
        part = {"attributes": attributes, "indices": self.accessor(indices, True)}
        if material is not None:
            part["material"] = material
        return part

    def finish(self):
        return encode(self.doc, self.body)


def item(records, index):
    if not isinstance(records, list) or type(index) is not int or not 0 <= index < len(records):
        raise ValueError(f"Unknown glTF index {index}")
    return records[index]


class Stream:
    """A bounded view of a dense glTF position or index accessor."""

    def __init__(self, doc, data, index, *, indices=False):
        accessor = item(doc["accessors"], index)
        view = item(doc["bufferViews"], accessor["bufferView"])
        component = accessor["componentType"]
        if "sparse" in accessor or accessor.get("normalized") or view["buffer"] != 0:
            raise ValueError("Use dense, uncompressed GLB geometry")
        if indices and component in (5121, 5123, 5125) and accessor["type"] == "SCALAR":
            self.lane = struct.Struct({5121: "<B", 5123: "<H", 5125: "<I"}[component])
        elif not indices and component == 5126 and accessor["type"] == "VEC3":
            self.lane = struct.Struct("<3f")
        else:
            raise ValueError("Expected float32 positions or unsigned indices")

        offset = view.get("byteOffset", 0)
        length = view["byteLength"]
        start = accessor.get("byteOffset", 0)
        self.stride = view.get("byteStride", self.lane.size)
        self.count = accessor["count"]
        for n in (offset, length, start, self.stride, self.count):
            if type(n) is not int or n < 0:
                raise ValueError("Expected a nonnegative integer for each GLB offset and length")
        width = self.lane.size if indices else 4
        if not (0 < self.count <= 3 * 2**20 and self.lane.size <= self.stride <= 252
                and self.stride % width == start % width == offset % width == 0
                and offset + length <= len(data)
                and start + self.stride * (self.count - 1) + self.lane.size <= length):
            raise ValueError("Invalid GLB accessor range or stride")
        self.at = offset + start
        self.data = data

    def __getitem__(self, i):
        if not 0 <= i < self.count:
            raise ValueError("Vertex index outside its position stream")
        return self.lane.unpack_from(self.data, self.at + i * self.stride)


def triangles(doc, data, primitive, limit):
    if primitive.get("mode", 4) != 4 or primitive.get("targets"):
        raise ValueError("Use a triangulated mesh without morph targets")
    points = Stream(doc, data, primitive["attributes"]["POSITION"])
    ids = Stream(doc, data, primitive["indices"], indices=True) if "indices" in primitive else None
    count = ids.count if ids else points.count
    if count % 3 or count // 3 > limit:
        raise ValueError("Invalid or excessive triangle count")
    for start in range(0, count, 3):
        triangle = []
        for i in range(start, start + 3):
            x, z, y = points[ids[i][0] if ids else i]
            triangle.append((x, -y, z))
        yield tuple(triangle)
