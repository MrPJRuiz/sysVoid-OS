# Experimental D3D12 object foundation

The private opt-in SvCreateExperimentalD3D12Device export is available only to the two trusted original test processes. It returns a restricted object using the published ID3D12Device vtable slots, with IUnknown reference management, GetNodeCount, GetDeviceRemovedReason and CreateFence. One task-local non-shared fence implements IUnknown, GetDevice, GetCompletedValue, CPU Signal (including rewind) and SetEventOnCompletion only for a null event and an already reached value. A child owns a parent reference. Object addresses are exact immutable locations in the original DLL; the kernel never follows a user vtable. The other methods are unsupported placeholders, not callable ABI-conformant implementations, especially void and structure-return methods. No general-purpose application should use this private test constructor. D3D12CreateDevice continues returning DXGI_ERROR_UNSUPPORTED; no standard feature level is advertised. No command queue, GPU fence, event wait, descriptors, resource creation, or shaders exposed through D3D12. Hosted and two isolated PE tests check refcount, unsupported feature queries, invalid creation flags, CPU fence values and parent lifetime. Qualification pending.

Public contracts: https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nn-d3d12-id3d12device and https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nn-d3d12-id3d12fence .

## Experimental DIRECT queue lifecycle

One task-local queue, allocator and graphics command list extend the private device object. Creation checks direct type, zero flags/priority/node, null initial pipeline, bounded immutable object identities, GUIDs and output pointers. The list holds an allocator reference and each child holds a device reference. Lists begin open, Close seals recording, Reset reopens a closed list against the current allocator epoch, and allocator Reset fails during recording. ExecuteCommandLists accepts a single closed **empty** list, completes synchronously, and latches DXGI_ERROR_DEVICE_REMOVED on invalid/stale submissions. Queue Signal updates a live task-local CPU fence; Wait succeeds only when already satisfied, otherwise returns E_NOTIMPL. Unimplemented recording methods poison the list; unimplemented queue work latches removal. The private experiment does not execute GPU drawing commands, support multiple lists or async waiting, or return standard D3D12 device creation success. Fixed object slots may be reused; no claim of stale pointer protection after recreation. Hosted and isolated PE tests cover lifetime, resets, invalid epochs, fence ordering and device removal. Qualification pending. Public contracts: Microsoft Learn Executing and Synchronizing Command Lists and DirectX-Headers published interface GUIDs.

## Bounded committed buffer and descriptor heap

One task-local committed DEFAULT buffer (1–4096 bytes) uses zeroed kernel-owned backing. Only common initial state, row-major buffer descriptors, zero flags, null clear value, and single-node default heap properties are accepted. GetHeapProperties reports the accepted configuration. Private diagnostic read/write functions use bounded checked copies, not Map or actual GPU addresses. One non-shader-visible CBV/SRV/UAV descriptor heap with 1–8 slots is admitted; the increment and private count are exposed, but descriptor views and CPU/GPU handles are not implemented. No placed resources, separate heaps, VRAM, GPU virtual addresses, actual command recording or general D3D12 compatibility. Child release clears backing and descriptor state. Hosted and isolated PE checks verify allocation, bounds, zero initialization, data retention, heap properties and cleanup. Qualification pending.

## Recorded buffer copies and transitions

The private device now admits two independent 1–4096-byte committed buffers. A bounded 16-command list records legacy whole-buffer ResourceBarrier transitions (COMMON, COPY_SOURCE, COPY_DEST only) and CopyBufferRegion through the published vtable slots. Copies implicitly promote COMMON buffers, and state decays to COMMON after synchronous execution. Lists capture resource generations, not raw kernel pointers; release/recreation invalidates previously recorded work. The complete submission is validated against simulated states, live generations and bounds before any bytes are copied. A late mismatch latches device removal without partially updating destination data. Reset discards recorded work. The hosted test covers rollback, reuse and stale generations; two original PE clients verify actual vtable calls, visibility only after submission, and rollback on a late invalid transition. No physical GPU work, enhanced barriers, texture copies, descriptor views, or feature-level support. Public contracts: https://learn.microsoft.com/en-us/windows/win32/direct3d12/using-resource-barriers-to-synchronize-resource-states-in-direct3d-12 and https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-id3d12graphicscommandlist-copybufferregion . Qualification pending.

## Constant buffer views

The experimental device implements GetGPUVirtualAddress, CreateConstantBufferView and CopyDescriptorsSimple at the public COM slots. GPU addresses and CPU descriptor handles are synthetic task-local tokens with bounded generation fields; they are never dereferenced or submitted to hardware. The non-shader-visible heap supports up to eight slots, 32-byte spacing, 256-byte-aligned constant-buffer views, and nonoverlapping descriptor copies. Views store resource generations and are invalid after resource destruction, including after slot reuse. Heap generations invalidate old descriptor tokens. Invalid void-method arguments latch removal; the private diagnostic functions return the CPU descriptor base and read an actual live view. Standard heap handle structure-return ABI, shader-visible descriptors, null descriptors, other view types, root signatures and shader binding remain unimplemented. Hosted and isolated PE tests check bounds, copying, stale views and removal. Qualification pending. Public contract: https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-id3d12device-createconstantbufferview .

## Root binding experiment

The private SVROOT01 schema accepts one to four parameters: root CBV or one 32-bit constant. The opt-in constructor is not the standard CreateRootSignature serialization interface. Published graphics command list slots bind the layout, aligned CBV tokens and constants. A private diagnostic records immutable binding snapshots; queue preflight checks root and resource generations and rejects COPY_DEST reads. Reset clears binding state. Hosted and two isolated PE tests exercise binding lifetime, reset and stale resource rejection. No DXBC/DXIL parsing, standard root-signature creation, shader execution, or pipeline states yet. Qualification pending.

## Experimental triangle draw bridge

The private pipeline constructor admits one fixed program and a two-parameter root layout (CBV and 32-bit color). Public SetPipelineState, IASetPrimitiveTopology and DrawInstanced slots record a single three-vertex non-instanced triangle with generation-checked bindings. A private target binding selects a 4096-byte buffer for a 32x32 COLORREF image, not a standard D3D render-target resource. Vertex bytes are three little-endian x:u8,y:u8,z:u16 records in the root CBV. On synchronous execution, the original software depth rasterizer produces pixels, with cleared color and depth for each draw. All memory writes are staged and committed only if the entire submission succeeds; invalid vertex data and stale pipeline/root/resources fail closed. Hosted and two isolated PE tests check all 1024 pixels, lifetime and rollback. No general PSO creation, actual shader bytecode, vertex input layout, standard RTV, hardware execution or scanout for this draw mode. Qualification pending.

## End-to-end draw scanout experiment

The opt-in virtio-d3d12-present-self-test combines the preceding private renderer and experimental D3D12 qualification gates. The trusted scheduler captures the first successful single-draw submission's committed buffer from the first isolated D3D12 executable, immediately after submission, without accepting guest addresses or DMA mappings. It independently checks the 1024 COLORREF pixels; the Virtio driver checks the reference formula and transfers that same owned copy using its existing fenced scatter-gather scanout path. The host requires successful exit statuses for both D3D12 clients and earlier D3D12 fixtures, capture and transfer markers, exact 4096 device screenshot pixels, acknowledgment, output disable and reset. No standard DXGI swap chain, continuous presentation, shader bytecode or physical acceleration is provided. Qualification pending.

