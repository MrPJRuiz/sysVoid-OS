# Current development handoff

Main remains at the user-requested promotion `57ddeba` (orientation/culling).
The subsequent two-sided stencil, texture copy, footprint, layout-query and
CPU mapping work is retained on development branches. The mapping handoff
at `a1d1b3c` records 57 hosted tests and the combined native QEMU gate passing.

Continue on `dev/win32-d3d12-mapped-texture-staging`, based on
`dev/win32-d3d12-mapping-staging` at `a1d1b3c`.

New native mapped-texture integration coverage is implemented but not yet
qualified. The existing two isolated footprint PE clients now create a DEFAULT
RGBA8 texture and UPLOAD buffer, map all 4096 bytes, write PID-specific words
after command-list Close, and upload an 8x8 tile at (10,12) with offset 512 and
256-byte row pitch. They unmap/release the upload, reuse its slot as a READBACK
buffer, verify zero initialization and copy the tile into offset 1024 with
the public CopyTextureRegion slot. Every mapped readback word is checked,
including untouched rows and padding. Both mappings and the texture are
released before the original default-heap fixture continues.

Qualification pending: rebuild the original PE fixtures, verify mapped image
size and import validation, run hosted tests and the combined native QEMU
graphics gate, requiring both footprint clients to exit normally. Failure
stage 5 (exit 0xde75) identifies the new mapped round trip. No kernel behavior
or resource limits were changed.

Next after qualification: broaden resource capacity while retaining bounded
allocation, generation checks, mapping isolation and transactional copies.
Standard device creation, general shader/PSO support, physical GPU acceleration,
Windows-game and anti-cheat qualification remain future work.
