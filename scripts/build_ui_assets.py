#!/usr/bin/env python3
"""Rebuild embedded UI assets using Python 3.15.2 + Pillow 13.0.0.
Run: uv run --no-project --with pillow==13.0.0 python scripts/build_ui_assets.py
Inter Regular 4.1 is distributed under the accompanying SIL OFL license.
"""
from pathlib import Path
import struct
from PIL import Image, ImageDraw, ImageFont
ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / 'assets/ui'
SIZES = (14, 16, 18, 20, 24, 28, 36)
CELL = (48, 48)

def main():
    records, masks = bytearray(), bytearray()
    for size in SIZES:
        font = ImageFont.truetype(str(ASSETS / 'Inter-Regular.ttf'), size)
        for code in range(32, 127):
            mask = Image.new('L', CELL)
            ImageDraw.Draw(mask).text((1, size + 2), chr(code), font=font, fill=255, anchor='ls')
            records.extend(struct.pack('<IB', len(masks), round(font.getlength(chr(code))) + 1))
            data = mask.tobytes()
            i = 0
            while i < len(data):
                run = 1
                while i + run < len(data) and data[i + run] == data[i] and run < 255:
                    run += 1
                masks.extend((run, data[i]))
                i += run
    (ASSETS / 'inter.atlas').write_bytes(b'SVF1' + bytes(SIZES) + records + masks)
    # Quantization reduces the embedded wallpaper without adding a runtime dependency.
    im = Image.open(ASSETS / 'wallpaper.png').convert('RGB').resize((3840, 2160), Image.Resampling.LANCZOS)
    im = im.quantize(colors=192).convert('RGB')
    im.save(ASSETS / 'wallpaper.qoi')
    print('UI assets rebuilt:', len(records) + len(masks), 'font bytes;', (ASSETS / 'wallpaper.qoi').stat().st_size, 'wallpaper bytes')

if __name__ == '__main__':
    main()
