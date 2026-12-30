"""Blender 5.3 layout and reference checks without a Blender installation."""
import struct
import unittest

import blend
from blend_file import HEADER, LAYOUT, RECORD, read_layout, rotation
from fittings import build
from inspection import placement
from scenery import X, Y, Z, ZERO, mul


class ProjectTests(unittest.TestCase):
    def test_require_the_exact_workspace(self):
        data = bytearray(LAYOUT.read_bytes())
        blocks = read_layout(data)
        self.assertEqual(len(blocks), 1299)
        self.assertEqual(blocks[-2].data[:4], b"SDNA")
        copy = bytearray(HEADER)
        for block in blocks:
            block.emit(copy)
        self.assertEqual(copy, data)
        data[13] ^= 1
        with self.assertRaisesRegex(ValueError, "workspace"):
            read_layout(data)

    def test_local_quaternions_include_half_turns(self):
        self.assertEqual(rotation((X, Y, Z)), (1., 0., 0., 0.))
        w, _, _, z = rotation((Y, mul(X, -1), Z))
        self.assertAlmostEqual(w, .5**.5)
        self.assertAlmostEqual(z, w)
        for axis in range(3):
            basis = [mul(p, 1 if i == axis else -1) for i, p in enumerate((X, Y, Z))]
            self.assertEqual(rotation(basis)[axis+1], 1.)

    def test_editor_preserves_overlaps_and_isolated_datums(self):
        tri = (ZERO, X, Y)
        mesh = blend.Mesh("test", placement(ZERO), [{}])
        mesh.geometry([(0, tri), (0, tri[::-1])], [ZERO])
        self.assertEqual(mesh.starts, [0, 3, 6])
        self.assertEqual(len(mesh.points), 7)
        self.assertEqual(len(mesh.edges), 6)
        self.assertEqual(len(set(mesh.vertices)), 6)

    def test_workbench_links_survive_and_edits_can_change_topology(self):
        for edit, expected in ((None, 788), ([{"shape": "timber", "scale": [1, 1, 1.05]}], 1606)):
            bench = build("yard/fittings", recipe=True, changes=edit)
            data = blend.workbench("yard/fittings", bench)
            offset = len(HEADER)
            links, objects, meshes, polygons = set(), [], set(), 0
            while offset < len(data):
                code, _, key, size, _ = RECORD.unpack_from(data, offset)
                offset += RECORD.size
                if key and code != b"REND":
                    self.assertNotIn(key, links)
                    links.add(key)
                if code.startswith(b"OB"):
                    objects.append(struct.unpack_from("<Q", data, offset+560)[0])
                if code.startswith(b"ME"):
                    meshes.add(key)
                    polygons += struct.unpack_from("<I", data, offset+440)[0]
                if code == b"DNA1":
                    self.assertEqual(data[offset:offset+4], b"SDNA")
                offset += size
            self.assertEqual(code, b"ENDB")
            self.assertEqual(offset, len(data))
            self.assertEqual(len(objects), 7)
            self.assertEqual(set(objects), meshes)
            self.assertEqual(polygons, expected)


if __name__ == "__main__":
    unittest.main()
