# Current development handoff

Main remains at `57ddeba` (orientation/culling). Cumulative variable-size
texture qualification at `78e8ae1` passed GitHub CI run 207 (47818421222),
including the combined native gate. The previous 8192-byte/two-page buffer
and three-resource work passed run 206 (47816773529).

Continue on `dev/win32-d3d12-texture-formats-staging`, based on `78e8ae1`.

Added copy-only DXGI formats B8G8R8A8_UNORM (87), R8G8_UNORM (49) and
R8_UNORM (61), alongside R8G8B8A8_UNORM (28). Committed resource metadata,
tight pitches, placed footprints, layout queries and region-copy arithmetic
use the format's explicit texel width (1, 2 or 4 bytes). Only identical
formats may copy; no conversion, typeless reinterpretation, compressed or
multi-plane formats are admitted. Render targets remain 32x32 RGBA8 only.

New hosted regressions cover exact row bytes, total footprint, public
footprint decoding, mixed-size crop chains, untouched padding, unsupported
formats and cross-format rejection. Native footprint clients now round-trip
five texture cases (32x32 RGBA8, 13x7 RGBA8/BGRA8, 12x7 RG8/R8) and check
every byte of both mapped pages, using PID-specific contents.

New qualification pending. Next after qualification: scalable graphics
backing allocation, followed by larger textures and shader/pipeline work.
The private device still does not advertise a standard feature level or
physical GPU acceleration.
