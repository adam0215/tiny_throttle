"""Contracts shared by the standalone model, assembly and workbench tools."""
import math
import unittest

import catalog
import glb
from inspection import assembly, placement


class AssemblyTests(unittest.TestCase):
    def test_game_axes_use_one_change_of_basis(self):
        matrix = placement((4, 12, 15), ((0, 1, 0), (-1, 0, 0), (0, 0, 1)))
        self.assertEqual(matrix, [0, 0, -1, 0, 0, 1, 0, 0, 1, 0, 0, 0, 4, 15, -12, 1])

    def test_books_keep_lens_lights_and_separate_contacts(self):
        data = assembly("books")
        doc, _ = glb.decode(data)
        view, contacts = doc["scenes"]
        self.assertEqual((view["name"], contacts["name"]), ("Inspection", "Contacts"))
        self.assertAlmostEqual(doc["cameras"][0]["perspective"]["yfov"], 2 * math.atan(.225))
        self.assertEqual(len(doc["extensions"]["KHR_lights_punctual"]["lights"]), 8)
        nodes = doc["nodes"]
        group = nodes[contacts["nodes"][0]]
        self.assertEqual(group["matrix"], nodes[view["nodes"][0]]["matrix"])
        self.assertEqual(len(group["children"]), 11)
        for i in view["nodes"]:
            self.assertFalse(nodes[i]["name"].startswith("COLLIDER_"))
        for i in group["children"]:
            self.assertTrue(nodes[i]["name"].startswith("COLLIDER_"))

    def test_model_summary_excludes_contact_prototypes(self):
        report = catalog.summary(catalog.build("tractor"))
        self.assertTrue(report.startswith("35378 source triangles"))

    def test_a_hand_built_profile_must_exist(self):
        with self.assertRaisesRegex(ValueError, "automatic horizon"):
            catalog.build("tractor", horizon=True)


if __name__ == "__main__":
    unittest.main()
