"""Static scenery primitives in metres and a glTF 2.0 writer.

Run each generator in its own interpreter. Group by finish in the GLB and
keep the named contact shapes separate from the visible, detailed mesh.
"""
from collections import defaultdict
import json
from math import cos, sin, sqrt, pi, tau
import struct


X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)
ZERO = (0, 0, 0)


def add(a, *other):
    return tuple(map(sum, zip(a, *other)))


def sub(a, b):
    return tuple(x - y for x, y in zip(a, b))


def mul(a, k):
    return tuple(x * k for x in a)


def cross(a, b):
    x, y, z = a
    u, v, w = b
    return (y * w - z * v, z * u - x * w, x * v - y * u)


def length(a):
    return sqrt(sum(x * x for x in a))


def unit(a):
    return mul(a, 1 / length(a))


def frame(direction):
    w = unit(direction)
    u = unit(cross(Y if abs(w[1]) < 0.9 else Z, w))
    return (u, cross(w, u), w)


def oriented(axes, p):
    return add(*(mul(v, dist) for v, dist in zip(axes, p)))


def gltf(p):
    x, y, z = p
    return (x, z, -y)


class Part:
    def __init__(self):
        self.vertices = {}
        self.indices = []

    def face(self, corners, normals=None):
        a, b, c = corners[:3]
        n = cross(sub(b, a), sub(c, a))
        if length(n) < 1e-10:
            return
        if normals is None:
            normals = [unit(n)] * len(corners)
        ids = []
        for p, normal in zip(corners, normals):
            vertex = (*gltf(p), *gltf(normal))
            ids.append(self.vertices.setdefault(vertex, len(self.vertices)))
        for j in range(2, len(ids)):
            self.indices.extend((ids[0], ids[j-1], ids[j]))


parts = defaultdict(Part)
colliders = []


def proxy(p, size, axis=Z, round_body=False):
    colliders.append((p, size, axis, round_body))


def box(mat, p, size, axes=(X, Y, Z)):
    for i in range(3):
        side = mul(axes[i], size[i] / 2)
        u = mul(axes[(i+1) % 3], size[(i+1) % 3] / 2)
        v = mul(axes[(i+2) % 3], size[(i+2) % 3] / 2)
        for sign in (-1, 1):
            face = add(p, mul(side, sign))
            parts[mat].face([
                add(face, mul(u, a), mul(v, b * sign))
                for a, b in ((-1,-1), (1,-1), (1,1), (-1,1))
            ])


def beam(mat, a, b, width, thickness=None):
    delta = sub(b, a)
    box(mat, mul(add(a, b), 0.5), (width, thickness or width, length(delta)), frame(delta))


def shell(mat, p, axis, profile, segments=32, smooth=False):
    """Sweep (axial distance, radius) from the minus end towards the plus end."""
    u, v, w = frame(axis)
    spokes = [
        add(mul(u, cos(phi)), mul(v, sin(phi)))
        for phi in (tau * j / segments for j in range(segments))
    ]
    rings = [
        [add(p, mul(w, z), mul(dir_, radius)) for dir_ in spokes]
        for z, radius in profile
    ]

    def tangent(i, j):
        z, radius = profile[i]
        end, next_radius = profile[j]
        return unit((end-z, radius-next_radius))

    for i in range(len(profile)-1):
        a, b = rings[i:i+2]
        n1 = n2 = tangent(i, i+1)
        if smooth:
            n1 = tangent(max(i-1, 0), i+1)
            n2 = tangent(i, min(i+2, len(profile)-1))

        def normal(n, j):
            return add(mul(spokes[j], n[0]), mul(w, n[1]))

        for j in range(segments):
            k = (j+1) % segments
            if profile[i][1] == 0:
                parts[mat].face((p if a[j] == p else a[j], b[k], b[j]))
            elif profile[i+1][1] == 0:
                parts[mat].face((a[j], a[k], b[j]))
            else:
                parts[mat].face(
                    (a[j], a[k], b[k], b[j]),
                    (normal(n1, j), normal(n1, k), normal(n2, k), normal(n2, j)),
                )


def cylinder(mat, center, axis, radius, depth, segments=14):
    d = depth / 2
    shell(mat, center, axis, [(-d, 0), (-d, radius), (d, radius), (d, 0)], segments)