## Two-frame scanout sequence

Two original PE clients reuse their command allocator and list and submit two different triangles. The scheduler captures both committed frames from the first client in order, validates every pixel and retains owned copies. The virtio qualification transfers the first, waits for independent screenshot acknowledgement, updates the existing backing, performs a second fenced transfer and flush and waits for a distinct screenshot acknowledgement before disabling the scanout. The host checks both 4096-pixel images using separate files. This qualifies a bounded two-frame replay on one persistent virtual scanout, not continuous live presentation, a DXGI swap chain, or hardware rendering. Qualification pending.

## Indexed geometry experiment

Published IASetIndexBuffer and DrawIndexedInstanced slots accept bounded R16_UINT index views, three or six indices, one instance, zero base vertex and start instance, and a checked start index. The fixed experimental vertex source is still a root CBV, not a standard vertex input layout. Indices resolve against that view's extent, and both index and vertex resources are generation checked. The software rasterizer draws one or two triangles into a shared color and depth image per draw. Full staging prevents invalid late indices from committing partial mesh output. Hosted and isolated PE tests verify a shared-vertex rectangular mesh, malformed late index and rollback. No standard RTV, unrestricted mesh sizes, instancing, real DXIL or hardware acceleration. Qualification pending.

## Texture render targets and vertex buffer binding

A restricted committed 32x32 RGBA8_UNORM texture supports a single mip, array slice and sample, UNKNOWN layout, ALLOW_RENDER_TARGET and COMMON initial state. Unlike buffers, texture states persist across submissions. A CPU-only RTV heap holds generation-checked default views; CreateRenderTargetView, OMSetRenderTargets and ClearRenderTargetView use the public COM slots. Clears require RENDER_TARGET state, whole view and exact binary RGB channel values with alpha one. IASetVertexBuffers accepts slot zero, one four-byte-stride view of the original private screen-space vertex format. Draws preserve the texture background and write opaque RGBA pixels, with per-draw depth. The root CBV and private PSO remain required; there is no standard input layout or shader execution. Existing private buffer draws remain compatible. Tests cover independent vertex offsets, full pixel readback, and persistent state/rollback. Qualification pending.

## Bounded viewport and scissor

RSSetViewports and RSSetScissorRects use the public list slots and accept exactly one of each. The viewport admits integral nonnegative IEEE float positions and dimensions within the 32x32 target and depth range 0..1. The original private vertex coordinate square 0..32 is scaled and translated with bounded integer floor arithmetic. The scissor is half-open, with bounds inside the target. Both are captured in each recorded draw and reset to full target at list reset. Pixel writes outside either region are suppressed; whole-target clears remain independent. A valid source triangle that collapses under scaling is skipped. Tests check all texture pixels, immutable snapshots, malformed inputs and reset. Fractional viewports, full clip-space transformation, arbitrary depth ranges and multiple viewports remain unsupported. Qualification pending.

## Persistent depth texture

One dedicated 32x32 D16_UNORM depth-only texture and one separate CPU DSV heap extend the private device. Default CreateDepthStencilView, OMSetRenderTargets with an optional DSV, and ClearDepthStencilView (depth flag, entire view, exact 0/1) use public slots. The clear thunk marshals Win64 XMM3 float bits; kernel rasterization remains integer-only. A COMMON-to-DEPTH_WRITE barrier and explicit clear are required before drawing. The fixed pipeline uses strict LESS depth comparison and writes depth only inside viewport/scissor; color and depth commit transactionally and survive list/allocator resets. Stale generations and invalid transitions reject the submission. Hosted and isolated PE tests cover occlusion across separate submissions, scissor-limited depth and rollback. No stencil plane, programmable depth states, fractional clear values, or hardware acceleration. Qualification pending.

## Stencil masking experiment

The experimental D24_UNORM_S8_UINT resource adds a persistent eight-bit stencil plane, with the existing 16-bit integer depth approximation (not D24 format conformance). ClearDepthStencilView accepts depth, stencil or both; stencil operations require explicit initialization. OMSetStencilRef snapshots an eight-bit reference. Private PSO modes 2 and 3 use ALWAYS/REPLACE on depth pass and EQUAL/KEEP respectively, with full masks and strict LESS depth testing. Failed comparisons preserve color and depth; clears and all writes commit transactionally. The original D16 and private pipeline mode 1 are unchanged. Hosted and isolated PE tests verify a small mask followed by a larger nearer triangle, persistent depth and stencil and rollback. No general stencil operations, front/back controls, programmable masks or real GPU execution. Qualification pending.

## Constant-factor blending and write masks

Private PSO selector 4 | (RGBA write mask << 8) implements BLEND_FACTOR / INV_BLEND_FACTOR and ADD on a 32x32 RGBA8 texture. OMSetBlendFactor accepts one four-float array with exact factors 0, 0.5, or 1; null restores all ones. Factors are snapshotted per draw. Integer nearest rounding (half upward) combines opaque source and existing destination; mask bits preserve disabled RGBA channels. Each admitted nonindexed triangle blends on depth pass, and clears are unaffected. The full submission still rolls back on invalid vertex data. Hosted and isolated PE tests verify all 1024 pixels across two overlapping draws, changing factors, write mask preservation, null reset and invalid input. General source-alpha shader output, arbitrary float factors, blend operations, indexed overlap and multiple render targets remain unsupported. Qualification pending.

## Indexed blending and fragment merge qualification

The bounded indexed path now admits the existing constant-factor blend PSO.
Each triangle merges its covered samples in primitive order, applying scissor,
stencil, strict LESS depth (only with a DSV), blending, and RGBA write masks.
An unbound DSV disables depth testing and depth writes for texture targets,
including vertices at z=65535; the legacy private COLORREF buffer proof retains
its internal depth buffer. Indexed triangles use top-left edge ownership in
both windings, preventing shared-edge double blending. Legacy nonindexed
private triangles retain their inclusive boundary convention.

The complete list still uses staging: invalid indices or malformed geometry in
a later primitive cannot commit earlier color/depth/stencil changes or clears.
Synthetic addresses, generation validation and the existing 3/6-index limit
remain in effect. This is a 32x32 original software experiment; standard device
creation, feature-level support, arbitrary shader execution and hardware
acceleration are still unavailable.

Local qualification passed: all 25 hosted graphics/object tests; reproducible
PE fixture rebuild and parser/staging validation; release UEFI kernel and ring-3
ELF builds; and the `--expect-win32-d3blend` QEMU gate. Both isolated native PE
clients now check three complete 1024-pixel images: nonindexed factor snapshots,
a shared-edge indexed quad, and twice-blended overlapping indexed triangles at
z=65535 with no DSV. Hosted checks additionally verify equal-depth rejection
with a bound DSV, scissor-limited depth writes, reversed winding, both quad
diagonals, and rollback after malformed second-primitive geometry. CI now
explicitly runs the hosted D3D12 object suite as well as the expanded native gate.

