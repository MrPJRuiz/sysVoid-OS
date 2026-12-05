# Desktop assets

The desktop implements the user-approved desktop theme, with the approved sysVoid OS mascot wallpaper.
`wallpaper.png` was generated for this project on 2026-12-05 from the approved
mascot concept and edited to read sysVoid OS. The generated artwork was
upscaled with Lanczos to a 3840x2160 source master. `wallpaper.qoi` is its embedded 3840x2160, lossless RGB derivative.
The boot splash remains separate.

Inter Regular 4.1: https://github.com/rsms/inter/releases/tag/v4.1
`Inter-Regular.ttf` is unmodified. Its license is `Inter-LICENSE.txt` (SIL OFL 1.1).
`inter.atlas` contains antialiased ASCII glyphs rasterized from that font.
The runtime uses embedded masks without a font engine, allocation or networking.

Rebuild with the repository's Python 3.15.2:

    uv run --no-project --with pillow==13.0.0 python scripts/build_ui_assets.py

Glyph atlas: `SVF1`, seven one-byte sizes (14,16,18,20,24,28,36), then 95
five-byte records per size (little-endian mask offset, one-byte advance), then
RLE `(count, alpha)` pairs covering a 48x48 mask per printable ASCII glyph.
Offsets are relative to the first RLE byte. Non-ASCII text displays `?`.
