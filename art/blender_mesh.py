"""Blender's local-space source meshes for the portable scenery generators."""

def place(faces, center, materials, axes=None, *, smooth=None):
    """Place a component in the game frame, compensating for mirrored mounts."""
    from collections import defaultdict
    from scenery import X, Y, Z, add, cross, oriented, parts, sub, unit

    axes = axes or (X, Y, Z)
    mirrored = sum(x*y for x, y in zip(cross(axes[0], axes[1]), axes[2])) < 0
    transformed = []
    adjacent = defaultdict(list)
    for slot, path in faces:
        points = [add(center, oriented(axes, p)) for p in path]
        if mirrored:
            points.reverse()
        if smooth is None:
            parts[materials[slot]].face(points)
            continue
        a, b, c = points
        n = unit(cross(sub(b, a), sub(c, a)))
        transformed.append((slot, points, n))
        for p in points:
            adjacent[p].append(n)

    for slot, points, n in transformed:
        def corner(p):
            return unit(add(*(m for m in adjacent[p] if sum(a*b for a, b in zip(m, n)) >= smooth)))
        parts[materials[slot]].face(points, [corner(p) for p in points])



def read(path):
    # The source mesh has one local origin per tool and indexed, flat triangles.
    # Material slots are resolved per assembly so nothing splits a game draw.
    vertices = [None]
    shapes = {}
    for line in path.read_text().splitlines():
        key, *args = line.split()
        if key == "o":
            faces = shapes[args[0]] = []
        elif key == "v":
            vertices.append(tuple(map(float, args)))
        elif key == "usemtl":
            slot = int(args[0])
        elif key == "f":
            faces.append((slot, [vertices[int(i)] for i in args]))
    return shapes


def wavefront(models, title):
    import bpy

    # Solidify and bevel don't guarantee face order or which vertex starts
    # each quad. Canonicalise both before asking Blender to tessellate.
    rows = ["# Tiny Throttle | " + title + " | metres Z up | Blender fittings"]
    offset = 1
    for model in models:
        rows.append("o " + model.name)
        positions = [tuple(round(p*10000)/10000 for p in v.co) for v in model.vertices]
        vertices = sorted(set(positions))
        order = {p: i for i, p in enumerate(vertices)}
        faces = []
        for polygon in model.polygons:
            ids = [order[positions[i]] for i in polygon.vertices]
            head = ids.index(min(ids))
            faces.append((polygon.material_index, ids[head:] + ids[:head]))
        faces.sort()
        data = bpy.data.meshes.new("Export")
        data.from_pydata(vertices, [], [path for _, path in faces])
        for p in vertices:
            rows.append("v " + " ".join(f"{x:.4f}" for x in p))
        slot = None
        for tri in data.loop_triangles:
            material = faces[tri.polygon_index][0]
            if material != slot:
                slot = material
                rows.append(f"usemtl {slot}")
            rows.append("f " + " ".join(str(i+offset) for i in tri.vertices))
        print(model.name, len(data.loop_triangles), "triangles")
        offset += len(vertices)
        bpy.data.meshes.remove(data)
    return "\n".join(rows) + "\n"


def save(models, title, source, folder):
    import bpy
    import sys

    geometry = wavefront(models, title)
    if "--check" in sys.argv:
        if source.read_text() != geometry:
            raise ValueError(f"{source.name} needs rebuilding")
        return

    folder.mkdir(parents=True, exist_ok=True)
    (folder / source.name).write_text(geometry)
    bpy.context.preferences.filepaths.save_version = 0
    bpy.context.preferences.filepaths.file_preview_type = "NONE"
    target = folder / source.with_suffix(".blend").name
    bpy.ops.wm.save_as_mainfile(filepath=str(target.resolve()))