Reference for indexed edge ownership:
https://learn.microsoft.com/en-us/windows/win32/direct3d11/d3d10-graphics-programming-guide-rasterizer-stage-rules

## Configurable depth comparison and writes

The private fixed-pipeline constructor now accepts immutable depth policy bits
in its selector, in addition to the existing low-16-bit program/write-mask
selector. This extends the private experiment, not standard PSO serialization.

| Selector bits | Meaning |
| --- | --- |
| 0–15 | Existing fixed program and RGBA write mask |
| 16 | Explicit depth-policy tag; required when any upper bit is set |
| 17–20 | Comparison: 0 disables depth; 1 NEVER; 2 LESS; 3 EQUAL; 4 LESS_EQUAL; 5 GREATER; 6 NOT_EQUAL; 7 GREATER_EQUAL; 8 ALWAYS |
| 21 | Enable depth writes after a passing comparison |
| 22–54 | Optional stencil policy extension (see below) |
| 55–58 | Optional raster orientation/cull extension (see below) |
| 59–63 | Reserved; rejected |

Zero upper bits retain LESS with writes enabled. Explicit disabled depth
requires writes off. For example, `0x250304` selects constant-factor blending
with RG write mask, LESS, and depth writes; `0x050304` selects the same blend
with depth writes off. `0x010304` disables depth. Reserved low bits, missing
tags, unknown comparisons, and disabled depth with writes enabled are rejected
without replacing a live pipeline or latching device removal.

For RGBA8 texture targets with a bound DSV, each covered sample applies stencil
and the configured comparison before optional depth writes and color blending.
Passing equal-depth samples still blend even when depth does not change.
Write-zero leaves the persistent depth plane intact. Explicit disabled depth
performs no depth comparison or write and may use an uncleared depth plane;
it does not initialize that plane for later depth-enabled draws. Stencil
comparison/replacement remains independent. Scissor and viewport limit all
fragment writes. Every bound DSV still requires a live generation and
DEPTH_WRITE resource state, including with depth disabled or writes off.
Depth-enabled draws conservatively require an explicit depth clear. DEPTH_READ
resource state and read-only DSV flags are not implemented.

No DSV means no depth comparison or writes for texture targets, regardless of
policy. The legacy private COLORREF buffer path retains its internal depth
behavior; these controls govern the bound DSV path. Policies belong to an
immutable generation-checked pipeline: releasing/recreating it invalidates
previously recorded draws, and failed creation leaves the prior policy intact.
All color, depth, stencil and clear changes still commit transactionally.

Qualification completed locally:

- 29 hosted tests, including a 153-case comparison/write/depth-value matrix,
  stencil interactions, scissor, absent DSVs, uninitialized disabled depth,
  constructor rejection, lifetime and late malformed-geometry rollback.
- Reproducible PE fixture rebuild and shared parser/staging/refusal validation.
- Release UEFI kernel build with the blend feature and its depth/stencil
  prerequisites, followed by the native `--expect-win32-d3blend` QEMU gate.
- Each of the two isolated depth EXEs checks 102 policy cases. Each case reads
  all 1024 blend-result pixels, then submits an independent EQUAL/no-write
  probe and checks all 1024 pixels again to verify persistent depth. This
  covers all eight comparisons, both write masks, disabled depth, two clear
  values and source depths 0, 10 and 65535. Existing stencil and indexed-blend
  native clients also pass.

The depth fixture's bounded dispatch allowance is 16384; other graphics probe
pairs retain 1024. This accounts for 204 complete row-readback submissions per
depth client, plus setup, rather than removing the test budget. The smoke gate
requires the new 102-case completion marker and successful exits from both
clients, as well as the existing prerequisite markers.

Public comparison/write contracts:
https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ne-d3d12-d3d12_comparison_func
and https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ne-d3d12-d3d12_depth_write_mask .
This remains a bounded 32x32 integer software pipeline, with no standard D3D12
feature level, arbitrary shader execution or physical GPU acceleration.

## Configurable stencil masks and outcome operations

The private pipeline selector now accepts an immutable stencil policy alongside
the existing depth and blend controls. It applies the same policy to both
triangle windings. This is a bounded original software interface, not standard
D3D12 PSO serialization or full front/back stencil-state support.

| Selector bits | Meaning |
| --- | --- |
| 22 | Explicit stencil-policy tag |
| 23–30 | Eight-bit stencil read mask |
| 31–38 | Eight-bit stencil write mask |
| 39–42 | Comparison, public numeric values 1–8 |
| 43–46 | Operation on stencil-test failure, values 1–8 |
| 47–50 | Operation on depth-test failure after stencil passes, values 1–8 |
| 51–54 | Operation when stencil and depth pass, values 1–8 |
| 55–58 | Optional raster orientation/cull extension (see below) |
| 59–63 | Reserved; rejected |

Comparisons are NEVER, LESS, EQUAL, LESS_EQUAL, GREATER, NOT_EQUAL,
GREATER_EQUAL and ALWAYS (1–8 respectively). They compare
`reference & read_mask` against `stored_stencil & read_mask` in that order.
Operations are KEEP, ZERO, REPLACE, increment saturating, decrement saturating,
INVERT, increment wrapping and decrement wrapping (1–8 respectively).
REPLACE uses the original unmasked reference. Arithmetic operates on the full
eight-bit stored value before applying the write mask. All operations preserve
bits outside that mask: `(old & ~write_mask) | (result & write_mask)`.

Zero stencil-extension bits retain the original mode-2 ALWAYS/REPLACE and
mode-3 EQUAL/KEEP behavior; modes 1 and 4 have no stencil test unless an explicit
policy is present. An explicit policy overrides the legacy mode's stencil
behavior and can therefore combine with the constant-factor blend mode. A
nonzero extension requires its tag and valid nonzero comparison/operation
values. Failed construction preserves the existing PSO and its generation.
Recreation without an extension restores the legacy policy. Pipeline generation
checks and recorded stencil-reference snapshots remain in effect.

The output merger applies scissor and viewport first, then stencil comparison,
then depth comparison. Stencil failure applies only the fail operation and
suppresses depth/color writes. Depth failure applies only the depth-fail
operation and suppresses depth/color writes. Successful samples apply the pass
operation, optional depth writes and color/blend output. Depth-disabled samples
follow the successful-depth path after stencil passes. All stencil changes,
including failure operations, remain staged until the complete submission
validates. Later malformed geometry rolls back stencil, depth, color and clears.

An explicit policy still requires a live, initialized stencil-capable DSV in
DEPTH_WRITE state, even when the masks are zero. D16-only resources, missing or
stale DSVs and uncleared stencil planes fail closed. Front/back policies,
read-only DSVs and physical GPU execution remain unimplemented.

Qualification completed locally:

- 32 hosted tests. New coverage includes all masked reference/stored-value
  combinations for eight comparisons, operation boundary/wrap cases, selector
  rejection and lifetime, and 288 complete-image outcome/mask cases with
  scissor, blending, reference snapshots, depth writes and late rollback.
- Reproducible PE fixture rebuild, shared parser/staging/refusal checks and
  release UEFI build with the combined blend/depth/stencil test feature.
