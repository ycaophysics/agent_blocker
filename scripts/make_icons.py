"""Generate the app icons: a padlock whose keyhole is a terminal prompt.

Stdlib only (no Pillow/cairo on purpose — the repo has no image deps). Shapes
are signed distance fields, so every size is rendered at its native resolution
instead of being downsampled, which keeps 16px and 32px crisp.

    python3 scripts/make_icons.py            # default variant
    python3 scripts/make_icons.py --variant cream --list

Colors come straight from the app's own palette in desktop/src/index.css, so
the icon and the UI cannot drift apart.
"""

from __future__ import annotations

import argparse
import math
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1] / "desktop" / "src-tauri" / "icons"


# --------------------------------------------------------------------------- color
def oklch(L: float, C: float, H: float) -> tuple[int, int, int, float]:
    """oklch() as written in index.css -> 8-bit sRGB."""
    h = math.radians(H)
    a, b = C * math.cos(h), C * math.sin(h)
    l_, m_, s_ = (
        L + 0.3963377774 * a + 0.2158037573 * b,
        L - 0.1055613458 * a - 0.0638541728 * b,
        L - 0.0894841775 * a - 1.2914855480 * b,
    )
    l, m, s = l_**3, m_**3, s_**3
    lin = (
        4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
    )
    out = []
    for c in lin:
        c = max(0.0, min(1.0, c))
        c = 12.92 * c if c <= 0.0031308 else 1.055 * (c ** (1 / 2.4)) - 0.055
        out.append(int(round(max(0.0, min(1.0, c)) * 255)))
    return (out[0], out[1], out[2], 1.0)


BG = oklch(0.16, 0.012, 72)       # --background
CREAM = oklch(0.93, 0.014, 82)    # --foreground / --primary
CRIMSON = oklch(0.63, 0.15, 28)   # --destructive


# ----------------------------------------------------------------------- geometry
def sd_round_box(x, y, cx, cy, hw, hh, r):
    dx, dy = abs(x - cx) - (hw - r), abs(y - cy) - (hh - r)
    return math.hypot(max(dx, 0.0), max(dy, 0.0)) + min(max(dx, dy), 0.0) - r


def sd_capsule(x, y, x1, y1, x2, y2, r):
    px, py, bx, by = x - x1, y - y1, x2 - x1, y2 - y1
    denom = bx * bx + by * by
    h = 0.0 if denom == 0 else max(0.0, min(1.0, (px * bx + py * by) / denom))
    return math.hypot(px - bx * h, py - by * h) - r


def sd_circle(x, y, cx, cy, r):
    return math.hypot(x - cx, y - cy) - r


def sd_ring(x, y, cx, cy, r, half_thick):
    return abs(math.hypot(x - cx, y - cy) - r) - half_thick


def union(*d):
    return min(d)


def intersect(*d):
    return max(d)


# macOS app icons fill ~80% of the canvas with a continuous-corner square; the
# same tile is reused on Windows so the two platforms look like one product.
TILE_HW = 0.404
TILE_R = 0.180


def layers(variant: str, size: int):
    """Back-to-front (sdf, rgba) layers, in canvas fractions."""
    # Optical correction: hairlines disappear below ~48px, so the prompt and the
    # shackle get slightly heavier as the icon gets smaller.
    small = max(0.0, min(1.0, (48 - size) / 32))
    chev_r = 0.030 + 0.012 * small
    shackle_t = 0.044 + 0.008 * small

    tile = lambda x, y: sd_round_box(x, y, 0.5, 0.5, TILE_HW, TILE_HW, TILE_R)

    def shackle(x, y):
        arc = intersect(sd_ring(x, y, 0.5, 0.435, 0.150, shackle_t), y - 0.435)
        return union(
            arc,
            sd_circle(x, y, 0.350, 0.435, shackle_t),
            sd_circle(x, y, 0.650, 0.435, shackle_t),
        )

    body = lambda x, y: sd_round_box(x, y, 0.5, 0.632, 0.232, 0.170, 0.060)

    def prompt(x, y):
        return union(
            sd_capsule(x, y, 0.442, 0.568, 0.545, 0.636, chev_r),
            sd_capsule(x, y, 0.545, 0.636, 0.442, 0.704, chev_r),
        )

    if variant == "cream":      # monochrome: dark prompt knocked out of the body
        return [(tile, BG), (shackle, CREAM), (body, CREAM), (prompt, BG)]
    if variant == "shackle":    # crimson shackle reads as "locked"
        return [(tile, BG), (shackle, CRIMSON), (body, CREAM), (prompt, BG)]
    if variant == "body":       # crimson body, loudest in a crowded dock
        return [(tile, BG), (shackle, CREAM), (body, CRIMSON), (prompt, BG)]
    if variant == "prompt":     # cream lock, crimson prompt (default)
        return [(tile, BG), (shackle, CREAM), (body, CREAM), (prompt, CRIMSON)]
    raise SystemExit(f"unknown variant {variant!r}")


