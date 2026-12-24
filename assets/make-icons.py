#!/usr/bin/env python3
"""Re-creates every icon file from assets/Boni-icon-centered.svg (needs rsvg-convert from librsvg).

Writes: icons/boni-<size>.png (Linux hicolor sizes), icons/boni.svg (scalable), boni.ico (Windows) and boni.icns (macOS).
The program draws the same logo itself (src/widgets/logo_raster.rs, which also makes the icon inside Windows .exe files);
`cargo test` checks that both agree.
"""
import os, struct, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
SVG = os.path.join(HERE, "Boni-icon-centered.svg")

def png(size):
    return subprocess.run(["rsvg-convert", "-w", str(size), "-h", str(size), SVG], check=True, capture_output=True).stdout

os.makedirs(os.path.join(HERE, "icons"), exist_ok=True)
cache = {}
def get(size):
    if size not in cache: cache[size] = png(size)
    return cache[size]

# Linux: PNGs for the hicolor theme, and the scalable original
for s in (16, 24, 32, 48, 64, 128, 256, 512, 1024):
    open(os.path.join(HERE, "icons", f"boni-{s}.png"), "wb").write(get(s))
open(os.path.join(HERE, "icons", "boni.svg"), "wb").write(open(SVG, "rb").read())

# Windows: .ico with PNG-compressed pictures (Vista and newer)
sizes = (16, 24, 32, 48, 64, 128, 256)
head = struct.pack("<HHH", 0, 1, len(sizes))
offset = 6 + 16 * len(sizes)
entries, blobs = b"", b""
for s in sizes:
    data = get(s)
    entries += struct.pack("<BBBBHHII", s % 256, s % 256, 0, 0, 1, 32, len(data), offset)
    blobs += data
    offset += len(data)
open(os.path.join(HERE, "boni.ico"), "wb").write(head + entries + blobs)

# macOS: .icns with PNG data (icp4..ic14 cover 16 to 1024 px, 1x and 2x)
types = [(b"icp4", 16), (b"icp5", 32), (b"icp6", 64), (b"ic07", 128), (b"ic08", 256), (b"ic09", 512), (b"ic10", 1024),
         (b"ic11", 32), (b"ic12", 64), (b"ic13", 256), (b"ic14", 512)]
body = b"".join(t + struct.pack(">I", 8 + len(get(s))) + get(s) for t, s in types)
open(os.path.join(HERE, "boni.icns"), "wb").write(b"icns" + struct.pack(">I", 8 + len(body)) + body)
print("icons written")