- Native combined QEMU gate: both isolated stencil EXEs each verify 192 cases
  (96 outcome-operation/write-mask cases and 96 masked-comparison cases).
  Every case checks all 1024 primary-render pixels, then submits a separate
  full-target EQUAL/KEEP draw and checks all 1024 pixels to verify the stored
  stencil plane, including untouched pixels outside the first triangle.
  Existing 102-case depth policies and indexed blending clients also pass.

The stencil test pair has a finite 32768-dispatch allowance for its 384 complete
row-readback submissions; the depth pair retains 16384 and other pairs retain
1024. Native completion requires the new 192-case marker and successful exits
from both isolated clients, plus all prerequisite markers.

Public operation and outcome contracts:
https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ne-d3d12-d3d12_stencil_op
and https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ns-d3d12-d3d12_depth_stencilop_desc .

## Front-face orientation and culling

The private pipeline now includes immutable front-face orientation and culling
controls. These extend the selector without changing the existing depth,
stencil, blend or RGBA write-mask fields.

| Selector bits | Meaning |
| --- | --- |
| 55 | Explicit raster-policy tag |
| 56 | FrontCounterClockwise: 0 clockwise front, 1 counterclockwise front |
| 57–58 | Cull mode: 1 NONE, 2 FRONT, 3 BACK |
| 59–63 | Reserved; rejected |

Zero raster-extension bits preserve the original private two-sided renderer:
NONE culling and clockwise front. This private default deliberately retains
existing test behavior; it is not a claim of standard D3D12 default state.
Nonzero extensions require the tag and a nonzero cull mode. Unknown upper bits,
a missing tag and zero mode reject construction without modifying a live PSO.
Failed recreation preserves the old policy; ordinary recreation resets to the
legacy default. Recorded draws remain tied to the immutable pipeline generation.

Each validated triangle is transformed into the existing bounded integer
viewport, then classified by its signed render-target area. With downward Y,
positive area is clockwise. Culling occurs before coverage, scissor, stencil,
depth and blending, independently for every primitive in an indexed draw.
A culled triangle performs no color, depth or stencil operation. A triangle
collapsed by the integer viewport also contributes no fragments. Source
geometry, indices, resource states and generations are still validated, even
when the triangle would be culled. Malformed later geometry still rolls back
all earlier staged work.

The private COLORREF buffer's implicit per-draw clear now waits until the first
primitive survives culling; an entirely culled or collapsed draw leaves that
buffer intact. Explicit clear commands remain independent of culling. One
stencil policy still applies to both faces: separate front/back stencil state
is the next section. Fill modes, depth bias, conservative rasterization,
multisampling and physical GPU execution are unimplemented.

Qualification completed locally:

- 36 hosted tests, including 96 complete-image combinations of front-face
  orientation, cull mode, winding, indexed/nonindexed geometry, integer viewport
  and scissor. These verify color, depth, stencil and blending. Additional
  tests cover mixed windings in one indexed draw, selector rejection/lifetime,
  culled private buffers, viewport collapse and malformed/stale-resource refusal.
- Reproducible PE fixture/parser validation and release UEFI build.
- Combined native QEMU blend gate: both isolated stencil EXEs retain all 192
  stencil cases and add all 12 orientation/cull/winding combinations. Each new
  case checks every primary image pixel and runs a full-target stencil probe
  to confirm that culled triangles preserve the stencil plane. Existing 102
  depth-policy cases and indexed blending also pass.

The stencil/cull pair retains its finite 32768-dispatch allowance. Its table
uses compact 12-byte records to keep the expanded EXE within the existing
12288-byte mapped image. The smoke gate requires both the original stencil
completion marker and the new 12-case raster completion marker, together with
successful exits from both isolated clients.

Public orientation and cull contracts:
https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ns-d3d12-d3d12_rasterizer_desc
and https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ne-d3d12-d3d12_cull_mode .
This remains a private 32x32 software pipeline without standard feature-level
support or general Windows-game compatibility.

## Independent front/back stencil policies

`SvCreateExperimentalPipelineV2(device, root, descriptor, iid, output)` adds a
private, versioned 32-byte descriptor for independent face policies. The original
selector constructor remains supported. V2 uses the same fixed original programs,
resources and generation-checked PSO object; it is not standard D3D12 pipeline
serialization and does not advertise a standard feature level.

| Byte offset | Field |
| --- | --- |
| 0 | Eight-byte magic `SVPSO002` |
| 8 | Little-endian 64-bit selector: fixed program, color mask, depth, raster |
| 16 | Shared stencil read mask, one byte |
| 17 | Shared stencil write mask, one byte |
| 18–21 | Front comparison, stencil-fail op, depth-fail op, pass op |
| 22–25 | Back comparison, stencil-fail op, depth-fail op, pass op |
| 26–31 | Six reserved zero bytes |

All comparison/operation bytes accept the existing public numeric values 1–8.
V2 accepts fixed mode 1 or blend mode 4; legacy stencil modes 2/3 and an encoded
selector stencil extension are rejected to avoid conflicting face definitions.
Depth/raster selector validation, root shape, IID, object lifetime and output
pointer checks remain in force. An unreadable descriptor returns E_POINTER;
a malformed/version-mismatched descriptor returns E_INVALIDARG, without
replacing the live PSO. Descriptor bytes are copied once into owned immutable
state. Editing caller memory after construction cannot change recorded draws.

Face selection uses the signed triangle orientation after the bounded viewport
transform and the configured FrontCounterClockwise flag. Culling precedes face
stencil evaluation. Each surviving primitive chooses its own front or back
policy, including mixed windings in one indexed draw. Shared read/write masks
and the recorded stencil reference apply to both faces. The selected policy
controls stencil failure, depth failure and success before any applicable color
blending/depth write. Existing whole-submission staging includes both faces.

V1 construction clears V2 back-face state and restores its original shared or
legacy stencil policy. Recreating either constructor advances the same PSO
generation and invalidates earlier draws. Both faces require the existing
initialized stencil-capable DSV; no arbitrary user pointers are retained.

Qualification completed locally:

- 39 hosted tests, including 768 independent comparison/orientation/reference
  image cases, mixed-winding face operations across all cull modes and depth
  outcomes, selector/descriptor rejection, caller-memory mutation, V1 reset,
  stale pipeline refusal and late malformed-geometry rollback.
- Reproducible PE/parser validation now rebuilds the DLL with the V2 export;
  the PE import whitelist admits that exact private symbol. Release UEFI build
  and combined native QEMU gate pass.
- Both isolated native stencil clients run the original 192 stencil cases,
  12 cull cases and 24 new V2 face cases. The new cases independently select
  pass, depth-fail and stencil-fail behavior, flip front orientation, reverse
  winding and apply culling. Each checks all primary-image pixels and the
  complete stencil plane through a separate full-target equality probe.
  They deliberately overwrite descriptor memory after creation to verify
  ownership. Existing 102-case depth policies and indexed blending pass too.

The EXE and DLL retain their 12288-byte mapped sizes, and the 228-case native
stencil/face pair retains its finite 32768-dispatch allowance. The smoke gate
requires the new 24-case V2 completion marker as well as all previous markers
and both successful task exits.

Public face-state contract:
https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ns-d3d12-d3d12_depth_stencil_desc .
General shader execution, standard PSO creation and physical GPU acceleration
remain future work.

