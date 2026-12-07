# Current development handoff

Continue on `dev/win32-d3d12-128-textures-staging`, based on `601991f`.

## 128-texel copy-only dimensions (staging)

The 32 KiB eight-page resource milestone passed focused native QEMU run 217
(47827327019). Full regression qualification is still required.

Copy-only dimensions now range independently from 1 to 128, subject to the
32 KiB tight resource size budget. RGBA8/BGRA8 support up to 128x64 or 64x128;
RG8 and R8 support 128x128. Public GetCopyableFootprints rounds row bytes up
to a 256-byte multiple, allowing 512-byte row pitches for wider four-byte
formats. The final row excludes trailing padding; a placed footprint must
fit the actual destination buffer. Rendering and depth remain 32x32.
Hosted tests verify full eight-page transfers, a 65-texel width with row
padding, exact queried pitches and bounds. Native PE clients exercise 13
texture cases and compare every readback byte. Qualification pending.

Next: qualify 128-texel copies and investigate standard shader bytecode validation.
