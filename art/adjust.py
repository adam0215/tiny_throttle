"""Apply a sequence of local fitting edits before snapping to the source grid."""
from math import cos, isfinite, radians, sin

from scenery import ZERO, sub


def number(value):
    if type(value) not in (int, float) or not isfinite(value):
        raise ValueError("Expected a finite number")
    return value


def triple(vector):
    if not isinstance(vector, (list, tuple)) or len(vector) != 3:
        raise ValueError("Supply three numbers per axis vector")
    return tuple(map(number, vector))


def grid(point):
    if not all(-8192 <= x <= 8192 for x in point):
        raise ValueError("Fitting outside the 8192 m coordinate limit")
    return tuple(round(x * 10000) / 10000 for x in point)


def deform(points, *, min_m=(-8192,)*3, max_m=(8192,)*3, feather_m=0.,
           origin_m=ZERO, scale=(1.,)*3, angles_deg=ZERO, offset_m=ZERO,
           twist_deg_m=0., taper_per_m=0.):
    low, high, pivot, scale, angles, offset = map(triple, (min_m, max_m, origin_m, scale, angles_deg, offset_m))
    feather, twist, taper = map(number, (feather_m, twist_deg_m, taper_per_m))
    if feather < 0 or min(scale) <= 0 or any(a > b for a, b in zip(low, high)):
        raise ValueError("Use ordered limits, a positive scale and a nonnegative feather")

    result = {}
    selected = False
    for p in points:
        result[p] = p
        gap = max(0., *sub(low, p), *sub(p, high))
        if gap > 0 and gap >= feather:
            continue
        selected = True
        t = 1 - gap/feather if feather else 1.
        weight = t*t*(3 - 2*t)
        delta = sub(p, pivot)
        factor = 1 + delta[2]*taper
        if factor <= 0:
            raise ValueError("Taper would turn a surface inside out")
        v = [x*k for x, k in zip(delta, scale)]
        v[0] *= factor
        v[1] *= factor
        for axis, angle in enumerate((angles[0], angles[1], angles[2] + twist*delta[2])):
            if not angle:
                continue
            c, s = cos(radians(angle)), sin(radians(angle))
            a, b = (axis+1) % 3, (axis+2) % 3
            v[a], v[b] = c*v[a] - s*v[b], s*v[a] + c*v[b]
        new = tuple(p[i] + weight * (v[i] + pivot[i] + offset[i] - p[i]) for i in range(3))
        if not all(-8192 <= x <= 8192 for x in new):
            raise ValueError("Fitting outside the 8192 m coordinate limit")
        result[p] = new
    if not selected:
        raise ValueError("No vertices selected")
    return result


def revise(parts, changes):
    if not isinstance(changes, list):
        raise ValueError("Supply a list of adjustments")
    for edit in changes:
        if not isinstance(edit, dict) or not isinstance(edit.get("shape"), str) or edit["shape"] not in parts:
            raise ValueError("Select an existing part by shape")
        shape = edit["shape"]
        part = parts[shape]
        options = {k: v for k, v in edit.items() if k != "shape"}
        try:
            mapping = deform(part.vertices(), **options)
        except (ValueError, TypeError) as error:
            raise ValueError(f"{shape} · {error}") from error
        part.map_points(mapping.__getitem__)
    # A halfway decimal must round the same way in the OBJ and float32 GLB.
    for part in parts.values():
        part.map_points(grid)
