# Current development handoff

Main remains at the user-requested promotion `57ddeba` (orientation/culling).
Subsequent completed sections are saved on their development branches.

Continue on `dev/win32-d3d12-layout-query-staging`, based on
`dev/win32-d3d12-footprint-staging` at `d2e9684`.
Completed section: public-slot GetCopyableFootprints for bounded single-plane
RGBA8 descriptions, optional outputs, valid zero-count queries, minimum byte
sizes, range/alignment/overflow checks, failure sentinels and prevalidated
output spans. CopyTextureRegion now accepts the queried last-texel extent
without unused trailing row padding. See
[d3d12-objects.md](d3d12-objects.md#automatic-footprint-layout-queries)
for supported descriptions, exact behavior and evidence.

Local qualification passed: 51 hosted tests, reproducible PE/parser validation,
release UEFI build and the combined native QEMU graphics gate. Both new
isolated query clients verify normal/size-only/invalid/zero queries, allocate
from the result and perform upload/readback through the returned layouts,
checking complete images and the exact-sized buffer. All existing graphics
clients pass. The new fixture uses the ordinary 1024-dispatch allowance and
12288-byte mapped EXE.

Next suggested section: standard buffer mapping and UPLOAD/READBACK heap
semantics. Buffers remain limited to 4096 bytes; layout queries can report
larger required sizes without implying those buffers can be allocated.
Standard shader/PSO compatibility, physical GPU acceleration, general games
and anti-cheat acceptance remain future work. Main remains at `57ddeba`.
