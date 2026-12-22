#!/usr/bin/env python3
"""Build a static, editable glTF of an original orchard tractor using only Python.

All dimensions are metres. The tractor points up the Y axis with its axle
across X. Each paint group has one indexed primitive. The separate collision
nodes are retained as named objects in Blender and excluded from rendering by
the scenery compiler.
"""

from collections import defaultdict
import json
from math import cos, sin, sqrt, pi, tau
from pathlib import Path
import struct
import sys


X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)
ZERO = (0, 0, 0)
BODY = "Vermilion@0"
RIM = "Cream@4"
STEEL = "Galvanized@10"
DARK = "Iron@19"
RUBBER = "Rubber@7"
GLASS = "Cab@15"
LENS = "Lamp@15"
AMBER = "Signal@4"
PAINT = {
    BODY: (188, 50, 29),
    RIM: (225, 209, 171),
    STEEL: (151, 148, 139),
    DARK: (52, 53, 49),
    RUBBER: (31, 31, 30),
    GLASS: (52, 86, 93),
    LENS: (202, 219, 211),
    AMBER: (237, 128, 30),
}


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


def wheel(side, rear):
    r, half, dx, dy = (0.778, 0.214, 0.907, -1.042) if rear else (0.496, 0.139, 0.828, 1.283)
    p = (dx * side, dy, r)
    out = mul(X, side)
    wall = [
        (-0.70, 0.54), (-0.95, 0.63), (-1.015, 0.76), (-0.94, 0.865),
        (-0.81, 0.926), (-0.50, 0.949), (0., 0.956), (0.50, 0.949),
        (0.81, 0.926), (0.94, 0.865), (1.015, 0.76), (0.95, 0.63),
        (0.86, 0.557), (0.63, 0.537),
    ]
    shell(RUBBER, p, out, [(w * half, v * r) for w, v in wall], 48, True)
    shell(RIM, p, out, [
        (-half * 0.83, 0.), (-half * 0.83, r * 0.585), (half * 0.85, r * 0.585),
        (half * 0.89, r * 0.551), (half * 0.85, r * 0.495), (half * 0.65, r * 0.474),
        (half * 0.43, r * 0.459), (half * 0.29, r * 0.395), (half * 0.29, 0.),
    ], 36)
    shell(BODY, p, out, [
        (half * 0.35, r * 0.09), (half * 0.24, r * 0.384),
        (half * 0.39, r * 0.388), (half * 0.62, r * 0.316),
        (half * 0.79, r * 0.264), (half * 0.79, r * 0.16),
    ], 32)
    cylinder(DARK, add(p, mul(out, half * 0.78)), out, r * 0.181, half * 0.52, 20)
    cylinder(STEEL, add(p, mul(out, half * 1.025)), out, r * 0.094, half * 0.17, 16)
    for i in range(8):
        phi = tau * i / 8
        bolt = add(p, mul(out, half * 0.77), mul((0,cos(phi),sin(phi)), r * 0.221))
        cylinder(STEEL, bolt, out, r * 0.038, half * 0.21, 6)

    # Overlapping herringbone bars wrap the tread. The rear pair has deeper
    # lugs and a different phase from the steering wheels.
    pitch = 23 if rear else 19
    for i in range(pitch):
        for lane in (-1, 1):
            angle = tau * (i + (0.24 if lane > 0 else 0)) / pitch
            radial = (0, cos(angle), sin(angle))
            tangent = cross(radial, X)
            across = add(mul(X, 0.842), mul(tangent, lane * 0.54))
            offset = add(mul(X, lane * 0.424 * half), mul(radial, 0.962 * r))
            box(RUBBER, add(p, offset), (1.149 * half, 0.114 * r, 0.075 * r),
                (across, cross(radial, across), radial))
    proxy(p, (r * 2, r * 2, 2 * half), X, True)


def fender(side):
    p = (0.916 * side, -1.042, 0.778)
    # The swept steel arch turns down at its edges, clearing the lugs.
    section = [(-0.253, 0.8), (-0.25, 0.847), (-0.214, 0.879),
               (0.214, 0.879), (0.25, 0.847), (0.253, 0.802)]
    rings = []
    for i in range(19):
        phi = 0.32 + (pi - 0.61) * i / 18
        rings.append([add(p, (x, cos(phi)*r, sin(phi)*r)) for x,r in section])
    for a,b in zip(rings,rings[1:]):
        for i in range(1,len(a)):
            parts[BODY].face((a[i-1], b[i-1], b[i], a[i]))
            parts[DARK].face((a[i-1], a[i], b[i], b[i-1]))
    box(DARK, (0.943*side, -1.864, 1.129), (0.276,0.101,0.144))
    box(AMBER, (1.003*side, -1.924, 1.137), (0.109,0.024,0.083))
    box(BODY, (0.879*side, -1.924, 1.137), (0.109,0.024,0.083))
    box(RUBBER, (0.929*side,-1.882,0.857), (0.439,0.04,0.481))