## Bounded RGBA8 texture-copy commands

The public `ID3D12GraphicsCommandList::CopyTextureRegion` vtable slot (16,
byte offset 128) now records bounded copies between the two committed RGBA8
textures. It uses the published Win64 argument layout; the original thunk
packs 32-bit destination X/Y and requires destination Z to be zero. These
commands execute through the original synchronous software backend, not a
physical GPU.

Each source/destination location is read as the 48-byte public x64
`D3D12_TEXTURE_COPY_LOCATION` structure. Only SUBRESOURCE_INDEX type 0 and
subresource 0 of a live 32x32 RGBA8 texture are admitted. Padding and inactive
union bytes are ignored. Depth planes, multiple mips/arrays, scaling, conversion and same-subresource
copies are unsupported. Placed-buffer footprints extend this path as described
below. The two locations must name distinct live texture resources.

A null source box selects the complete 32x32 texture. An explicit public
24-byte `D3D12_BOX` uses half-open X/Y bounds inside that square, front 0 and
back 1. Destination offsets and the complete copied extent must fit the target.
Zero width/height within those bounds records a no-op; reversed bounds and
out-of-range offsets are rejected. Nonzero destination Z poisons the list
through the unsupported-recording path. Invalid pointer/location/type/box
arguments likewise fail closed without applying a copy.

Source must be in COPY_SOURCE and destination in COPY_DEST at submission;
explicit transitions are required. Texture states persist across submission
and allocator/list resets. Every command captures location identities,
generations, coordinates and region values at record time. Mutating the caller's
location/box memory cannot redirect it. Texture bytes are consumed at execution,
including changes made by preceding commands in the same list. Released or
recreated resources invalidate old commands. Buffer copy behavior is unchanged.

The complete command list is preflighted before writing. All row copies and
clears operate on staged backing, then commit with the final texture states.
A late state mismatch or stale generation latches device removal and leaves
color bytes, texture states, depth and stencil unmodified. Copies neither
blend nor change the depth/stencil planes.

Qualification completed locally:

- 43 hosted graphics/object tests. New tests cover unique per-texel source
  patterns, source/destination edges, offsets, full and empty regions, caller
  descriptor mutation, invalid locations/boxes, overflow, state refusal,
  clear/copy and reverse-copy chains, persistent states and atomic stale/late
  barrier failure.
- Reproducible PE fixture rebuild/parser validation now includes a new original
  `d3dtexturecopy.exe`; release UEFI build and combined QEMU blend/copy gate pass.
- Two isolated native clients each perform four readback phases through the
  real COM slot: an offset red/blue copy; a reverse copy from a nonuniform
  source using a different box; a null-box full copy; and rollback after a
  valid recorded copy followed by an invalid transition. Each phase checks all
  1024 pixels. They also verify pre-submission invisibility and mutate user
  descriptors/boxes after recording. The last phase includes a bounded empty
  copy. Existing depth, stencil, face-policy, culling and blending clients pass.

The new native pair uses IDs 0x6501/0x6502, the existing 1024-dispatch limit,
and a 12288-byte mapped EXE. It runs under `win32-d3d12-blend-self-test`, and
the corresponding smoke gate requires its completion marker and both normal
exits in addition to the existing graphics gates. `main` remains at 57ddeba;
this section follows the separate front/back stencil development branch.

Public contracts:
https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-id3d12graphicscommandlist-copytextureregion
and https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ns-d3d12-d3d12_texture_copy_location .

## Buffer/texture upload and readback footprints

The same public CopyTextureRegion slot now accepts a placed-buffer footprint
on one side and a 32x32 RGBA8 texture subresource on the other. It supports
both buffer-to-texture uploads and texture-to-buffer readback. Texture-to-texture
copies retain their previous behavior; two footprint/buffer locations are
rejected. The initial footprint proof used private checked buffer diagnostics for CPU
initialization and inspection. The mapping section below adds UPLOAD/READBACK
heap types and Map/Unmap; hardware DMA remains unimplemented.

The location's published x64 union is parsed as follows:

| Byte offset | Footprint field |
| --- | --- |
| 0 | Live task-owned buffer resource |
| 8 | Location type 1, PLACED_FOOTPRINT |
| 16 | 64-bit buffer offset, aligned to 512 bytes |
| 24 | Format 28, RGBA8_UNORM |
| 28, 32 | Width and height, each 1–32 texels |
| 36 | Depth, exactly 1 |
| 40 | Nonzero row pitch, a multiple of 256 bytes and at least width × 4 |

Padding bytes are ignored. The footprint must fit the live buffer through its
last actual texel: `offset + row_pitch * (height - 1) + width * 4 <= buffer_size`,
using checked arithmetic. Unused trailing padding after the final row is not
required; this was qualified with the layout-query section below. The fixed
4096-byte buffer limit remains in place; larger textures must transfer bounded
tiles. A full 32x32 footprint with 256-byte rows does not fit one such buffer
and is rejected rather than truncated. Unknown formats,
3D footprints, invalid alignment, zero dimensions, oversized spans and integer
overflow fail closed.

Source boxes and destination offsets are expressed in texels on both sides.
A null source box selects the source location's complete dimensions, including
an 8x8 footprint rather than the full texture size. Region validation checks
both source dimensions and destination extent. Row copies use each location's
own offset and pitch. Only copied pixel bytes change: buffer prefixes, row
padding, suffixes and pixels outside the destination region are preserved.

Buffer COMMON state can promote to COPY_SOURCE or COPY_DEST within a submission,
and buffer state decays at its boundary, matching the existing buffer backend.
Textures still require explicit COPY_SOURCE/COPY_DEST transitions and retain
those states across submissions. Conflicting buffer use requires a transition.
An upload followed by transitions and readback in one list observes the staged
uploaded pixels, without an intermediate commit. Metadata and resource
generations are captured during recording; caller descriptor edits cannot
redirect work. Contents are copied at execution. Stale resources, incompatible
states or a late invalid transition reject the entire list without changing
buffer/texture bytes, persistent texture states, depth or stencil.

Qualification completed locally:

- 47 hosted tests. New coverage includes 54 upload/readback layout combinations
  across offsets, pitches and dimensions; partial source/destination origins;
  complete-buffer guard/padding checks; malformed layout, overflow and bounds
  refusal; same-list upload/readback visibility and stale/late-error rollback.
- Reproducible PE/parser validation builds the new original `d3dfootprint.exe`.
  Release UEFI compilation and the combined native QEMU graphics gate pass.
- Both isolated native footprint clients check a unique 8x8 pitched upload at a
  nonzero texture destination, a cropped readback with different source and
  destination offsets, a same-list upload/readback chain, and a rejected
  submission after a valid pending upload. They verify all 1024 texture pixels
  after each relevant phase and all 4096 buffer bytes after readback, chaining
  and rollback, including every padding and guard byte. They also mutate
  recorded descriptors to verify ownership and check deferred visibility.
  All existing depth, stencil, culling, front/back, blend and texture-copy
  clients pass in the same native gate.

The new native pair uses IDs 0x6601/0x6602, the ordinary 1024-dispatch allowance
and a 12288-byte mapped EXE. The gate requires its explicit upload/readback
completion marker and both normal exits. No standard feature-level or physical
GPU capability is advertised.

