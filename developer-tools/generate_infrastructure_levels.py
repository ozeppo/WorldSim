#!/usr/bin/env python3
"""
Generate simple placeholder PNGs for infrastructure levels.

The script intentionally uses only the Python standard library, so it can run on
a fresh checkout without Pillow. Output defaults to assets/generated_infrastructure.
"""

from __future__ import annotations

import argparse
import os
import struct
import zlib


SIZE = 32
TYPES = {
    "house": ((120, 70, 40), (224, 164, 86)),
    "farm": ((82, 112, 38), (154, 204, 82)),
    "paddock": ((98, 74, 42), (190, 136, 72)),
    "mine": ((70, 68, 66), (170, 162, 145)),
    "warehouse": ((96, 66, 42), (218, 156, 72)),
    "shrine": ((82, 82, 122), (178, 184, 244)),
    "port": ((86, 62, 38), (204, 166, 88)),
}


def chunk(kind: bytes, data: bytes) -> bytes:
    return (
        struct.pack(">I", len(data))
        + kind
        + data
        + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)
    )


def write_png(path: str, pixels: list[list[tuple[int, int, int, int]]]) -> None:
    raw = bytearray()
    for row in pixels:
        raw.append(0)
        for r, g, b, a in row:
            raw.extend((r, g, b, a))
    data = b"".join(
        [
            b"\x89PNG\r\n\x1a\n",
            chunk(b"IHDR", struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0)),
            chunk(b"IDAT", zlib.compress(bytes(raw), 9)),
            chunk(b"IEND", b""),
        ]
    )
    with open(path, "wb") as handle:
        handle.write(data)


def lerp(a: int, b: int, t: float) -> int:
    return int(a + (b - a) * t)


def blend(a: tuple[int, int, int], b: tuple[int, int, int], t: float) -> tuple[int, int, int]:
    return tuple(lerp(a[i], b[i], t) for i in range(3))


def rect(pixels: list[list[tuple[int, int, int, int]]], x: int, y: int, w: int, h: int, color: tuple[int, int, int, int]) -> None:
    for yy in range(max(0, y), min(SIZE, y + h)):
        for xx in range(max(0, x), min(SIZE, x + w)):
            pixels[yy][xx] = color


def outline(pixels: list[list[tuple[int, int, int, int]]], x: int, y: int, w: int, h: int, color: tuple[int, int, int, int]) -> None:
    rect(pixels, x, y, w, 1, color)
    rect(pixels, x, y + h - 1, w, 1, color)
    rect(pixels, x, y, 1, h, color)
    rect(pixels, x + w - 1, y, 1, h, color)


def draw_type(kind: str, level: int) -> list[list[tuple[int, int, int, int]]]:
    base, accent = TYPES[kind]
    bg = (0, 0, 0, 0)
    pixels = [[bg for _ in range(SIZE)] for _ in range(SIZE)]
    wall = (*blend(base, accent, 0.18 * level), 255)
    roof = (*blend(base, accent, 0.34 + 0.14 * level), 255)
    trim = (*blend((45, 35, 28), accent, 0.18 * level), 255)
    metal = (176 + level * 18, 164 + level * 12, 124, 255)

    if kind in {"warehouse", "shrine"}:
        rect(pixels, 5, 13, 22, 15, wall)
        rect(pixels, 3, 20, 26, 8, trim)
        for i in range(level):
            rect(pixels, 8 + i * 7, 15, 3, 12, metal)
    elif kind == "mine":
        rect(pixels, 7, 15, 18, 12, wall)
        rect(pixels, 5, 21, 22, 6, trim)
        for i in range(level):
            rect(pixels, 11 + i * 5, 10, 3, 6, metal)
    elif kind == "farm":
        rect(pixels, 5, 7, 22, 20, wall)
        for i in range(3 + level):
            rect(pixels, 7 + i * 4, 8, 1, 18, trim)
    elif kind == "paddock":
        rect(pixels, 5, 9, 22, 18, (*blend(base, accent, 0.08), 255))
        for i in range(level + 2):
            rect(pixels, 6 + i * 6, 10, 2, 16, trim)
    elif kind == "port":
        rect(pixels, 5, 17, 22, 7, wall)
        rect(pixels, 8, 9, 12 + level * 2, 5, roof)
        rect(pixels, 15, 8, 2, 19, trim)
    else:
        rect(pixels, 8, 13, 16, 14, wall)
        for yy in range(7, 15):
            inset = abs(yy - 14)
            rect(pixels, 8 + inset, yy, 16 - inset * 2, 1, roof)
        rect(pixels, 14, 19, 4, 8, trim)

    if level >= 2:
        outline(pixels, 4, 6, 24, 23, metal)
    if level >= 3:
        rect(pixels, 4, 27, 24, 2, metal)
        rect(pixels, 27, 8, 2, 20, metal)
    return pixels


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", default="assets/generated_infrastructure")
    args = parser.parse_args()
    os.makedirs(args.out, exist_ok=True)
    for kind in TYPES:
        for level in range(1, 4):
            path = os.path.join(args.out, f"{kind}_level_{level}.png")
            write_png(path, draw_type(kind, level))
            print(path)


if __name__ == "__main__":
    main()
