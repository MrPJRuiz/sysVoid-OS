# Current development handoff

Main remains at the user-requested promotion `57ddeba` (orientation/culling).
Subsequent completed sections are saved on their development branches.

Continue on `dev/win32-d3d12-footprint-staging`, based on
`dev/win32-d3d12-texture-copy-staging` at `3e1701d`.
Completed section: bounded placed-buffer footprints for both uploads and
readback through public CopyTextureRegion. It includes shared ABI parsing,
512-byte offsets/256-byte row pitches, texel-region bounds, complete-footprint
span checks, preserved row padding/guards, buffer promotion/decay, persistent
texture states, immutable command metadata and transactional command chains.
See [d3d12-objects.md](d3d12-objects.md#buffertexture-upload-and-readback-footprints)
for exact limits and qualification. Buffers remain limited to 4096 bytes;
standard upload/readback heap types and Map/Unmap remain unimplemented.

Local qualification passed: 47 hosted tests, reproducible PE/parser validation,
release UEFI build and the combined native QEMU graphics gate. Both new
isolated footprint clients verify unique pixel uploads, offset/cropped
readback, same-list visibility, every buffer padding/guard byte, descriptor
ownership and rollback. All existing graphics clients also pass. The new
fixture uses the ordinary 1024-dispatch budget and a 12288-byte mapped EXE.

Next suggested section: bounded GetCopyableFootprints layout queries, followed
by standard buffer mapping/heap semantics. Standard shader/PSO compatibility,
physical GPU acceleration, general games and anti-cheat acceptance remain
future work. Main remains at `57ddeba`.
