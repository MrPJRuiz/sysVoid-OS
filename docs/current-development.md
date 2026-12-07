# Current development handoff

Continue on `dev/win32-d3d12-stencil-state-staging`, based on
`dev/win32-d3d12-depth-state-staging` at `7c4b196`.

Completed section: configurable immutable stencil read/write masks, all eight
comparisons, and all eight operations for stencil failure, depth failure and
success. Stencil policies combine with existing depth/blend controls, preserve
legacy modes, enforce resource/generation checks and commit transactionally.
See [d3d12-objects.md](d3d12-objects.md#configurable-stencil-masks-and-outcome-operations)
for exact selector bits, behavior and limits. One policy applies to both faces.

Local qualification passed: 32 hosted tests, reproducible PE/parser validation,
release UEFI build and the combined native QEMU blend gate. Each of two isolated
stencil clients runs 192 cases plus a full-target stencil probe per case. The
combined gate also exercises the existing 102 depth-policy cases and indexed
blending clients. The stencil fixture uses a finite 32768-dispatch allowance;
the depth fixture retains 16384 and ordinary graphics probes retain 1024.

Next suggested section: front-face orientation and culling controls, followed
by separate front/back stencil policies. Keep standard D3D12 device creation
unsupported until actual feature-level requirements can be met. Physical GPU
acceleration, standard shader execution, general Windows games and anti-cheat
acceptance remain future work. Stable `main` is unchanged.
