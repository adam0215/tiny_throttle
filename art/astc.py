"""Linear RGBA8 in KTX 1 and headerless ASTC blocks for the scenery tools."""
import struct
import subprocess

KTX = struct.Struct("<12s14I")
MAGIC = b"\xabKTX 11\xbb\r\n\x1a\n"


def identify(exe):
    version = subprocess.check_output([exe, "-version"], text=True).strip()
    if not version:
        raise ValueError(f"No encoder version from {exe}")
    return version.splitlines()[0]


def texture(rgba, width, height):
    if width <= 0 or height <= 0 or len(rgba) != 4 * width * height:
        raise ValueError(f"Expected {width}×{height} RGBA8 pixels")
    return KTX.pack(MAGIC, 0x04030201, 0x1401, 1, 0x1908, 0x8058, 0x1908,
                    width, height, 0, 0, 1, 1, 0, len(rgba)) + rgba


def payload(data, width, height, tile):
    header = (struct.pack("<IBBB", 0x5ca1ab13, tile, tile, 1)
              + b"".join(n.to_bytes(3, "little") for n in (width, height, 1)))
    size = ((width + tile - 1) // tile) * ((height + tile - 1) // tile) * 16
    if len(data) != 16 + size or not data.startswith(header):
        raise ValueError(f"Invalid ASTC for {width}×{height} pixels in {tile}×{tile} blocks")
    return data[16:]


def decoded(data, size):
    if len(data) < KTX.size or size <= 0:
        raise ValueError("Missing KTX header or dimensions")
    fields = KTX.unpack_from(data)
    if (fields[:4] != (MAGIC, 0x04030201, 0x1401, 1)
            or fields[7:14] != (size, size, 0, 0, 1, 1, 0)):
        raise ValueError(f"Unexpected decoded KTX layout at {size}×{size}")

    channels = {0x1903: 1, 0x8227: 2, 0x1907: 3, 0x1908: 4}.get(fields[4])
    if not channels:
        raise ValueError("Unknown KTX channel layout")
    length = fields[-1]
    stride, remainder = divmod(length, size)
    if (KTX.size + length > len(data) or remainder
            or not size * channels <= stride <= size * channels + 3):
        raise ValueError("Invalid KTX row pitch")
    if stride == size * 4 and channels == 4:
        return data[KTX.size:KTX.size + length]

    # The encoder may collapse opaque or grayscale mip tails. Skip row padding.
    out = bytearray()
    for y in range(size):
        row = KTX.size + y * stride
        for offset in range(row, row + size * channels, channels):
            pixel = data[offset:offset + channels]
            out.extend(pixel[:1] * 3 if channels < 3 else pixel[:3])
            out.append(pixel[-1] if channels in (2, 4) else 255)
    return out


def encode(exe, work, rgba, width, height, *, audit=False):
    source, result = work / "source.ktx", work / "layer.astc"
    tile, preset, jobs = (4, "-thorough", "1") if audit else (8, "-medium", "2")
    source.write_bytes(texture(rgba, width, height))
    result.unlink(missing_ok=True)
    subprocess.run([exe, "-cl", source, result, f"{tile}x{tile}", preset,
                    "-j", jobs, "-silent"], check=True)
    return payload(result.read_bytes(), width, height, tile)


def restore(exe, work, size):
    result = work / "decoded.ktx"
    result.unlink(missing_ok=True)
    subprocess.run([exe, "-dl", work / "layer.astc", result, "-j", "1", "-silent"], check=True)
    return decoded(result.read_bytes(), size)
