"""Publish complete assets and check offline bakes without touching the originals."""
from pathlib import Path
import tempfile


def publish(path, data, verify=False):
    path = Path(path)
    if path.is_file() and path.stat().st_size == len(data) and path.read_bytes() == data:
        return
    if verify:
        raise ValueError(f"{path} differs from the offline bake")

    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=path.parent) as scratch:
        staged = Path(scratch) / path.name
        staged.write_bytes(data)
        staged.replace(path)
