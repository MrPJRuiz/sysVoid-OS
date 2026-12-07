# Current development handoff

Continue on `dev/win32-d3d12-depth-state-staging`, based on
`dev/win32-d3d12-indexed-blend-staging` at `fe44ce7`.

Completed section: configurable immutable depth comparison and write controls
for the private pipeline, including all eight comparisons, depth disabled,
write-zero, blend/stencil interaction, validation, stale pipeline rejection,
and transactional rollback. See
[d3d12-objects.md](d3d12-objects.md#configurable-depth-comparison-and-writes)
for the selector layout, exact limits and verification evidence.

Local qualification passed: 29 hosted tests, reproducible PE/parser validation,
release UEFI build, and the combined native QEMU blend gate. Both isolated
depth clients run all 102 policy cases plus a persistent-depth probe per case.
The combined gate also exercises the existing stencil and indexed-blend clients.
The expanded depth fixture has a separate finite 16384-dispatch allowance;
ordinary graphics probe budgets are unchanged.

Next suggested section: configurable stencil read/write masks and bounded
stencil operations, with hosted and native blend/depth/stencil interaction
checks. Keep standard D3D12 device creation unsupported until actual
feature-level requirements can be met. Physical GPU acceleration, standard
shader execution, general Windows games and anti-cheat acceptance remain
future work. Stable `main` is unchanged.
