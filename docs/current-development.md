# Current development handoff

The last user-requested main promotion is `57ddeba` (orientation/culling).
Subsequent sections remain on development branches.

Continue on `dev/win32-d3d12-mapping-staging`, based on
`dev/win32-d3d12-layout-query-staging` at `0510549`.
Completed section: DEFAULT/UPLOAD/READBACK heap validation and properties,
fixed CPU-heap states, standard Map/Unmap slots, real task-private NX user pages,
nested/null maps, persistent upload/readback visibility, revocation/zeroing,
resource recreation and forced task cleanup. The software queue remains
synchronous. See
[d3d12-objects.md](d3d12-objects.md#cpu-heap-types-and-standard-buffer-mapunmap)
for exact semantics, limits and qualification.

Local qualification passed: 57 hosted tests, reproducible PE/parser validation,
release graphics and baseline builds, and the combined native QEMU gate.
Both mapping clients verify public CPU heap creation/properties, pointer access,
persistent fenced copies, nested maps, fixed-state rejection and rollback.
One exercises explicit page revocation; the other exits with live mappings,
which task cleanup revokes. The peer's pages remain intact. Prior native
clients also pass with the updated creation thunk and page preparation.
The new pair uses the normal 1024-dispatch limit and a 12288-byte mapped EXE.

Next suggested section: native mapped texture upload/readback integration,
then broader resource capacity. The pool remains two live buffers/textures,
with 4096-byte buffers and private opt-in device creation. Standard shader/PSO
compatibility, hardware GPU acceleration, general games and anti-cheat
acceptance remain future work.
