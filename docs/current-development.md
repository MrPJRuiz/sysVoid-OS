# Current development handoff

Main remains at `57ddeba` (orientation/culling). The cumulative large-buffer
branch at `b9e660d` passed all 65 GitHub CI steps in run 206 (47816773529),
including the combined native QEMU gate. This qualifies the three-resource
pool, two-page 8192-byte buffers, full 32x32 pitched transfers and expanded
trusted footprint fixture staging. The earlier DXGI plan refusal in run 201
and run 202 is resolved in this cumulative build.

Continue on `dev/win32-d3d12-variable-textures-staging`, based on `b9e660d`.

New section: copy-only RGBA8 textures of any width and height from 1 to 32.
Texture dimensions and render-target eligibility are captured at construction.
Copy operations use the independent source and destination tight pitches,
validated region bounds and existing generation/state/transaction semantics.
Placed buffer footprints retain their 256-byte row alignment. Copy-only
textures refuse render-target transitions, RTV creation and CPU mapping.
Raster and depth targets deliberately retain the qualified 32x32 contract.

Hosted coverage adds constructor/refusal cases and a mixed-pitch 13x7 to 9x5
crop chain with complete buffer guard and rollback checks. Both native
footprint clients now perform both 32x32 and 13x7 mapped round trips, checking
every readback word and padding in both cases before prior regression work.

New section qualification pending: hosted suite, PE rebuild and native gate.
No claim of a passing new build until CI succeeds. Main is unchanged.
Next: additional copy-only color formats, then scalable backing allocation
and shader/pipeline compatibility. No standard feature level or hardware
acceleration is advertised.
