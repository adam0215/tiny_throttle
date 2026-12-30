"""Source geometry contracts independent of the current OBJ triangulation."""
from collections import Counter
import unittest

from blender_forms import plate
from catalog import ART
from fittings import TABLES, wavefront
from forms import Form
from recipes import forms
from sheet import sheet
from tessellate import component, normal


class FormTests(unittest.TestCase):
    def test_generate_every_fitting_from_dimensions(self):
        parts = polygons = triangles = 0
        for stem, table in TABLES.items():
            with self.subTest(stem=stem):
                models = forms(stem)
                built = {m.name: component(m) for m in models}
                parts += len(models)
                polygons += sum(len(m.faces) for m in models)
                triangles += sum(len(part.faces) for part in built.values())
                self.assertEqual(wavefront(table.site, built), (ART / f"{stem}.obj").read_bytes())
        self.assertEqual((parts, polygons, triangles), (67, 33429, 68459))

    def test_lettering_plates_reset_between_runs(self):
        def shelf():
            return [list(m.polygons()) for m in forms("home/books")]
        self.assertEqual(shelf(), shelf())

    def test_recess_keeps_its_area(self):
        mesh = Form("recess")
        plate(mesh, [(0, 0), (3, 0), (3, 3), (2, 3), (2, 1), (1, 1), (1, 3), (0, 3)], 0, .2)
        part = component(mesh)
        self.assertEqual(len(part.faces), 28)
        top = [normal(*tri)[2]/2 for _, tri in part.faces if all(p[2] == .2 for p in tri)]
        self.assertTrue(all(area > 0 for area in top))
        self.assertEqual(sum(top), 7.)

    def test_fold_offsets_the_shared_corner_perpendicular_to_both_faces(self):
        mesh = Form("crease")
        sheet(mesh, [[(-1, y, 0), (0, y, 0), (0, y, 1)] for y in (0, 1)], .1, [1, 0])
        self.assertEqual(len(mesh.faces), 10)
        self.assertEqual(sum(slot for slot, _ in mesh.polygons()), 5)
        ridge = [p for _, poly in mesh.polygons() for p in poly if p[1] == 0 and p[0] > 0 and p[2] < 0]
        self.assertEqual(len(ridge), 4)
        self.assertAlmostEqual(ridge[0][0], .1)
        self.assertAlmostEqual(ridge[0][2], -.1)

    def test_latch_has_a_closed_bevel_and_a_bare_heel(self):
        latch = next(mesh for mesh in forms("yard/fittings") if mesh.name == "latch")
        edges = Counter()
        for slot, path in latch.polygons():
            self.assertEqual(slot, int(all(p[0] > .09 for p in path)))
            edges.update(zip(path, path[1:] + path[:1]))
        for a, b in edges:
            self.assertNotEqual(a, b)
            self.assertEqual(edges[b, a], 1)


if __name__ == "__main__":
    unittest.main()