def chassis():
    box(DARK, (0., 0., 0.652), (0.693,3.54,0.41))
    box(DARK, (0.,-0.98,0.997), (1.238,1.56,0.591))
    proxy((0.,-0.91,0.923), (1.294,1.629,0.948))
    proxy((0., 0.831,0.97), (1.002,2.035,1.048))
    for y,z,r in [(-1.042,0.778,0.129), (1.283,0.496,0.093)]:
        cylinder(DARK, (0,y,z), X, r, 1.71, 16)
        cylinder(STEEL, (0,y,z), X, r*1.12, 1.434, 16)
    rod(DARK, (-0.784,1.16,0.456), (0.784,1.16,0.456), 0.034)
    for side in (-1,1):
        beam(DARK, (0.281*side,-1.63,0.6), (0.431*side,-2.16,0.463), 0.091)
        rod(STEEL, (0.352*side,-1.58,1.12), (0.407*side,-2.01,0.49), 0.032)
        for i in range(3):
            y = 0.39 + 0.235*i
            cylinder(DARK, (0.365*side,y,0.939), X, 0.095, 0.18)
            cylinder(STEEL, (0.456*side,y,0.939), X, 0.069, 0.014)
        rod(STEEL, (0.459*side,0.281,0.796), (0.459*side,1.411,0.796),0.018)
    cylinder(STEEL, (0.,-1.829,0.591),Y,0.079,0.356)
    box(DARK, (0.,1.875,0.568),(1.386,0.226,0.206))
    for i in range(-4,5):
        box(DARK,(0.089*i,1.969,0.615),(0.081,0.346,0.347))
    for side in (-1,1):
        cylinder(STEEL,(side*0.596,1.989,0.568),Y,0.043,0.032,6)
    proxy((0.,1.971,0.603), (1.31,0.32,0.33))


def bonnet():
    loft(BODY, (0.,0.888,0.), [
        (0.937,0.475,0.934,0.), (0.982,0.502,0.934,0.),
        (1.473,0.521,0.937,0.), (1.579,0.478,0.935,0.),
        (1.638,0.359,0.895,-0.01), (1.662,0.173,0.873,-0.012),
    ], 0.068)
    loft(DARK,(0.,1.824,1.277),[
        (0.,0.412,0.263,0.),(0.038,0.412,0.263,0.)
    ],0.049, (X, mul(Z,-1), Y))
    for j in range(-8,9):
        box(STEEL,(j*0.042,1.873,1.279),(0.013,0.023,0.441))
    for side in (-1,1):
        box(RIM,(0.519*side,0.87,1.413),(0.018,1.749,0.143))
        box(DARK,(0.531*side,1.294,1.424),(0.019,0.382,0.082))
        for j in range(9):
            y = 0.109 + j*0.082
            beam(DARK,(0.513*side,y,1.292),(0.503*side,y+0.084,1.058),0.022)
        box(STEEL,(0.539*side,1.264,1.426),(0.009,0.24,0.021))
        lamp = (0.559*side,1.627,1.231)
        rod(DARK, (0.436*side,1.627,1.204), lamp, 0.073)
        cylinder(RIM,lamp,Y,0.127,0.183,24)
        cylinder(DARK,add(lamp,(0.,0.088,0.)),Y,0.111,0.039,24)
        cylinder(LENS,add(lamp,(0.,0.112,0.)),Y,0.093,0.022,24)
    cylinder(RIM, (0.,1.882,1.392),Y,0.107,0.026,32)
    cylinder(BODY,(0.,1.897,1.392),Y,0.081,0.018,32)
    box(STEEL,(0.,1.908,1.392),(0.079,0.013,0.023))
    # A narrow stack, a heat shield with bands and a weighted rain flap.
    shell(DARK,(0.358,0.489,0.),Z,[
        (1.42,0.061),(1.71,0.061),(1.759,0.093),(2.209,0.093),
        (2.26,0.055),(2.617,0.055),(2.617,0.044),(2.53,0.044),
    ],20)
    for z in (1.823,2.145,2.597):
        cylinder(STEEL,(0.358,0.489,z),Z,0.099 if z<2.5 else 0.061,0.031,20)
    box(DARK,(0.358,0.48,2.636),(0.116,0.157,0.016))
    cylinder(DARK,(-0.282,0.825,1.742),Z,0.054,0.374)
    cylinder(DARK,(-0.282,0.825,1.931),Z,0.103,0.066)
    proxy((0.358,0.489,2.071), (0.175,0.175,1.09), Z, True)


