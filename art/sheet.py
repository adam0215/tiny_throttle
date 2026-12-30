"""Thicken a regular grid of folded quads on its inner side."""
from collections import defaultdict
from math import atan2, pi

from scenery import ZERO, add, cross, dot, length, mul, sub, unit


def angle(a, b):
    return atan2(length(cross(a, b)), dot(a, b))


def sheet(mesh, rows, thickness, slots):
    width = len(slots) + 1
    if len(rows) < 2 or width < 2 or thickness <= 0 or any(len(row) != width for row in rows):
        raise ValueError("Expected a grid with one finish per strip and positive thickness")
    front = [mesh.verts.new(p) for row in rows for p in row]
    points = [tuple(v.co) for v in front]
    edges = defaultdict(list)
    cells = []
    for row in range(len(rows)-1):
        for col, slot in enumerate(slots):
            i = row*width + col
            ids = i, i+1, i+1+width, i+width
            a, b, c, d = (points[k] for k in ids)
            normal = unit(cross(sub(c, a), sub(d, b)))
            cells.append((ids, normal, slot))
            for u, v in zip(ids, ids[1:] + ids[:1]):
                edges[min(u, v), max(u, v)].append(normal)

    # A sharp crease contributes more to the bisector than a shallow fold.
    # An exposed edge acts as a right angle.
    normals = [ZERO] * len(points)
    for (a, b), faces in edges.items():
        n = mul(faces[0], pi/2) if len(faces) == 1 else mul(unit(add(*faces)), angle(*faces))
        normals[a] = add(normals[a], n)
        normals[b] = add(normals[b], n)
    for ids, normal, _ in cells:
        for i in ids:
            if length(normals[i]) < 1.e-12:
                normals[i] = normal
    normals = list(map(unit, normals))

    # Average the perpendicular distances using the corner angles.
    weight = [0.] * len(points)
    reach = [0.] * len(points)
    for ids, normal, _ in cells:
        for k, i in enumerate(ids):
            a = sub(points[ids[k-1]], points[i])
            b = sub(points[ids[(k+1)%4]], points[i])
            bend = angle(a, b)
            weight[i] += bend
            reach[i] += bend / abs(dot(normal, normals[i]))
    back = [mesh.verts.new(sub(p, mul(normals[i], thickness*reach[i]/weight[i]))) for i, p in enumerate(points)]
    for ids, _, slot in cells:
        mesh.faces.new([front[i] for i in ids]).material_index = slot
        mesh.faces.new([back[i] for i in reversed(ids)]).material_index = slot
        for a, b in zip(ids, ids[1:] + ids[:1]):
            if len(edges[min(a, b), max(a, b)]) == 1:
                mesh.faces.new([front[b], front[a], back[a], back[b]]).material_index = slot
