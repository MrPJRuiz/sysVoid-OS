# Current development handoff

Main remains at the user-requested promotion `57ddeba` (orientation/culling).
The mapping handoff at `a1d1b3c` records 57 hosted tests and the combined
native QEMU gate passing. The later mapped-texture branch has pending CI.

Continue on `dev/win32-d3d12-three-resources-staging`, based on
`dev/win32-d3d12-mapped-texture-staging` at `3b27829`.

Implemented a bounded three-resource pool (previously two): existing immutable
COM identities remain fixed and a third identity is appended. Distinct
source/destination slots are selected explicitly in all staged copy and draw
paths. Depth keeps its dedicated resource and a disjoint sentinel. Synthetic
GPU address generation spacing is widened to prevent overlap with slot two.
Each task reserves three independently revocable guarded NX mapping pages.

New hosted coverage creates upload, texture and readback simultaneously, checks
capacity refusal, same-list copy visibility, stale generation rejection,
transactional rollback and mapping cleanup. The native footprint client now
keeps both CPU heap mappings and the texture live at once, verifies the
third resource and pointer differ, checks every readback word and releases
all three before continuing the original regression tests.

Qualification pending: hosted Rust suite, PE rebuild and image-size verification,
release UEFI build, native QEMU gate and stack/memory budget verification.
No claim of passing new tests until actual results are available. Buffer
capacity remains 4096 bytes each, textures 32x32 RGBA8, one dedicated depth
resource, and private opt-in device creation. Physical GPU acceleration,
general shader execution and standard D3D12 feature levels remain unsupported.

Next: qualify this pool, then expand buffer size and multi-page mapping so a
complete 32x32 pitched texture fits a single upload/readback resource.