Public layout contracts:
https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ns-d3d12-d3d12_placed_subresource_footprint
and https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ns-d3d12-d3d12_subresource_footprint .

## Automatic footprint-layout queries

The public ID3D12Device::GetCopyableFootprints slot (38, byte offset 304) now
returns a bounded single-subresource layout without allocating resources or
modifying pipeline, list or device state. The original Win64 thunk handles all
nine arguments, including the five trailing stack parameters.

Supported descriptions are 2D RGBA8_UNORM, width/height 1–32, one array slice,
one mip, one sample with zero quality, UNKNOWN layout, alignment 0 or 65536,
and flags 0 or ALLOW_RENDER_TARGET. BaseOffset must be 512-byte aligned. The
first/count range must lie within the sole subresource; count 0 and optional
null outputs are supported. Other formats, buffer descriptions, multisampling,
mips/arrays and unknown flags remain unsupported by this bounded query.

| Output | Value |
| --- | --- |
| Layout Offset | BaseOffset |
| Layout Format / Width / Height / Depth | RGBA8 / requested width / requested height / 1 |
| Layout RowPitch | 256 bytes |
| NumRows | Requested height |
| RowSizeInBytes | Width × 4, excluding row padding |
| TotalBytes | `(height - 1) * 256 + width * 4`, excluding BaseOffset |

The complete buffer extent is therefore `BaseOffset + TotalBytes`. Overflow
is rejected. For example, an 8x8 query at base 512 returns total 1824 and needs
2336 bytes of buffer backing, not 2560. Transfer validation now accepts that
exact last-texel extent without requiring unused padding after the last row.
A 32x32 query returns 8064 bytes even though the current committed-buffer limit
is 4096: the query reports metadata and does not imply the allocation exists.

Each output is optional. Valid zero-count queries report zero total and leave
array outputs untouched. Invalid/unsupported descriptions or ranges write
UINT64_MAX to a valid total-size output while leaving layout/row outputs
unchanged; they do not remove the device. Unreadable input pointers, unwritable
outputs, address overflow and overlapping output regions are rejected before
any output writes. Inputs are snapshotted, all requested output spans are
prevalidated, and no caller addresses are retained. The internal error result
is not an HRESULT return from the public void method.

Qualification completed locally:

- 51 hosted graphics/object tests. The query tests cover all 1024 dimension
  combinations at three base offsets, all optional-output combinations,
  zero counts, descriptor/range rejection, output alias/pointer refusal,
  alignment/overflow, sentinels and exact-minimum-size upload/readback.
- Reproducible PE/parser validation builds the original `d3dlayout.exe`;
  release UEFI build and combined native QEMU graphics gate pass.
- Both isolated native clients call the actual public vtable slot, verify an
  8x8/base-512 layout, a size-only 32x32 query, invalid-description sentinel
  and zero-count query. They create a 2336-byte buffer from the returned
  offset/total, use the returned footprint for a unique pixel upload, query a
  new readback placement, and verify every texture pixel and all 2336 buffer
  bytes, including the exact last row and untouched padding. Existing graphics
  clients also pass.

The native pair uses IDs 0x6701/0x6702, the normal 1024-dispatch allowance and
12288-byte mapped EXE. Completion requires its dedicated marker and both normal
exits in the combined gate. Mapped heap support is described below; physical GPU acceleration remains
subsequent work.

Public contract:
https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-id3d12device-getcopyablefootprints .
The last-row byte convention and BaseOffset-independent total also follow the
published DirectX-Headers resource-helper layout calculation:
https://github.com/microsoft/DirectX-Headers/blob/main/include/directx/d3dx12_resource_helpers.h .

## CPU heap types and standard buffer Map/Unmap

The committed-buffer constructor now supports DEFAULT (1), UPLOAD (2) and
READBACK (3) heap types with validated initial states and accurate
GetHeapProperties output. The published CreateCommittedResource thunk preserves
heap flags, initial state, clear pointer, IID and output instead of treating
nonzero states as unsupported descriptor input.

| Heap | Required initial and subsequent state | CPU Map |
| --- | --- | --- |
| DEFAULT | COMMON initially; existing transition/promotion rules | Rejected |
| UPLOAD | GENERIC_READ, 0xAC3, fixed | Supported |
| READBACK | COPY_DEST, 0x400, fixed | Supported |

CPU heap types support row-major buffers of 1–4096 bytes, zero heap flags, null
clear value, abstract CPU/memory-pool properties and single-node masks. CPU-heap
textures, CUSTOM/GPU_UPLOAD heap types and other property combinations remain
unsupported. UPLOAD can supply buffer and texture copies; READBACK can receive
them. Attempts to change either fixed state reject the submission. DEFAULT
buffer decay and texture-state persistence retain their original behavior.

Resource Map and Unmap use public vtable slots 8 and 9. Only subresource zero
is admitted. Read/written range hints are optional; a nonempty range must fit
the buffer. End <= Begin denotes no access, and pointers returned by Map are
never shifted by the range. Null ppData is supported. Nested calls are counted
and return the same pointer while the mapping remains live. Written-range
hints do not filter actual writes. Invalid arguments preserve an existing map.

Pointers identify real task-private user pages, not kernel backing or synthetic
GPU tokens. Each task has two reserved mapping frames at disjoint 64KiB-spaced
virtual slots, with RW/user/NX permissions and unmapped surrounding pages.
Backing and unused page tails are zero-initialized. CPU and kernel views are
reconciled at API boundaries: persistent upload writes are consumed before
submission, and successful synchronous command execution publishes readback
bytes before returning. Nested Map never overwrites newer CPU data. A rejected
submission leaves readback data unchanged; existing CPU writes remain visible.
This is the original synchronous software backend, without physical GPU DMA
or hardware write-combine/cache-policy claims.

The last Unmap revokes the user PTE and clears its complete physical frame,
while preserving buffer contents for a later map. Resource destruction revokes
all nested mappings. Task exit or contained fault also revokes remaining views
before resetting graphics state; cleanup verifies no mapped user pages remain.
Recreation zeroes backing and uses a new resource generation. Page aliases in
different tasks refer to different physical frames. Map's page granularity does
not authorize application access beyond the resource's logical byte size.

Qualification completed locally:

- 57 hosted tests, including CPU heap/state creation, returned properties,
  default-map refusal, nested/null mapping, range validation, unoffset pointers,
  hint-independent writes, persistent copy visibility, rejected-transition
  rollback, release/recreation zeroing, forced cleanup and task isolation.
  A mapped upload-to-texture-to-readback test verifies CPU heap states and
  frame reuse through the existing footprint path.
- Reproducible PE/parser validation builds the original `d3dmap.exe`; release
  graphics UEFI and baseline builds pass, followed by the combined QEMU gate.
- Both native clients create real UPLOAD/READBACK resources and use public Map,
  Unmap, GetHeapProperties and copy/fence methods. They write PID-specific data
  directly through mapped pointers, verify two persistent fenced submissions,
  nested/unoffset/null maps, and unchanged readback after a late forbidden
  heap transition. One client explicitly unmaps/releases and verifies checked
  reads from revoked pointers fail. The other deliberately exits with both
  mappings live, exercising forced page teardown without affecting its peer.
  All prior graphics clients pass with the new creation thunk and page manager.

