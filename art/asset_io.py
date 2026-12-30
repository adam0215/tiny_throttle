"""Publish complete assets and check offline bakes without touching the originals."""
import hashlib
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


def cache_key(*inputs):
    digest = hashlib.sha256()
    for data in inputs:
        digest.update(len(data).to_bytes(8, "little"))
        digest.update(data)
    return digest.hexdigest()


def cache_read(path, size):
    try:
        with path.with_name(path.name + ".sha256").open("rb") as file:
            checksum = file.read(65)
        if len(checksum) != 64:
            return None
        with path.open("rb") as file:
            data = file.read(size + 1)
    except OSError:
        return None
    if len(data) == size and hashlib.sha256(data).hexdigest().encode() == checksum:
        return data
    return None


def cache_write(path, data):
    publish(path, data)
    publish(path.with_name(path.name + ".sha256"), hashlib.sha256(data).hexdigest().encode())
