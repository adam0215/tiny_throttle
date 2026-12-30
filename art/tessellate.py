"""Snap, order and triangulate authored polygons on the 0.1 mm source grid."""
from scenery import ZERO, add, cross, dot, sub


def corner(point):
    if len(point) != 3 or not all(-8192 <= v <= 8192 for v in point):
        raise ValueError(f"Invalid workbench vertex {point}")
    return tuple(round(x*10000) for x in point)


def local(point):
    return tuple(x/10000 for x in point)


def normal(a, b, c):
    return cross(sub(b, a), sub(c, a))


def triangles(loop):
    if len(loop) == 3:
        yield loop
        return
    if len(loop) == 4:
        a, b, c, d = loop
        first, second = normal(a, b, c), normal(a, c, d)
        # A tight bend can fold one half of a quad back over the other.
        if first == ZERO or second == ZERO or dot(first, second) < 0:
            yield a, b, d
            yield b, c, d
        else:
            yield a, b, c
            yield a, c, d
        return

    # Project tests on the area normal of the original contour, including
    # boundary points that lie exactly on a proposed diagonal.
    axis = add(*(normal(loop[0], loop[i-1], loop[i]) for i in range(2, len(loop))))

    def positive(a, b, c):
        return dot(normal(a, b, c), axis) > 0

    def inside(a, b, c, point):
        return not (positive(b, a, point) or positive(c, b, point) or positive(a, c, point))

    ring = list(loop)
    at, step = 0, 1
    while len(ring) > 3:
        for _ in ring:
            a, b, c = ring[at-1], ring[at], ring[(at+1) % len(ring)]
            if positive(a, b, c) and not any(inside(a, b, c, p) for p in ring if p not in (a, b, c)):
                yield a, b, c
                ring.pop(at)
                break
            at = (at + step) % len(ring)
        else:
            raise ValueError("Cannot triangulate contour")
        # Skip the adjacent corner, then change direction at a recess.
        at = (at + (1 if step > 0 else -2)) % len(ring)
        if not positive(ring[at-1], ring[at], ring[(at+1) % len(ring)]):
            at = (at + step) % len(ring)
            step = -step
    yield tuple(ring)


def loops(form, *, snap=False):
    """Keep the same first corner in the editable mesh and the source OBJ."""
    for slot, points in form.polygons():
        vertices = tuple(map(corner, points))
        if len(points) < 3 or len(set(vertices)) != len(points):
            raise ValueError(f"Polygon on {form.name} collapses at 0.1 mm resolution")
        first = vertices.index(min(vertices))
        path = vertices if snap else points
        yield slot, path[first:] + path[:first]


def component(form):
    from fittings import Component

    ordered = sorted(loops(form, snap=True))
    if not ordered:
        raise ValueError(f"Missing polygons on {form.name}")

    part = Component(loose=[local(corner(p)) for p in form.datums()])
    for slot, loop in ordered:
        for tri in triangles(loop):
            if normal(*tri) == ZERO:
                raise ValueError(f"Degenerate triangle on {form.name}")
            part.faces.append((slot, tuple(map(local, tri))))
    return part