def cabin():
    # The swept windscreen and side glazing meet under the cream rain lip.
    loft(BODY,(0.,-0.862,0.),[
        (0.986,0.596,0.689,0.), (1.316,0.668,0.824,0.),
        (1.545,0.66,0.826,0.),
    ],0.051)
    loft(GLASS,(0.,-0.86,0.),[
        (1.537,0.643,0.809,0.),(2.59,0.692,0.703,-0.034)
    ],0.042)
    loft(RIM,(0.,-0.89,0.),[
        (2.566,0.741,0.792,0.), (2.633,0.778,0.819,0.),
        (2.697,0.749,0.808,0.), (2.738,0.61,0.687,0.),
    ],0.09)
    proxy((0.,-0.877,2.04), (1.429,1.572,1.369))
    for sign in (-1,1):
        for side in (-1,1):
            beam(DARK,(0.637*side,-0.86+sign*0.769,1.455),
                 (0.688*side,-0.894+sign*0.686,2.607),0.063)
            cylinder(DARK,(0.565*side,-0.911+sign*0.809,2.653),Y,0.081,0.083,20)
            cylinder(LENS,(0.565*side,-0.911+sign*0.856,2.653),Y,0.066,0.019,20)
        box(RUBBER,(0.,-0.86+sign*0.796,1.537),(1.32,0.067,0.064))
        beam(RUBBER,(0.,-0.86+sign*0.817,1.541),
             (0.,-0.894+sign*0.707,2.57),0.026)
    beam(DARK,(-0.35,-0.13,2.528),(0.211,-0.029,1.856),0.017)
    beam(RUBBER,(-0.021,-0.056,1.754),(0.451,-0.077,1.957),0.023)
    for side in (-1,1):
        beam(RUBBER,(0.647*side,-1.14,1.541),(0.692*side,-1.15,2.584),0.049)
        box(STEEL,(0.672*side,-1.051,1.462),(0.053,0.145,0.032))
        beam(DARK,(0.637*side,-0.18,2.453),(0.952*side,-0.094,2.51),0.026)
        beam(DARK,(0.952*side,-0.094,2.51),(0.952*side,-0.094,2.268),0.026)
        box(DARK,(0.952*side,-0.094,2.363),(0.15,0.062,0.232))
        box(GLASS,(0.952*side,-0.131,2.363),(0.139,0.029,0.216))
        for step in (0,1,2):
            x = side*(0.814-step*0.092)
            box(STEEL, (x,0.027,0.489+step*0.222),(0.253,0.356,0.053))
        beam(DARK,(0.811*side,-0.131,0.477),(0.587*side,-0.131,1.119),0.062)
        rod(STEEL,(0.731*side,-0.177,1.053),(0.735*side,-0.211,1.933),0.02)
        rod(STEEL,(0.735*side,-0.211,1.933),(0.63*side,-0.211,1.933),0.019)
        box(AMBER,(0.725*side,-0.21,2.638),(0.123,0.19,0.091))
    cylinder(DARK,(0.463,-1.09,2.772),Z,0.114,0.113)
    shell(AMBER,(0.463,-1.09,2.8),Z,[
        (0.,0.097),(0.106,0.084),(0.135,0.068),(0.144,0.)
    ],20)


def export(path):
    data = bytearray()
    scene = {
        "asset": {"version":"2.0", "generator":"Tiny Throttle orchard model"},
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

    for name,color in PAINT.items():
        factor = [((k/255+0.055)/1.055)**2.4 for k in color]
        material = append("materials", {
            "name":name, "pbrMetallicRoughness":{
                "baseColorFactor":[*factor,1.0], "metallicFactor":float(name in (DARK,STEEL)),
                "roughnessFactor":0.86 if name==RUBBER else 0.37,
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


if __name__ == "__main__":
    chassis()
    for side in (-1,1):
        wheel(side,False)
        wheel(side,True)
        fender(side)
    bonnet()
    cabin()
    export(Path(sys.argv[1]) if len(sys.argv)>1 else Path("target/tractor.glb"))
