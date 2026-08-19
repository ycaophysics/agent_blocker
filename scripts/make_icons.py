"""Generate simple gate-style app icons without third-party deps."""

from __future__ import annotations

import struct
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1] / "desktop" / "src-tauri" / "icons"


def png(width: int, height: int) -> bytes:
    def pixel(x: int, y: int) -> tuple[int, int, int, int]:
        # Near-black field, a single crimson bar — a closed gate.
        if height * 0.42 < y < height * 0.58:
            return (138, 45, 34, 255)
        if x < width * 0.08 or x > width * 0.92:
            return (42, 16, 14, 255)
        return (16, 14, 12, 255)

    raw = b""
    for y in range(height):
        raw += b"\x00"
        for x in range(width):
            raw += bytes(pixel(x, y))
    compressed = zlib.compress(raw, 9)

    def chunk(tag: bytes, data: bytes) -> bytes:
        return (
            struct.pack(">I", len(data))
            + tag
            + data
            + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
        )

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", compressed) + chunk(b"IEND", b"")


def ico(images: list[tuple[int, bytes]]) -> bytes:
    directory = struct.pack("<HHH", 0, 1, len(images))
    offset = 6 + 16 * len(images)
    entries = b""
    blobs = b""
    for size, data in images:
        entries += struct.pack(
            "<BBBBHHII",
            size if size < 256 else 0,
            size if size < 256 else 0,
            0,
            0,
            1,
            32,
            len(data),
            offset,
        )
        blobs += data
        offset += len(data)
    return directory + entries + blobs


def icns(png_256: bytes) -> bytes:
    # 'ic09' is a 256x256 PNG-compressed icon.
    payload = b"ic09" + struct.pack(">I", len(png_256) + 8) + png_256
    return b"icns" + struct.pack(">I", len(payload) + 8) + payload


def main() -> None:
    ROOT.mkdir(parents=True, exist_ok=True)
    p32 = png(32, 32)
    p128 = png(128, 128)
    p256 = png(256, 256)
    (ROOT / "32x32.png").write_bytes(p32)
    (ROOT / "128x128.png").write_bytes(p128)
    (ROOT / "128x128@2x.png").write_bytes(p256)
    (ROOT / "icon.ico").write_bytes(ico([(32, p32), (128, p128), (256, p256)]))
    (ROOT / "icon.icns").write_bytes(icns(p256))
    print(f"Wrote icons in {ROOT}")


if __name__ == "__main__":
    main()
