"""Resolve model IDs in game order and build one GLB without touching local exports."""
import hashlib
from pathlib import Path
import re
import subprocess
import sys
import tempfile

import glb

ART = Path(__file__).resolve().parent
ROOT = ART.parent
SCANS = ROOT / "src/world/scans"
HORIZONS = {"bale", "knap", "tina", "krans"}


def names():
    source = (ROOT / "src/world/mesh/asset.rs").read_text()
    catalog = source.split("catalog! {", 1)[1].split("}", 1)[0]
    ids = re.findall(r'"([a-z0-9_]+)"\s*;', catalog)
    if not ids or len(set(ids)) != len(ids):
        raise ValueError("Missing or repeated model IDs")
    return ids


def distance_stamp(ids):
    sources = [ART / f"{name}.fmp" for name in ids]
    # The silhouette can change independently of the nearby model.
    sources.extend([ART / "bale.py", ART / "coast/__init__.py", ART / "coast/fittings.obj"])
    outputs = [SCANS / f"distance.{ext}" for ext in ("bin", "blocks", "rgba")]
    hashes = [hashlib.sha256(path.read_bytes()).hexdigest() for path in sources + outputs]
    return hashlib.sha256("".join(hashes).encode()).hexdigest() + "\n"


def generator(name):
    if name in {"bryggare", "vattenkokare", "gryta", "redskap", "kvarnar", "brador",
                "basilika", "fika", "servering", "dressing", "handduk", "kopp",
                "ljusstakar", "diskmedel"}:
        return ("kitchenware.py", name)
    if name in {"syren", "pelargon", "applen", "citroner"}:
        return ("blomster.py", name)
    if name in {"pinnstol", "pall", "pendel", "spiskapa", "skalkopp", "blandare",
                "lopare", "gardin", "blomstervas", "ugn", "krus", "herbarium"}:
        return ("koket.py", name)
    if name in {"sash", "veranda", "verge"}:
        return ("carpentry.py", name)
    if name in {"cupola", "haylift"}:
        return ("barn.py", name)
    if name in {"port", "vindskiva"}:
        return ("shed.py",)
    if name == "snipa":
        return ("fishing.py",)
    if (ART / f"{name}.py").is_file():
        return (f"{name}.py",)
    return ("skaret.py", name)


def build(name, horizon=False):
    if name not in names():
        raise ValueError(f"Unknown model {name!r}")
    if horizon and name not in HORIZONS:
        raise ValueError(f"{name} uses an automatic horizon")
    script, *args = generator(name)
    # Some original generators write several models in a single invocation.
    with tempfile.TemporaryDirectory() as work:
        output = Path(work) / "target" / f"{name}.glb"
        output.parent.mkdir()
        if horizon:
            args.extend([output, "--horizon"])
        subprocess.run([sys.executable, "-B", ART / script, *args],
                       cwd=work, stdout=subprocess.DEVNULL, check=True)
        return output.read_bytes()


def summary(data):
    doc, _ = glb.decode(data)
    accessors = doc["accessors"]
    primitives = [p for mesh in doc["meshes"] for p in mesh["primitives"] if "material" in p]
    positions = [accessors[p["attributes"]["POSITION"]] for p in primitives]
    lo = [min(values) for values in zip(*(p["min"] for p in positions))]
    hi = [max(values) for values in zip(*(p["max"] for p in positions))]
    # glTF uses Y up. Recover the footprint centre and the lowest point in game axes.
    base = [(lo[0] + hi[0]) / 2, -(lo[2] + hi[2]) / 2, lo[1]]
    triangles = sum(accessors[p["indices"]]["count"] // 3 for p in primitives)
    return f"{triangles} source triangles · base offset {[round(n, 6) for n in base]} m"
