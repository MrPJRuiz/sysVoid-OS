# Current development handoff

`main` was explicitly fast-forwarded to `57ddeba` at the user's request,
promoting graphics work through orientation/culling. Subsequent work remains
on development branches.

Continue on `dev/win32-d3d12-texture-copy-staging`, based on
`dev/win32-d3d12-two-sided-stencil-staging` at `1b7523f`.
Completed section: bounded public-slot CopyTextureRegion for distinct 32x32
RGBA8 textures, half-open source boxes and destination offsets, empty/full
regions, immutable command metadata, persistent copy states, staged command
chains and transactional rejection. See
[d3d12-objects.md](d3d12-objects.md#bounded-rgba8-texture-copy-commands)
for exact ABI, supported subset and evidence.

Local qualification passed: 43 hosted tests, reproducible PE/parser validation,
release UEFI build and the combined native QEMU blend/copy gate. Both new
isolated texture-copy clients check four complete pixel images, descriptor
ownership, deferred visibility and rollback; existing depth, stencil, culling,
front/back policies and indexed blending pass. The native pair retains the
ordinary 1024-dispatch budget and a 12288-byte mapped EXE. Its fixture is built
and checked by the existing PE validation and combined graphics CI workflow.

Next suggested section: bounded buffer/texture upload and readback footprints.
Standard shader/PSO compatibility, physical GPU acceleration, general games
and anti-cheat acceptance remain future work. Main remains at `57ddeba`.