def rod(mat, a, b, radius, segments=10):
    cylinder(mat, mul(add(a, b), 0.5), sub(b, a), radius, length(sub(b, a)), segments)


def loft(mat, p, sections, radius, axes=(X, Y, Z)):
    """Rounded rectangular sections (height, half width, half depth, offset y)."""
    rings = []
    for z, xhalf, yhalf, y in sections:
        ring = []
        for i, (sx, sy) in enumerate(((1,1), (-1,1), (-1,-1), (1,-1))):
            for j in range(5):
                angle = pi * (i + j / 4) / 2
                q = ((xhalf - radius)*sx + radius*cos(angle),
                     y + (yhalf - radius)*sy + radius*sin(angle), z)
                ring.append(add(p, oriented(axes, q)))
        rings.append(ring)
    for lower, upper in zip(rings, rings[1:]):
        for j in range(len(lower)):
            parts[mat].face((lower[j-1], lower[j], upper[j], upper[j-1]))
    parts[mat].face(rings[0][::-1])
    parts[mat].face(rings[-1])


def export(path, paints, generator):
    data = bytearray()
    scene = {
        "asset": {"version":"2.0", "generator":generator},
        "scene": 0, "scenes":[{"nodes":[]}], "nodes": [],
        "meshes": [], "accessors": [], "bufferViews": [], "materials": [],
    }

    def append(key, obj):
        scene[key].append(obj)
        return len(scene[key])-1

    def accessor(values, indices=False):
        while len(data)%4:
            data.append(0)
        base = len(data)
        fmt = "<I" if indices else "<3f"
        for v in values:
            data.extend(struct.pack(fmt, v) if indices else struct.pack(fmt,*v))
        view = append("bufferViews", {"buffer":0, "byteOffset":base, "byteLength":len(data)-base})
        record = {"bufferView":view, "count":len(values),
                  "type":"SCALAR" if indices else "VEC3", "componentType":5125 if indices else 5126}
        if not indices:
            record["min"] = list(map(min, zip(*values)))
            record["max"] = list(map(max, zip(*values)))
        return append("accessors",record)

    def mesh(name, source, material=None):
        prim = {
            "attributes": {
                "POSITION":accessor([v[:3] for v in source.vertices]),
                "NORMAL":accessor([v[3:] for v in source.vertices]),
            },
            "indices":accessor(source.indices, True),
        }
        if material is not None:
            prim["material"] = material
        return append("meshes", {"name":name, "primitives":[prim]})

    def node(**values):
        scene["scenes"][0]["nodes"].append(append("nodes", values))

    for name,color in paints.items():
        factor = [((k/255+0.055)/1.055)**2.4 for k in color]
        material = append("materials", {
            "name":name, "pbrMetallicRoughness":{
                "baseColorFactor":[*factor,1.0], "metallicFactor":float(name.endswith(("@19","@10"))),
                "roughnessFactor":0.86 if name.endswith("@7") else 0.37,
            },
        })
        node(name=name, mesh=mesh(name,parts[name],material))

    box("Box",ZERO,(1,1,1))
    cylinder("Cylinder",ZERO,Z,0.5,1,16)
    proxies = [mesh("Box",parts["Box"]),mesh("Cylinder",parts["Cylinder"])]
    for i,(p,size,axis,round_body) in enumerate(colliders):
        u,v,w = frame(axis)
        x,y,z = [mul(a,scale) for a,scale in zip((u,v,w),size)]
        matrix = [*gltf(x),0,*gltf(z),0,*gltf(mul(y,-1)),0,*gltf(p),1]
        shape = "cylinder" if round_body else "box"
        node(name=f"COLLIDER_{shape}_{i}",mesh=proxies[round_body],matrix=matrix)

    scene["buffers"] = [{"byteLength":len(data)}]
    text = json.dumps(scene,separators=(",",":")).encode()
    text += b" " * (-len(text)%4)
    path.parent.mkdir(parents=True,exist_ok=True)
    with path.open("wb") as file:
        file.write(struct.pack("<4sII",b"glTF",2,28+len(data)+len(text)))
        file.write(struct.pack("<I4s",len(text),b"JSON"))
        file.write(text)
        file.write(struct.pack("<I4s",len(data),b"BIN\0"))
        file.write(data)
    print(f"{path} · {sum(len(p.indices) for p in parts.values())//3:,} source triangles")
