# Current development handoff

Continue on `dev/win32-d3d12-indexed-blend-staging`, based on
`dev/win32-d3d12-blend-staging` at `e619c2c`. The stable `main` branch is unchanged.

Completed section: indexed constant-factor blending, per-primitive output merge,
top-left shared-edge ownership, and depth-disabled RGBA8 coverage. See
[d3d12-objects.md](d3d12-objects.md#indexed-blending-and-fragment-merge-qualification)
for exact behavior and limits. Local hosted, reproducible PE, release build and
native QEMU qualification passed. Native qualification uses the expanded
`win32-d3d12-blend-self-test` feature and `--expect-win32-d3blend` smoke gate.

Next suggested section: programmable bounded depth comparison/write controls
for the private pipeline constructor, with hosted and isolated native tests for
blend/depth interactions. Keep standard D3D12 device creation unsupported until
actual feature-level requirements can be met. Physical GPU acceleration,
standard shader execution, general Windows games and anti-cheat acceptance
remain future work.
