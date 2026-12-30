"""Local polygons shared with the Blender recipes, with float32 vertex storage."""
from ctypes import c_float
from dataclasses import dataclass
from math import sqrt


def single(x):
    return c_float(x).value


class Vector:
    """Round each arithmetic operation as in Blender's modelling tools."""

    def __init__(self, values):
        self.values = list(map(single, values))

    def __iter__(self):
        return iter(self.values)

    @property
    def x(self):
        return self.values[0]

    @x.setter
    def x(self, value):
        self.values[0] = single(value)

    @property
    def y(self):
        return self.values[1]

    def __add__(self, other):
        return Vector(a+b for a, b in zip(self, other))

    def __sub__(self, other):
        return Vector(a-b for a, b in zip(self, other))

    def __mul__(self, factor):
        k = single(factor)
        return Vector(x*k for x in self)

    def normalized(self):
        square = 0.
        for x in self:
            square = single(square + single(x*x))
        return self * (1. / single(sqrt(square)))

    def cross(self, other):
        a, b, c = self
        x, y, z = other
        return Vector((single(b*z) - single(c*y), single(c*x) - single(a*z), single(a*y) - single(b*x)))

    def orthogonal(self):
        # The dominant component fixes the phase of a wheel's first spoke.
        x, y, z = map(abs, self)
        axis = 0 if x > y and x > z else 1 if y > z else 2
        v = self.values
        result = [v[axis]] * 3
        result[axis] = -v[(axis+1) % 3] - v[(axis+2) % 3]
        return Vector(result)

    def lerp(self, other, t):
        return self * (1 - single(t)) + other * t


@dataclass(eq=False)
class Vertex:
    co: Vector


@dataclass
class Polygon:
    verts: tuple
    material_index: int = 0


class Vertices(list):
    def new(self, point):
        v = Vertex(Vector(point))
        self.append(v)
        return v


class Faces(list):
    def new(self, vertices):
        poly = Polygon(tuple(vertices))
        self.append(poly)
        return poly


class Form:
    def __init__(self, name):
        self.name = name
        self.faces = Faces()
        self.verts = Vertices()

    def scale(self, factor):
        for vertex in self.verts:
            vertex.co *= factor

    def polygons(self):
        for face in self.faces:
            yield face.material_index, tuple(tuple(v.co) for v in face.verts)

    def datums(self):
        used = {vertex for face in self.faces for vertex in face.verts}
        return [tuple(v.co) for v in self.verts if v not in used]
