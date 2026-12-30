"""Filter linear color and relief independently before packing Metal mip chains."""
import numpy as np

import astc


def chain(plane, diffuse):
    while True:
        packed = plane.copy()
        if diffuse:
            packed[..., :3] **= (1. / 2.2)
        yield np.rint(packed.clip(0., 1.) * 255).astype(np.uint8)
        if len(plane) == 1:
            break
        tiles = plane.reshape(len(plane)//2, 2, len(plane)//2, 2, 4)
        plane = tiles.mean(axis=(1,3))
        if not diffuse:
            # Convert disappearing slope energy to microfacet roughness.
            variance = tiles[..., :2].var(axis=(1, 3)).sum(axis=-1)
            plane[..., 2] = np.sqrt(plane[..., 2]**2 + 2. * variance).clip(0., 1.)


def append(encoder, work, plane, diffuse, limit, blocks, fallback):
    for pixels in chain(plane, diffuse):
        size = len(pixels)
        rgba = pixels.tobytes()
        blocks.extend(astc.encode(encoder, work, rgba, size, size))
        if size <= limit:
            fallback.extend(rgba)
