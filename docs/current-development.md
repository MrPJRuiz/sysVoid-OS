# Current development handoff

Main at `fae8afd` is fully qualified (CI 213). Continue on `dev/win32-d3d12-large-textures-staging`.

## 64x64 copy-only textures (staging)

The cumulative graphics-page-pool build at `fae8afd` passed all 74 steps
of CI run 213 (47823344576), including both native QEMU jobs, and was
fast-forwarded to main. The opt-in graphics qualification stack is 4 MiB;
the normal bootstrap stack remains unchanged.

This branch expands independent copy-only dimensions from 1..32 to 1..64
for RGBA8, BGRA8, RG8 and R8. The largest texture occupies 16 KiB of tight
storage. Copy region validation is separate from the 32x32 raster domain.
Placed footprints retain 256-byte pitch alignment and 512-byte placement
alignment, with full-span buffer validation and identical-format copies.
Render and depth targets remain restricted to 32x32; general GPU support
is not advertised. Hosted tests cover all formats at maximum dimensions,
footprints, out-of-range placement, and the protected 16 KiB mapped round
trip. Native clients exercise nine cases, including four 64x64 textures.
Qualification pending until both focused and complete CI jobs succeed.

Next: replace fixed inline resource backing with a separately owned bounded
allocator, then expand shader and rendering support.
