"""Interchange tests at the 0.1 mm resolution of the scenery sources."""
import unittest

import fittings
import glb
from adjust import deform
from catalog import ART


class FittingTests(unittest.TestCase):
    def test_roundtrip_keeps_the_hidden_pressing_datums(self):
        bench = fittings.build("yard/fittings")
        self.assertEqual(len(bench.parts), 7)
        self.assertEqual(bench.triangles, 1606)
        self.assertEqual(bench.source, (ART / "yard/fittings.obj").read_bytes())
        move = [{"shape": "pressing", "max_m": [1, 1, -.018], "offset_m": [0, 0, -.002]}]
        edited = fittings.build("yard/fittings", incoming=bench.preview, changes=move)
        self.assertIn(b"v 0.4850 0.1005 -0.0210", edited.source)
        self.assertEqual(edited.preview, bench.preview)
        self.assertNotEqual(edited.source, bench.source)

    def test_points_are_local_and_loops_can_rotate(self):
        bench = fittings.build("yard/fittings")
        doc, body = glb.decode(bench.preview)
        doc["nodes"].reverse()
        for node in doc["nodes"]:
            del node["matrix"]
            node["translation"] = [5., 100., 2.]
        for mesh in doc["meshes"]:
            mesh["primitives"].reverse()
        edited = fittings.build("yard/fittings", incoming=glb.encode(doc, body))
        self.assertEqual(bench.source, edited.source)
        doc["materials"][0]["name"] = "Unnumbered"
        with self.assertRaisesRegex(ValueError, "slot"):
            fittings.build("yard/fittings", incoming=glb.encode(doc, body))

    def test_blender_cuts_the_curved_book_cover_before_rounding(self):
        from adjust import grid
        from tessellate import triangles

        stem = "home/books"
        bench = fittings.build(stem, recipe=True)
        cover = next(form for form in bench.forms if form.name == "SALT")
        cuts = []
        for slot, path in cover.polygons():
            first = min(range(len(path)), key=lambda i: grid(path[i]))
            loop = path[first:] + path[:first]
            cuts.extend((slot, tri) for tri in triangles(loop))
        bench.parts["SALT"].faces = cuts

        def reimport():
            binary = fittings.preview(stem, bench.parts)
            return fittings.build(stem, recipe=True, incoming=binary).source

        self.assertEqual(reimport(), bench.source)
        slot, tri = cuts[0]
        cuts[0] = slot, tri[::-1]
        self.assertNotEqual(reimport(), bench.source)

    def test_material_winding_and_repeated_strokes_are_significant(self):
        a, b, c = (0., 0., 0.), (1., 0., 0.), (1., 1., 0.)
        face = (1, (a, b, c))
        reference = fittings.facets([face, face])
        self.assertEqual(reference, fittings.facets([face, (1, (b, c, a))]))
        self.assertNotEqual(reference, fittings.facets([face, (1, (b, a, c))]))
        self.assertNotEqual(reference, fittings.facets([face, (0, (a, b, c))]))
        self.assertNotEqual(reference, fittings.facets([face]))

    def test_an_editor_can_change_topology_and_export_without_indices(self):
        bench = fittings.build("yard/fittings")
        doc, _ = glb.decode(bench.preview)
        flat = glb.Writer("fixture")
        for node in doc["nodes"]:
            positions = [(0., 0., 0.), (1., 0., 0.), (0., 1., 2.)]
            material = flat.append("materials", {"name": "0 Steel"})
            primitive = {"attributes": {"POSITION": flat.accessor(positions)}, "material": material}
            mesh = flat.append("meshes", {"primitives": [primitive]})
            flat.node(name=node["name"], mesh=mesh, translation=[3., 1., 8.])
        edited = fittings.build("yard/fittings", incoming=flat.finish())
        self.assertEqual(edited.triangles, 7)
        self.assertEqual(edited.parts["latch"].faces[0][1][2], (0., -2., 1.))
        self.assertEqual(len(edited.parts["pressing"].loose), 8)

    def test_reject_invalid_adjustments_and_empty_selections(self):
        for edit in [{"shape": "absent"}, {"shape": "latch", "side": 3},
                     {"shape": "latch", "scale": [1, 0, 1]}, {"shape": "latch", "min_m": [9]*3},
                     {"shape": "latch", "offset_m": [float("nan"), 0, 1]}]:
            with self.subTest(edit=edit), self.assertRaises(ValueError):
                fittings.build("yard/fittings", changes=[edit])

    def test_reject_incomplete_or_collapsed_edits(self):
        bench = fittings.build("yard/fittings")
        for field in ("short", "nested", "missing", "stride", "outside"):
            doc, body = glb.decode(bench.preview)
            if field == "short":
                doc["bufferViews"][0]["byteLength"] -= 1
            if field == "nested":
                doc["nodes"][0]["children"] = [1]
            if field == "missing":
                doc["scenes"][0]["nodes"].pop()
            if field == "stride":
                doc["bufferViews"][0]["byteStride"] = 2
            if field == "outside":
                doc["accessors"][0]["bufferView"] = -1
            with self.subTest(field=field), self.assertRaises(ValueError):
                fittings.build("yard/fittings", incoming=glb.encode(doc, body))
        with self.assertRaisesRegex(ValueError, "collapse"):
            fittings.build("yard/fittings", changes=[{"shape": "latch", "scale": [1.e-8]*3}])

    def test_twist_and_taper_fade_outside_the_selection(self):
        points = [(1., 0., 1.), (2., 0., 1.), (3., 0., 1.)]
        args = dict(max_m=[1, 9, 9], feather_m=2, taper_per_m=.5, twist_deg_m=90)
        change = deform(points, **args)
        self.assertAlmostEqual(change[points[0]][0], 0.)
        self.assertAlmostEqual(change[points[0]][1], 1.5)
        self.assertAlmostEqual(change[points[1]][0], 1.)
        self.assertAlmostEqual(change[points[1]][1], 1.5)
        self.assertEqual(change[points[2]], points[2])
        with self.assertRaisesRegex(ValueError, "Taper"):
            deform([(0., 0., -2.)], **args)


if __name__ == "__main__":
    unittest.main()
