# Current development handoff

`main` was explicitly fast-forwarded to `57ddeba` at the user's request. That
promotes the completed graphics work through front-face orientation/culling.

Continue new work on `dev/win32-d3d12-two-sided-stencil-staging`, based on that
main commit. Completed section: a versioned private V2 pipeline descriptor with
shared stencil masks and independent front/back comparisons and failure,
depth-failure and success operations. Per-primitive face selection respects
orientation/culling, immutable descriptor ownership and transactional writes.
See [d3d12-objects.md](d3d12-objects.md#independent-frontback-stencil-policies)
for the 32-byte schema, limits and validation evidence. V1 remains supported.

Local qualification passed: 39 hosted tests, reproducible PE/parser validation,
release UEFI build and combined QEMU blend gate. Each isolated stencil client
runs 192 existing stencil cases, 12 cull cases and 24 new V2 face cases with
full image/stencil probes and caller-descriptor mutation. Existing 102-case
depth policies and indexed blending also pass. EXE/DLL images remain 12288 bytes;
the native stencil-pair dispatch budget remains 32768.

Next suggested section: bounded RGBA8 texture copy commands with resource-state,
bounds and transactional validation. Standard shader/PSO compatibility, physical GPU acceleration,
Windows-game qualification and anti-cheat acceptance remain future work.
This new section is on its development branch; main remains at `57ddeba`.
