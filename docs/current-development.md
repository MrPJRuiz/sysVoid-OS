# Current development handoff

Continue on `dev/win32-d3d12-cull-staging`, based on
`dev/win32-d3d12-stencil-state-staging` at `460aa3f`.

Completed section: immutable front-face orientation and NONE/FRONT/BACK culling
for indexed and nonindexed triangles. Culling happens after integer viewport
transformation and before stencil, depth or blend operations. Entirely culled
or collapsed private-buffer draws preserve their backing. Geometry and
resource validation remains fail-closed, including culled primitives.
See [d3d12-objects.md](d3d12-objects.md#front-face-orientation-and-culling)
for selector bits, exact behavior and verification evidence.

Local qualification passed: 36 hosted tests, reproducible PE/parser validation,
release UEFI build and combined QEMU blend gate. Each isolated stencil EXE now
runs the original 192 stencil cases plus all 12 front-orientation/cull/winding
combinations, with full image readback and persistent-stencil probes. Existing
102-case depth policies and indexed blending also pass. The expanded EXE stays
within the original 12288-byte image and 32768-dispatch test allowance.

Next section: separate front/back stencil policies. The current selector
provides one stencil policy for both faces; additional state needs an explicit
bounded representation and qualification. Standard D3D12 device creation,
physical GPU acceleration, general shader execution, Windows-game and
anti-cheat qualification remain future work. Stable `main` is unchanged.
