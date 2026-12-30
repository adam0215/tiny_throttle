"""Build the same local polygons as the Blender workbenches, from dimensions alone."""
from runpy import run_path

from catalog import ART
from forms import Form
from tessellate import component
from workbenches import TABLES


def forms(stem):
    if stem not in TABLES:
        raise ValueError(f"Unknown workbench {stem}")
    if stem == "bale":
        from baler import bale
        mesh = Form("Bale")
        bale(mesh)
        return [mesh]
    if stem == "home/books":
        from home.bindery import BOOKS, binding
        shelf = []
        overprints = {}
        for i, book in enumerate(BOOKS):
            mesh = Form(book.name)
            binding(mesh, book, i, overprints)
            mesh.scale(.001)
            shelf.append(mesh)
        return shelf

    # Load the recipe directly. Importing the coast and yard packages
    # would open the very OBJ files we are about to regenerate.
    files = {"coast/fittings": "coast/blender", "yard/fittings": "yard/blender"}
    recipe = run_path(str(ART / (files.get(stem, stem) + ".py")))
    parts = []
    for sculpt in recipe["PARTS"]:
        mesh = Form(sculpt.__name__)
        sculpt(mesh)
        if stem == "home/appliances":
            mesh.scale(.001)
        parts.append(mesh)
    return parts


def components(stem):
    result = {}
    for mesh in forms(stem):
        if mesh.name in result:
            raise ValueError(f"Duplicate fitting {mesh.name}")
        result[mesh.name] = component(mesh)
    return result