The mapping pair uses IDs 0x6801/0x6802, the ordinary 1024-dispatch allowance
and a 12288-byte mapped EXE. The combined gate requires its dedicated marker,
both normal exits and verified empty graphics mappings. Standard device
creation/feature-level support and physical GPU acceleration remain future work.

Public contracts:
https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-id3d12resource-map
and https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ne-d3d12-d3d12_heap_type .

## Three simultaneous graphics resources (staging)

The private pool now admits three 4096-byte buffers or 32x32 RGBA8 textures
in addition to the separate depth resource. A third immutable COM identity
is appended after the existing object identities. Allocation fails closed
when all three slots are live. Generation-checked synthetic address intervals
are spaced by 16 KiB; each slot occupies at most 4 KiB. Recorded copies and
draws explicitly select their source/destination slot, preserving complete
submission rollback. Each task reserves three disjoint 4 KiB RW/user/NX
mapping frames, separated by 64 KiB in virtual memory, with zeroing and
revocation on release/exit.

New hosted and native footprint tests exercise a live upload, texture and
readback together. The hosted test also checks capacity exhaustion, same-list
visibility, stale destination rollback and cleanup. These changes are staged;
compile, hosted tests and native qualification are not yet verified. Earlier
sections describe historical two-slot implementations and their test results.

## Two-page buffers and full pitched texture transfer (staging)

The bounded committed-buffer maximum is now 8192 bytes. The original 32x32
RGBA8 texture keeps a logical 4096-byte tight backing, and a full pitched
transfer occupies 8064 bytes at offset zero (8192 with final-row padding).
The three resource slots reserve two independent physical frames each, with
64 KiB virtual spacing. A short mapping exposes one page, a longer mapping
two; all reserved entries are checked before mapping or revocation. Full-page
zeroing on release and user/RW/NX permissions remain mandatory. Graphics
copies validate their complete range in 4096-byte chunks, preserving the
generic user-copy cap and the existing 4096-byte diagnostic transfer limit.
Synthetic GPU tokens now reserve 8192 bytes per slot and 32768 per generation.
Rasterization and clear operations remain restricted to the logical image.

A new hosted regression covers the complete pitched texture, exact-size
readback, capacity rejection and teardown. The native footprint pair checks
both mapped pages and every pixel/padding word. These are staged changes;
compilation and native qualification are pending.

## Variable-size copy-only RGBA8 textures (staging)

The preceding cumulative 8192-byte/three-resource section passed GitHub CI
run 206 (47816773529), including the final combined QEMU gate, at `b9e660d`.

New DEFAULT RGBA8_UNORM textures without ALLOW_RENDER_TARGET may be 1–32
texels independently in each dimension, one mip/array/sample. Storage is
width × height × 4 bytes with tight row pitch. ALLOW_RENDER_TARGET remains
restricted to 32x32. Copy-only textures cannot enter RENDER_TARGET state,
create an RTV, or be mapped. Texture and placed-buffer copies use independent
pitches and the actual source/destination dimensions, including null source
boxes, partial crops and edge checks. Generation checks, whole-list rollback
and existing fixed CPU heap states remain in force. Layout-query metadata may
still describe layouts for resources beyond current render-target support.

Hosted cases cover creation limits, copy-only refusal, a 13x7 upload and
9x5 cropped copy/readback chain, guard bytes and late-state rollback. Both
native footprint clients add a 13x7 mapped round trip to the existing 32x32
round trip. New qualification is pending.

## Additional copy-only color formats (staging)

Variable-size RGBA8 work passed CI run 207 (47818421222) at `78e8ae1`.
The new section accepts four explicit uncompressed single-plane color
formats: RGBA8_UNORM (28), BGRA8_UNORM (87), RG8_UNORM (49) and R8_UNORM
(61). Tight backing size and copy offsets use 4, 4, 2 and 1 byte per texel
respectively. Placed footprints keep 256-byte pitch and 512-byte offset
alignment; GetCopyableFootprints returns the actual format and row byte count.
Copies require identical formats; no swizzling or format conversion occurs.
Only 32x32 RGBA8 remains eligible for the existing render-target pipeline.
New hosted tests exercise all four formats, guard bytes and refusal paths.
Native probes cover five full mapped round trips per process. Qualification
of the new section is pending.

## Shared graphics mapping frame pool (staging)

A task reserves eight physical mapping frames at preparation (32 KiB total).
Each resource can lease one through four frames (up to 16 KiB), selected
independently of physical contiguity, and receives a contiguous virtual
mapping inside its existing guarded 64 KiB slot. Leases are exclusive;
exhaustion fails without changing existing leases or publishing a pointer.
Unmap/release validates all entries before revocation, zeroes leased frames,
and returns them to the pool. No kernel frame allocation occurs at syscall
time. Two maximum-size resources can be mapped simultaneously; a third
mapping must fit the remaining page budget. Kernel transactional backing
arrays remain bounded and inline; this is not a general-purpose GPU heap.
Synthetic GPU addresses reserve 16 KiB per resource, 64 KiB per generation.
Existing 32x32 render-target and copy-only format limits are unchanged.

Hosted regressions cover fragmentation, exhaustion, failed-map retry,
16 KiB buffer copies, range boundaries, zeroed reuse and peer isolation.
Native footprint probes use four-page uploads/readbacks at offset 8192;
the first case also exhausts the pool, releases a lease and verifies a
fresh zeroed mapping without changing the other resource's readback.
Qualification pending on the new branch.

## 64x64 copy-only textures (staging)

The cumulative graphics-page-pool build at `fae8afd` passed all 74 steps
of CI run 213 (47823344576), including both native QEMU jobs, and was
fast-forwarded to main. The opt-in graphics qualification stack is 4 MiB;
the normal bootstrap stack remains unchanged.

This branch expands independent copy-only dimensions from 1..32 to 1..64
for RGBA8, BGRA8, RG8 and R8. The largest texture occupies 16 KiB of tight
storage. Copy region validation is separate from the 32x32 raster domain.
Placed footprints retain 256-byte pitch alignment and 512-byte placement
alignment, with full-span buffer validation and identical-format copies.
Render and depth targets remain restricted to 32x32; general GPU support
is not advertised. Hosted tests cover all formats at maximum dimensions,
footprints, out-of-range placement, and the protected 16 KiB mapped round
trip. Native clients exercise nine cases, including four 64x64 textures.
Qualification pending until both focused and complete CI jobs succeed.

## Supervisor-owned graphics context storage (staging)

The larger texture branch at `85cf6e9` passed focused native QEMU
qualification (run 214, 47825474343). The full suite must still pass.

The new branch places each experimental D3D12 context in a dedicated,
page-aligned span of writable conventional physical memory rather than
embedding its large resource arrays in every Task stack record. Frame
selection uses a private allocator cursor, skips the framebuffer and
commits the cursor only on success. The typed owner is unique, remains
supervisor-only, and scrubs the whole span on drop. The native scheduler
checks peer spans do not overlap, neither is readable via guest pointers,
and every word is zero after retirement before rewinding its checkpoint.
Hosted tests verify span alignment, exclusion, overflow and drop scrubbing.