VARIANTS = ("prompt", "cream", "shackle", "body")


# ------------------------------------------------------------------------ raster
def render(size: int, variant: str, supersample: int = 3) -> bytes:
    aa = 1.0 / size
    stack = layers(variant, size)
    n = supersample
    rows = []
    for j in range(size):
        row = bytearray()
        for i in range(size):
            R = G = B = A = 0.0
            for sy in range(n):
                for sx in range(n):
                    x = (i + (sx + 0.5) / n) / size
                    y = (j + (sy + 0.5) / n) / size
                    r = g = b = a = 0.0
                    for sdf, col in stack:
                        d = sdf(x, y)
                        cov = 0.0 if d > aa else 1.0 if d < -aa else 0.5 - d / (2 * aa)
                        if cov <= 0.0:
                            continue
                        r = col[0] / 255 * cov + r * (1 - cov)
                        g = col[1] / 255 * cov + g * (1 - cov)
                        b = col[2] / 255 * cov + b * (1 - cov)
                        a = cov + a * (1 - cov)
                    R += r
                    G += g
                    B += b
                    A += a
            k = n * n
            R, G, B, A = R / k, G / k, B / k, A / k
            if A > 0:
                row += bytes(
                    (
                        int(round(R / A * 255)),
                        int(round(G / A * 255)),
                        int(round(B / A * 255)),
                        int(round(A * 255)),
                    )
                )
            else:
                row += b"\x00\x00\x00\x00"
        rows.append(bytes(row))
    return encode_png(size, size, rows)


def encode_png(w: int, h: int, rows: list[bytes]) -> bytes:
    raw = b"".join(b"\x00" + r for r in rows)

    def chunk(tag: bytes, data: bytes) -> bytes:
        return (
            struct.pack(">I", len(data))
            + tag
            + data
            + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
        )

    ihdr = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def encode_ico(images: list[tuple[int, bytes]]) -> bytes:
    header = struct.pack("<HHH", 0, 1, len(images))
    offset = 6 + 16 * len(images)
    entries, blobs = b"", b""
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
    return header + entries + blobs


def write_icns(dest: Path, png_for) -> None:
    """Real multi-resolution .icns via iconutil, with a single-size fallback."""
    iconset_sizes = [
        ("icon_16x16.png", 16),
        ("icon_16x16@2x.png", 32),
        ("icon_32x32.png", 32),
        ("icon_32x32@2x.png", 64),
        ("icon_128x128.png", 128),
        ("icon_128x128@2x.png", 256),
        ("icon_256x256.png", 256),
        ("icon_256x256@2x.png", 512),
        ("icon_512x512.png", 512),
        ("icon_512x512@2x.png", 1024),
    ]
    with tempfile.TemporaryDirectory() as tmp:
        iconset = Path(tmp) / "icon.iconset"
        iconset.mkdir()
        for name, size in iconset_sizes:
            (iconset / name).write_bytes(png_for(size))
        try:
            subprocess.run(
                ["iconutil", "-c", "icns", str(iconset), "-o", str(dest)],
                check=True,
                capture_output=True,
            )
            return
        except (FileNotFoundError, subprocess.CalledProcessError) as err:
            print(f"  iconutil unavailable ({err}); writing single-size icns", file=sys.stderr)
    payload = b"ic09" + struct.pack(">I", len(png_for(256)) + 8) + png_for(256)
    dest.write_bytes(b"icns" + struct.pack(">I", len(payload) + 8) + payload)


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--variant", default="prompt", choices=VARIANTS)
    ap.add_argument("--out", type=Path, default=ROOT)
    args = ap.parse_args()

    out = args.out
    out.mkdir(parents=True, exist_ok=True)
    cache: dict[int, bytes] = {}

    def png_for(size: int) -> bytes:
        if size not in cache:
            cache[size] = render(size, args.variant)
        return cache[size]

    print(f"variant: {args.variant}")
    for name, size in [
        ("32x32.png", 32),
        ("128x128.png", 128),
        ("128x128@2x.png", 256),
        ("icon.png", 1024),
        ("Square30x30Logo.png", 30),
        ("Square44x44Logo.png", 44),
        ("Square71x71Logo.png", 71),
        ("Square89x89Logo.png", 89),
        ("Square107x107Logo.png", 107),
        ("Square142x142Logo.png", 142),
        ("Square150x150Logo.png", 150),
        ("Square284x284Logo.png", 284),
        ("Square310x310Logo.png", 310),
        ("StoreLogo.png", 50),
    ]:
        (out / name).write_bytes(png_for(size))
        print(f"  {name}")

    (out / "icon.ico").write_bytes(
        encode_ico([(s, png_for(s)) for s in (16, 32, 48, 64, 128, 256)])
    )
    print("  icon.ico")
    write_icns(out / "icon.icns", png_for)
    print("  icon.icns")
    print(f"Wrote icons in {out}")


if __name__ == "__main__":
    main()
