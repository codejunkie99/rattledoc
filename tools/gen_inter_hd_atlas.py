#!/usr/bin/env python3
"""Generates assets/fonts/inter_hd_atlas.bin — a 64px 4-bit antialiased Inter 4.1 + LiberationMono
HD glyph atlas used by rust-engine/src/hd_render.rs for Retina-sharp slide & invoice PNG rendering."""
import struct
from PIL import Image, ImageDraw, ImageFont

FONTS = [
    "/tmp/inter41/extras/ttf/Inter-Regular.ttf",
    "/tmp/inter41/extras/ttf/Inter-SemiBold.ttf",
    "/tmp/inter41/extras/ttf/Inter-Italic.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
]

EM = 64
CANVAS = 128
BASE_X = 24
BASE_Y = 92

def main():
    header = b"RDHD" + struct.pack("<HHH", EM, 4, 95)
    entries = []
    bitmap_blob = bytearray()
    for fpath in FONTS:
        font = ImageFont.truetype(fpath, EM)
        for ci in range(95):
            ch = chr(32 + ci)
            adv_x10 = max(1, min(65535, int(round(font.getlength(ch) * 10.0))))
            if ch == " ":
                entries.append((0, 0, 0, 0, 0, adv_x10))
                continue
            img = Image.new("L", (CANVAS, CANVAS), 0)
            ImageDraw.Draw(img).text((BASE_X, BASE_Y), ch, fill=255, font=font, anchor="ls")
            bbox = img.getbbox()
            if not bbox:
                entries.append((0, 0, 0, 0, 0, adv_x10))
                continue
            x0, y0, x1, y1 = max(0, bbox[0] - 1), max(0, bbox[1] - 1), min(CANVAS, bbox[2] + 1), min(CANVAS, bbox[3] + 1)
            w, h = x1 - x0, y1 - y0
            xo, yo = max(-127, min(127, x0 - BASE_X)), max(-127, min(127, y0 - BASE_Y))
            raw = list(img.crop((x0, y0, x1, y1)).getdata())
            off = len(bitmap_blob)
            packed = bytearray((len(raw) + 1) // 2)
            for pi in range(0, len(raw), 2):
                hi = (raw[pi] * 15 + 127) // 255
                lo = (raw[pi + 1] * 15 + 127) // 255 if pi + 1 < len(raw) else 0
                packed[pi // 2] = (hi << 4) | lo
            bitmap_blob.extend(packed)
            entries.append((off, w, h, xo, yo, adv_x10))
    dir_bytes = b"".join(struct.pack("<IBBbbH", *e) for e in entries)
    with open("assets/fonts/inter_hd_atlas.bin", "wb") as f:
        f.write(header + dir_bytes + bytes(bitmap_blob))

if __name__ == "__main__":
    main()