The 16 KiB per-resource bound and three slots remain. This milestone
moves committed resource storage off the task stack but does not yet
implement independent variable-size resource allocations or replace the
inline transactional submission snapshot. Normal kernel stack sizing is
unchanged. Qualification pending.

## Variable-sized graphics backing and transaction bank (staging)

The owned backing branch passed focused native QEMU run 215 (47826090257).
The complete OS regression suite is still required.

Each D3D12 context now owns two supervisor-only 48 KiB banks: committed
resource storage and transactional scratch. A resource reserves only its
page-rounded logical size (one through four 4 KiB pages), not a dedicated
16 KiB inline array. Slot identity and generation-tagged synthetic addresses
remain independent of backing offsets. Final release scrubs the span and
compacts the remaining live spans without changing guest mappings or data.
The bounded three-slot allocation budget is unchanged. No physical GPU
memory is exposed or allocated.

Submission stages only leased spans in the supervisor scratch bank. On
success, committed storage is updated; on failure, committed bytes and
resource state remain unchanged. Scratch is scrubbed in either case.
Depth and stencil snapshots are still small stack arrays. Hosted regressions
exercise sizing, relocation, zeroed reuse, generation checks and scratch
retirement; the existing native PE probes continue checking mapped uploads,
readbacks and independent process lifetime. Full qualification pending.

## Eight-page graphics resources (staging)

The 64x64 texture implementation at `85cf6e9` passed both jobs in run 214
(74 steps) and was fast-forwarded to main. The variable-backing implementation
passed focused native QEMU qualification in run 216 (47826890355); full
regression qualification is still required.

This milestone doubles the experimental per-resource limit from 16 KiB to
32 KiB. Each context has 24-page committed and scratch banks (96 KiB each)
and a 16-page CPU mapping pool. Resource backing ownership masks are 32 bits;
the synthetic address stride reserves 32 KiB per slot and 128 KiB per
generation. Three logical resource slots and the 64 KiB guarded user virtual
mapping stride remain unchanged. Texture dimensions remain 64x64 copy-only
and 32x32 render-target. This remains a bounded software implementation.

Hosted tests verify eight-page mapping, allocation exhaustion, full 32 KiB
copy and zeroed reuse. Native PE tests transfer textures into the upper
16 KiB of 32 KiB mapped buffers, verify every byte including padding, and
exercise pool exhaustion and protected peer retention. Qualification pending.

## 128-texel copy-only dimensions (staging)

The 32 KiB eight-page resource milestone passed focused native QEMU run 217
(47827327019). Full regression qualification is still required.

Copy-only dimensions now range independently from 1 to 128, subject to the
32 KiB tight resource size budget. RGBA8/BGRA8 support up to 128x64 or 64x128;
RG8 and R8 support 128x128. Public GetCopyableFootprints rounds row bytes up
to a 256-byte multiple, allowing 512-byte row pitches for wider four-byte
formats. The final row excludes trailing padding; a placed footprint must
fit the actual destination buffer. Rendering and depth remain 32x32.
Hosted tests verify full eight-page transfers, a 65-texel width with row
padding, exact queried pitches and bounds. Native PE clients exercise 13
texture cases and compare every readback byte. Qualification pending.

## DirectX shader container inspection (staging)

An independent, allocation-free Rust parser recognizes DXBC envelopes,
DXIL shader model 6 headers, and legacy shader-model 4/5 token containers.
It rejects malformed lengths, offset tables, overlapping/duplicate parts,
and out-of-range DXIL bitcode. The inspection budget is 1 MiB and 32 parts;
unknown ancillary parts are reported rather than interpreted. The parser
neither authenticates container hashes nor validates LLVM instructions,
metadata, signatures, or GPU executable semantics. Synthetic structural
fixtures are not compiler-generated executable shaders. Standard shader
execution and public pipeline creation remain unsupported.

Reference format: https://github.com/microsoft/DirectXShaderCompiler/blob/main/include/dxc/DxilContainer/DxilContainer.h
and https://github.com/microsoft/DirectXShaderCompiler/blob/main/docs/DXIL.rst .
Build the offline inspector with `rustc --edition=2024 scripts/shader_inspect.rs -o shader-inspect`,
then run `./shader-inspect FILE`. Native graphics gates require a successful
structural probe and malformed-range refusal; hosted tests include truncation,
corruption, legacy token recognition and part ordering. Qualification pending.

Next: compiler-produced shader fixtures, bounded LLVM bitstream decoding,
semantic and signature validation, then a qualified execution subset.

## Bounded LLVM bitstream decoder (staging)

Shader-container focused native run 223 (47829868961) passed all eleven steps;
full regression remains pending. This branch adds a separate bitstream layer
for LLVM records, not an LLVM IR interpreter or shader runtime.

The decoder reads nested blocks, bounded fixed and VBR integers, literal
operands, local and BLOCKINFO-inherited abbreviations, arrays, Char6 fields
and aligned blobs. It exposes record code, enclosing block ID, decoded
operands and optional blob to a visitor. Output is provisional until the
entire stream passes structural checks. Limits include 1 MiB input, 12 nested
levels, 32 local abbreviations, 96 inherited definitions, 24 abbreviation
operands, 4096 values per record, and bounded aggregate counts. Exactly one
top-level module is required. Malformed widths, overflowing VBR fields,
truncation, invalid IDs and out-of-range blocks are rejected.

Reference: https://llvm.org/docs/BitCodeFormat.html . The offline inspector
now decodes DXIL payloads or raw LLVM bitcode with `--bitcode`. CI compiles
a small original HLSL function with Clang's DXIL-targeted frontend and
inspects its LLVM bitcode. This input is not a DXC-validated executable
shader. Native tests decode a minimal synthetic module and reject an
oversized block. Hosted tests exercise abbreviation inheritance, arrays,
Char6, blobs, truncations, mutation, nesting and operand budgets. No standard
shader semantics, authentication, or hardware execution is claimed.

Next: qualify this decoder, add compiler-produced DXIL containers, interpret
module/type/function/metadata records and validate a limited shader IR.

## LLVM module and shader IR inventory (staging)

The corrected bitstream decoder at `da58341` passed all eleven focused
steps in run 227 (47831672325); full OS regression is still running.

The record decoder now emits explicit block entry and exit events while
retaining its existing record-only visitor. The new module inventory
counts type entries, scalar/pointer/vector/function type classes, module
function records, function bodies, declared basic blocks, selected
instruction-record categories, constants and metadata. It checks type
count consistency, function-body declaration ordering and resource budgets.
DirectX named metadata strings are recognized, not resolved or trusted.
Unknown instruction records are counted rather than executed.

The offline shader inspector reports this inventory for compiled LLVM
bitcode and DXIL payloads. CI exercises the inventory tests and the
Clang-generated original HLSL sample. This is not yet typed SSA decoding,
control-flow validation, DXIL semantic validation or shader execution.
Reference: https://llvm.org/docs/BitCodeFormat.html and
https://llvm.org/doxygen/LLVMBitCodes_8h_source.html .

Next: bounded type descriptors, function signature and value-ID resolution.
