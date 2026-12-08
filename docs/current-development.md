# Current development handoff

Main is `527734d` (fully qualified container parser). Continue on `dev/win32-d3d12-dxil-ir-staging` based on `da58341`.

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

## Bounded shader type and function-signature resolution (staging)

Run 230 passed all 11 focused steps for the module inventory; its full
regression is still running. The new branch adds a separate type table with
512 entries, 32 references per type and 256 function records. It recognizes
scalar, pointer, array, vector, struct and function descriptors, checks
reference bounds after the complete table is available (including forward
references), and resolves legacy typed-pointer or direct function signatures.
Module versions 0 through 2 are recognized; version 2 function records
include a string table prefix. Unknown type encodings are rejected rather
than interpreted. Hosted tests exercise both function-record layouts and
invalid references/signatures. The offline inspector prints the resolved
signature references. No ABI layout, SSA operands, control flow, or executable
shader semantics are validated by this layer.

Next: qualified value-ID resolution and a small typed arithmetic subset.

## Restricted scalar LLVM arithmetic evaluator (staging)

Main advanced to `da58341` after all 77 steps in run 227 passed. Type and
signature resolution passed the eleven-step focused gate in run 232;
full regression remains pending.

This milestone adds a deliberately restricted offline CPU evaluator for
one nonvariadic, attribute-free, straight-line LLVM integer function.
It resolves backward relative value IDs, bounds argument and instruction
counts, and evaluates wrapping add/subtract/multiply and bitwise AND/OR/XOR
on homogeneous i8/i16/i32/i64 values. Globals, constants, calls, memory,
branches, unsupported records and arithmetic flags are refused. There is
no JIT or native machine-code execution. The evaluator is not connected to
D3D12 pipeline creation or a GPU. It is not general LLVM/DXIL validation.

CI compiles an original hand-written LLVM IR fixture and tests the offline
inspector's explicit `--eval-integer` mode against known normal and wrapping
results, invalid argument widths, and an unsupported floating-point input.
Hosted qualification is pending. Next: validate constants and extend typed
scalar arithmetic only after these checks pass.

## Local constants and finite scalar floating point (staging)

Main advanced to `1cac558` after the module inventory and type resolver
both completed their full 77-step qualification runs (230 and 232).
The integer evaluator's first real compiler fixture was refused because
Clang emits module-level operand-bundle and metadata-kind dictionaries.
The corrected evaluator passed focused run 237, including actual compiler
bitcode results 12 and 3, 15 shader tests and 69 graphics tests. Full
qualification remains pending.

The new branch permits one function-local constants block before any
instructions. It resolves sign-rotated integer literals, typed zero and
finite IEEE binary32 literals; local constants occupy their proper relative
SSA value IDs. Homogeneous scalar f32 addition, subtraction and multiplication
are supported in the offline CPU evaluator. Nonfinite inputs and results,
fast-math flags, unsupported types, globals, calls and memory remain refused.
Explicit `--eval-f32` and `--eval-integer` modes cannot be interchanged.
Compiler-assembled fixture gates check signed integer wraparound and f32
results. An older refusal test assumed all constant blocks were unsupported;
it now verifies global/invalid constants and repeated blocks are refused.
The revised qualification is pending. This is not a public D3D12 shader
pipeline or hardware shader execution.

## Fixed-vector arithmetic (staging)

The corrected scalar constants and binary32 implementation passed the eleven-step focused gate in run 240 (47834061648). Full OS regression is still running.

The offline evaluator now accepts homogeneous fixed vectors of two through four lanes. Each lane uses the existing bounded scalar evaluator, with argument-major flattened inputs, finite floating-point checks and modulo integer arithmetic. A failed lane prevents any result from being returned. Vector constants are restricted to whole-vector zero. Scalable vectors, mixed types, lane insertion/extraction, shuffles, memory access and calls remain unsupported. Compiler-assembled vector fixtures check four-lane f32 addition/multiplication, two-lane i8 wraparound, invalid lane counts and nonfinite input refusal. Qualification pending. This remains an offline CPU evaluator, not a D3D12 pipeline or GPU shader runtime.

Next: qualify vector arithmetic and add typed lane extraction/insertion with explicit index bounds.

## Typed vector lane operations (staging)

Main advanced to `8d0e875` after the scalar, constant and fixed-vector milestones passed their complete 77-step qualification runs (237, 240, 242). This branch replaces the homogeneous per-lane evaluator with bounded per-SSA-value shapes and four-lane storage. It accepts mixed scalar/vector arguments of the supported numeric types, resolves each operand shape, and implements extractelement and insertelement for previously defined operands. Integer indices are checked before accessing a lane; failures return no partial output. Return shape and binary operand compatibility are checked. Compiler-generated fixtures exercise extraction, insertion, scalar/vector chains, constant indices and invalid dynamic indices. The CLI parses arguments according to each resolved argument type. Cross-lane shuffles, branches, calls, memory, actual DXIL pipeline integration and GPU execution remain unsupported. Qualification pending.

## Constant vector shuffles (staging)

Main advanced to `2d6ae93` after all 77 checks in run 245 passed. The evaluator now stores complete bounded vector constants, accepts integer data vectors and backward-referenced scalar aggregate constants, and decodes shufflevector using a compile-time i32 mask. Inputs must have matching element types and lane counts. Output width may differ from input width (two through four lanes). Each selector must be within the concatenated source vectors; dynamic, undefined, poison, and out-of-range masks are rejected. Compiler-assembled fixtures cover widening and narrowing across two vectors and poison-mask rejection. The existing offline CPU evaluator is not integrated into public D3D12 pipelines. Full qualification pending.

Next: typed comparisons and select, followed by bounded control-flow validation.

## Typed comparisons and conditional selection (staging)

This milestone adds LLVM CMP2 and VSELECT record handling for previously defined operands. Comparisons cover signed and unsigned integers, equality, and finite f32 values; scalar or vector i1 results are tracked as distinct typed SSA values. Selection requires matching alternative shapes and either a scalar i1 condition or a vector i1 condition of the same width. Nonfinite values remain unsupported; comparisons do not implement general IEEE NaN handling. Compiler-assembled fixtures exercise signed i8 maximum, per-lane f32 minimum and scalar-controlled vector selection, including invalid boolean input rejection. Existing arithmetic remains bounded and side-effect-free. No branch, loop, call, memory access, DXIL shader-stage semantics or public D3D12 pipeline execution is enabled. Full qualification is pending, including the preceding shuffle milestone. Reference: LLVM public bitcode record definitions (LLVMBitCodes.h).

Next: validate the preceding qualification runs and introduce bounded basic-block execution with explicit terminators.

## Forward-only control flow (staging)

Main advanced to `a27c230` after both shuffle and comparison/select runs 247 and 249 passed all 77 checks each. The new evaluator supports up to 16 reachable basic blocks, each ending in a typed return, unconditional forward jump or scalar-i1 conditional forward branch. It executes only the selected path. Backward edges, unreachable blocks, missing terminators, and cross-branch non-dominating value references are refused. Entry definitions, arguments and constants may be used in all reachable blocks; other instruction definitions are currently restricted to their own block. The instruction and value limits remain 128 and 256. Compiler-assembled fixtures cover both branches, an unconditional jump using an entry definition, and loop refusal. Phi nodes, loops, calls, memory, DXIL stage semantics and GPU integration remain unsupported. Qualification pending.

Next: predecessor-aware phi nodes and dominance checking, then explicitly budgeted loop support.

## Forward control-flow joins and SSA dominance (staging)

Run 251 passed all eleven focused verification steps for forward-only branches; full regression is still running. The new evaluator computes predecessor sets and dominator masks over its bounded forward-only CFG. Definitions in dominating blocks can be used in downstream blocks. Phi records at the start of a nonentry block require exactly one typed, available incoming value for each predecessor. Signed-relative phi encodings are accepted only for previously defined values. Execution selects the incoming value using the actual preceding block. Duplicate edges, missing predecessors, non-dominating definitions, misplaced phi nodes, and backwards edges are rejected. Fixtures cover multiple phi nodes, both paths of a diamond join and downstream use of a nonentry dominating definition. Qualification pending. Loop-carried values, backward edges, memory, calls and public D3D12 shader execution remain unsupported.

Next: qualify this milestone, then extend CFG validation to cyclic graphs and implement bounded loop execution with simultaneous phi assignment.

## Bounded cyclic control flow (staging)

The predecessor/phi milestone (47861961095) passed its eleven-step focused gate; full regressions for both branches and phi are still running. The evaluator now accepts cycles between nonentry blocks, computes reachability and dominators after the complete graph has been decoded, and validates normal operand availability and every incoming phi edge. Signed-relative forward phi references are resolved against the complete typed value table. Phi operands are snapshotted together before any phi result is written. Each evaluation is capped at 4096 block visits and 65536 instruction/terminator steps, with a deterministic Budget error and no partial result on exhaustion. Fixtures cover accumulated loop-carried values, simultaneous swapping, finite exit and deliberate nontermination. Entry backedges, duplicate edges, unreachable blocks, calls, memory, general DXIL validation and D3D12 pipeline integration are still unsupported. New loop qualification pending.

Next: inspect compiler fixture qualification and prepare restricted shader-stage I/O integration.

## Private float4 stage I/O (staging)

Main advanced to `07c1041` after runs 47861400289, 47861961095 and 47862503934 each passed 77 checks. This branch connects the bounded LLVM evaluator to a private float4 register ABI with one or two input registers and one float4 output. Explicit vertex-position and pixel-RGBA8 adapters check role, shape, finite values, and exact register count. Pixel conversion clamps each channel to [0,1] and rounds to the nearest 8-bit value using the private adapter's rule. No partial result is published on error. A 68-byte independently encoded LLVM fixture exercises the complete parser, evaluator and adapter in the native graphics boot path. Hosted tests additionally exercise the compiler-assembled float4 fixture, role mismatch, malformed inputs and overflow. The two combined native graphics smoke modes require the new success marker. This is a private software ABI, not public DXIL signature binding, D3D12 pipeline acceptance or hardware GPU execution. Qualification pending.

Next: inspect the native stage qualification and integrate the private shader adapter into transactional software draw operations.

## Private programmable software triangle (staging)

Run 257 (47866662899) passed all 77 checks, including native QEMU stage I/O qualification; the private stage adapter is on main at `cb60b64`. The software reference device now has a separate transactional programmed-triangle submission. It invokes a two-register vertex program for each of three vertices, validates finite grid-aligned clip-space output (w=1, z in [0,1]), then rasterizes into a private 32x32 scratch target. Covered pixels invoke a two-register pixel program with normalized screen coordinates and a uniform register; the RGB channels are converted to the existing reference target format. Only successful completion commits pixels and fence. The draw is restricted to single-basic-block programs with at most 128 instructions, three vertex invocations and at most 1024 pixel invocations. The original bytecode fixtures check translated geometry, exact per-pixel colors, late floating-point overflow rollback, stage-role and target-state rejection. Both native combined graphics smoke modes require the programmed draw marker. Hosted and native qualification remain pending. This is a private reference path, not public D3D12 shader binding, actual DXIL signature semantics, interpolation, clipping, depth/blend integration, physical display scanout or GPU execution.

Next: qualify the draw path, then connect the private programmed output to the existing presentation or D3D12 object path with explicit resource lifetime and transactional state guarantees.

## Private programmed RGBA8 target bridge (staging)

The software programmed draw passed the eleven-step focused native/hosted graphics gate in run 261 (47872646238). Full regression was still running when this branch was prepared. The reference rasterizer now shares its bounded programmed triangle core with a supervisor-only bridge to the experimental D3D12 object backing. It validates live resource generation, exact 32x32 RGBA8 render target shape, default heap, render-target state, no mapping, and an idle command list. Rendering is staged in a private pixel array and only a successful draw commits RGBA bytes and advances the submission sequence. Alpha is preserved in the D3D12 resource path. The qualification checks the complete target image, rejected stale/released targets, incorrect state and late arithmetic failure without modifying committed bytes or sequence. Hosted and native smoke gates require the new qualification. This does not expose guest-accessible programmable pipelines, standard DXIL shader binding, a public D3D12 device, or physical GPU execution. Next: qualified command recording, pipeline lifetime and shader-produced presentation.

## Private programmable command lifecycle (staging)

An exclusive supervisor session now owns one compiled vertex/pixel pipeline and a bounded four-command list. Pipeline creation is transactional, and each recorded draw snapshots its generation and numeric inputs. Closing and executing the list preflights resource and pipeline generations; clear/draw operations modify private scratch pixels and commit the entire image plus submission sequence only on success. Released/replaced pipelines, invalid targets, duplicate submission and shader overflow are refused. Capture requires the exact completed sequence and copies the committed RGBA8 image. Hosted and native tests cover late failure rollback, stale pipeline and target generations, and every captured pixel. This separate supervisor path is not exposed through guest COM calls, standard D3D12 pipeline descriptors, or physical GPU execution. Qualification pending. Next: connect this private captured output to independently checked virtual display scanout.

## Programmable shader output on virtual scanout (staging)

Runs 47874268952 and 47874723901 each passed the full 77-step validation; main advanced to `01c58c6`. This branch preserves the actual RGBA8 image captured from the successful private recorded programmable command list and transfers it through the existing virtio 2D scanout after the original PE draw frame(s). The 32x32 source is independently checked including alpha; the existing BGRX transport expands it to 64x64 using nearest-neighbor replication and checks every RGB pixel via a separate QEMU screenshot oracle. The existing first and second PE frames are still checked; the presentation and frames modes now require two and three acknowledged captures respectively. Fenced transfer/flush precedes each capture and backing is retained until scanout disable and device quiescence. No guest-controlled shader submission, public D3D12 shader semantics or physical GPU acceleration is claimed. Qualification pending.

Next: qualify virtual presentation, then establish a bounded private guest programmable pipeline descriptor and submission path.

## Private guest programmable shader ABI (staging)

Private operations 171 and 172 enter the existing task-local D3D12 dispatcher. The SVSHDR01 descriptor supplies two separately bounded bytecode spans (1–1024 bytes each). Creation validates the restricted two-register float4 vertex/pixel ABI, requires single-block programs and copies both blobs into supervisor-owned storage. The pipeline occupies the existing generation-tagged PSO slot and is discarded on final release; legacy fixed-function draw recording rejects this pipeline. Programmed draw recording snapshots three float4 positions and two uniform registers (80 bytes), verifies finite inputs and the live target/pipeline generation, and allows at most four programmed draws per command list. Execution validates state and generation again, uses existing transactional backing and commits only on complete success. Hosted dispatcher tests exercise post-record user-memory mutation, complete RGBA8 readback and released-pipeline rejection. No standard Windows shader descriptor or standard DXIL shader semantics are implemented; an actual ring-3 PE fixture invoking these new operations is still needed. Native regression and hosted qualification pending.

Next: build a native PE caller for the private ABI, verify task isolation, and qualify application-originated programmed pixels through virtio scanout.

## Native PE programmable shader clients (staging)

The private guest ABI passed the 11-step focused graphics gate in run 47878178552. The original x64 PE fixture d3dshader.exe is built reproducibly alongside existing clients and invokes private operations 171/172 using the existing ring-3 syscall convention. Two task-local instances use distinct color uniforms, mutate their user bytecode and input buffers after snapshotting, read back all 1024 RGBA8 pixels, release the pipeline and require stale submission rejection. The existing paired scheduler and smoke gate require both process exit statuses and cleanup. Actual native fixture qualification and prior full regression runs remain pending. The fixture deliberately uses the private sysVoid ABI and does not establish standard D3D12 compatibility. Next: validate native fixture, capture its output in the scheduler, and qualify application-originated virtual presentation.

## Application-originated programmable virtual scanout (staging)

Main advanced to `a79483f` after runs 47876738852, 47878178552 and 47878936508 each passed 77 verification steps. Native PE clients now have fully qualified private programmable shader submission, bytecode/input snapshots, distinct per-task RGBA readback, stale pipeline refusal and cleanup. The new branch runs the same paired PE fixture in both virtio D3D12 presentation modes, captures the first client's exact successful barrier-plus-programmed-draw submission in trusted scheduler memory before resource teardown, and validates all 1024 RGBA pixels. The captured frame is copied into the already-attached virtio DMA backing after prior frames have been independently acknowledged; fenced transfer and flush precede the final screenshot. The independent host oracle expects three or four frames respectively and checks all 4096 displayed RGB pixels in each, retaining prior supervisor and legacy PE frame checks. Both client exit statuses and capture/transfer markers are mandatory. This remains a CPU-generated 32x32 private-ABI proof expanded to 64x64 for virtual scanout, not standard DXIL signature binding or physical GPU acceleration. Qualification pending. Next: introduce standard shader-container signature validation and explicit shader-stage semantics, with unsupported features rejected honestly.

## SM6 container signature inspection (staging)

Main advanced to `7881f03` after run 47881872672 passed all 77 verification steps, including application-originated virtual scanout. The new bounded allocation-free signature reader interprets ISG1/OSG1 rows using the public DxilContainer.h format (https://github.com/microsoft/DirectXShaderCompiler/blob/main/include/dxc/DxilContainer/DxilContainer.h). It checks parameter count, table and string bounds, component and system value codes, stream order, register masks, and duplicate/overlapping semantics. A separate deliberately restricted float4 vertex/pixel linkage policy checks stage-specific outputs and semantic/type/mask compatibility. The hosted inspector exposes --signatures and independently generated structural containers exercise both stages and malformed offsets. The native combined graphics boot tests require a signature/linkage qualification marker. Real compiler-generated DXIL signature qualification, metadata consistency, interpolation rules, shader intrinsics and public D3D12 pipeline acceptance remain outstanding. The structural fixtures are not executable or authenticated DXIL shaders. Qualification pending.

Next: compare real DXC-produced containers, then implement bounded DXIL entry-point metadata and stage intrinsic validation.


## Offline signature linkage and real compiler qualification (staging)

The offline inspector now supports `--link-signatures VERTEX PIXEL`, returning success only when both bounded SM6 signature containers parse and meet the restricted float4 linkage policy. Oversized input files are refused before parsing. Both hosted CI paths exercise matching, reversed, malformed, missing and excess input arguments. The earlier signature milestone's hosted focused checks passed; its full native qualification was still running when these changes were prepared.

To compare actual compiler output with the structural reader, build the inspector and run the new explicit local-tool harness:

```sh
rustc --edition=2024 scripts/shader_inspect.rs --target x86_64-unknown-linux-gnu -o target/shader-inspect
python3 scripts/check_dxc_signatures.py --dxc /path/to/dxc --inspector target/shader-inspect
```

The harness compiles three original SM6 HLSL fixtures, reports the selected compiler version, inspects their signatures, verifies the matching vertex/pixel pair, and requires reversed and incompatible semantic pairs to fail. DXC is not downloaded or added as an OS dependency. Real compiler qualification and the new CI run are pending; no executable DXIL semantics, interpolation, public D3D12 pipeline or hardware acceleration are claimed. Next: qualify real DXC output and resolve discrepancies before accepting entry-point metadata and stage intrinsics.

## Strict signature qualification outcomes (staging)

The DXC harness now distinguishes a deliberate refusal (exit 1, exact diagnostic, no success output) from a crash, timeout, panic or unrelated process failure. Its self-tests cover false positives and exact marker matching. Real DXC fixtures now consume all four input components and require the expected stage and restricted signature policy before linking. Both hosted shader gates run the harness self-tests and the actual inspector against the original structural fixtures, requiring specific malformed-container, reversed-stage, missing-argument and extra-argument diagnostics. These synthetic fixtures still do not establish real DXC compatibility. The updated CI qualification is pending; actual DXC must be supplied separately before advancing standard shader execution semantics.

## Real DXC signature qualification (staging)

Run 47889417810 built the inspector and passed the structural gate but failed while retrieving release metadata (HTTP 403). Corrected run 47890253118 passed all seven steps using official DXC v1.10.2611, reported libdxcompiler 1.10.2611.19, and verified archive SHA-256 71ee050836a94a9086dd8dfae37c7aa82e7bec55743f4601c3c38d6fb648f005. Three original SM6.0 shaders were compiled: POSITION to SV_Position vertex, SV_Position to SV_Target pixel, and incompatible COLOR to SV_Target pixel. The inspector accepted the intended pair and deliberately rejected reversed and incompatible pairs. CI now pins that exact official archive and digest directly, eliminating the metadata API request; the simplified download path requires its own qualification. This is host-only validation, not a new OS dependency or evidence of general Shader Model 6.10 execution.

Next: inspect actual DXIL metadata records, resolve entry-point and shader-model metadata, and verify supported stage intrinsics before standard pipeline integration.

## Restricted DXIL named metadata graph (staging)

Main advanced to 449b6fa after native/hosted run 47888877975 completed 77/77 steps. Real DXC metadata inventory run 47890587658 passed 8/8, exposing the legacy metadata record encodings in all three compiler-generated SM6.0 modules. The offline inspector now resolves bounded string, typed-value and node records; distinguishes zero-based named-node IDs from one-based nullable node operands; checks named-node uniqueness, reference bounds and expected node kinds; and extracts a single entry name and stage token consistent with the container. Unknown encodings and malformed or missing graph structure are refused. The new gate tests graph mutations, structural-only containers and actual DXC entry names. This does not resolve LLVM type/value IDs, numeric shader-model constants, function definitions, resources or executable intrinsics. It is host-only and not yet qualified. Next: bind the entry-point function reference and version constants to the actual module value table before enabling execution.

## Compiler-qualified metadata graph (staging)

Run 47891839248 passed hosted unit tests and signature linkage but refused real vertex metadata because the restricted reader assumed one module metadata block. DXC emits a separate metadata kind block. The corrected graph supports up to eight module-level metadata blocks without resetting metadata IDs, retains per-block pairing checks, and includes a regression test. Run 47891970888 passed all eight steps, including 33 Rust tests and all three real shader entry-point graphs. The vertex graph contains 30 nodes and each pixel graph 31 nodes; each has six named nodes, entry name main, function type ID 2 and value ID 0. Shader-model major/minor metadata points to value IDs 6 and 4 respectively; those values are not yet resolved. The inspector also now inventories module-level type, constant and symbol records separately from function-local records to establish the next binding step. The expanded inventory awaits qualification. Main remains at 449b6fa; no shader execution or GPU acceleration is established by these host-only results.

## Typed LLVM entry-point and shader model binding (staging)

Runs 47892030721 and 47892116430 completed successfully; the real DXC module inventories confirm three module functions, module integer constants and one array data constant, plus a separate value-symbol table. The new host-only restricted value reader preserves the legacy v1 module value numbering, checks supported constant encodings and type IDs, binds the metadata function reference to a non-declaration void() function with one body and matching symbol, and resolves the shader-model version from typed i32 constants. It refuses unsupported module layouts instead of guessing IDs. The offline --dxil-binding command checks the actual compiler-generated shaders and a header-only shader-model mismatch fixture. New binding validation is pending; this is not instruction validation or execution. Next: qualify binding and inspect the function-body loadInput/storeOutput call records to implement restricted stage I/O.

## Restricted real DXIL stage I/O (staging)

Runs 47892534086 and 47892604589 passed the typed entry-point and numeric shader-model binding tests. Run 47892780940 passed the expanded body inventory for three real shaders, exposing the explicit-function-type call records and local constant encoding. The new host-only compiler binds exact float32 loadInput/storeOutput declaration signatures, decodes the restricted legacy relative value IDs, typed local constants and one straight-line function body, and builds a four-lane output mapping. It requires a single full float4 input at register zero and complete, nonduplicated float4 output, row and signature index zero, undefined vertex ID, and the expected intrinsic opcodes. Unsupported instructions, other call forms, malformed values and nonfinite inputs are rejected. CI checks actual DXC identity and pixel swizzle outputs, plus invalid input cases. Latest qualification pending. This is a narrow offline reference path, not a full DXIL validator, native D3D12 pipeline or hardware shader execution; metadata signature cross-binding and arithmetic remain future work.

## Strict binary32 shader arithmetic (staging)

Runs 47893099419 and 47893153178 passed all eight steps, including 34 Rust tests, real DXC vertex identity and pixel swizzle evaluation and negative input checks. The new bounded CPU evaluator extends that path with up to 32 ordered scalar float operations (finite constants, add, subtract, multiply), retains the 32-call and 256-value budgets, and accepts only unflagged binary operations. Output slots can now reference computed values rather than only input lanes. Nonfinite inputs, constants or intermediate results refuse the entire evaluation. An original strict IEEE HLSL pixel fixture checks an arithmetic chain and literal constant against an exact expected float4 plus overflow rejection. This new arithmetic gate awaits qualification; actual compiler encoding differences may require correction. Main remains at 449b6fa. No native shader pipeline or GPU execution is claimed. Next: qualify arithmetic, then cross-bind metadata signature IDs and container layout before native integration.

## Standard DXIL arithmetic and signature cross-binding (staging)

Run 47895665396 passed all eight workflow steps and 35 Rust tests, including real DXC strict arithmetic result (5,20,19,1.5), overflow rejection, and the existing identity/swizzle fixtures. The prior failure was caused by precise instruction metadata attachments; the narrow accepted attachment format is now checked against its metadata kind and typed integer node. The next batched change resolves single-row input/output metadata elements, typed IDs, component and semantic kinds, semantic index, interpolation and register packing, and cross-checks against ISG1/OSG1. It rejects nonempty entry resource/property metadata and unsupported extensions. The test harness changes only a real vertex container signature name and requires rejection even when structural signature inspection passes. This new cross-binding gate is pending qualification. The compiler remains development-only. Main is unchanged; no native standard DXIL rendering or physical GPU support is established.

## Native standard DXIL reference draw (staging)

Run 47896107504 passed all eight steps and 35 Rust unit tests, including signature cross-binding and mismatched container rejection. A new opt-in dxil-stage-self-test feature compiles two real DXC shader containers into the restricted CPU stage pair, checks stage linkage, executes a grid-aligned constant-depth triangle with SV_Position pixel-center inputs, and commits the existing RGB24 software device target and fence only on success. The native fixture verifies all 1024 pixels, reversed-stage rejection, invalid geometry rollback, stale fence and present-state rejection. The compiler runs only in CI; fixture bytes are embedded only in the opt-in EFI build, never in the normal OS. QEMU must observe the explicit native marker and normal boot completion, including stack guard checks. Native qualification pending. The scope does not include public D3D12 PSOs, arbitrary interpolation/clipping, general shader support, or physical GPU acceleration.

## Hosted/native shared DXIL draw oracle (staging)

The first native staging head 5f40ef9 had no recorded push workflow run when checked. The next batch adds a hosted executable that invokes the exact native draw qualification against real DXC containers before compiling and booting EFI. A third strict pixel shader multiplies SV_Position.x by a large finite constant; the first covered pixel succeeds and a later pixel overflows. The shared oracle requires target bytes and fence to remain unchanged after the failed draw. This checks late execution rollback rather than only invalid vertex geometry. The new qualification is not yet verified. Main remains unchanged.

## Standard DXIL D16 depth testing (staging)

Commit 572dd728 implements opt-in LESS depth testing and writes against existing reference-device D16 storage while preserving the original depth-disabled draw. Color and depth are copied to bounded scratch arrays and committed with the completion fence only after successful execution. The qualification checks far/near ordering, equal-depth rejection, early depth rejection of overflowing shaders, rollback after a later fragment fails, present-state protection and cleared depth on recycled resource allocation. An independent Python float32 model passed 2048 color/depth sample-pair comparisons plus failure rollback and occlusion checks; this does not execute the Rust code. Actions startup remains blocked and local Rust/DXC/QEMU tools are unavailable. Do not merge before actual hosted/native qualification. This is a restricted RGB24 CPU reference path, not a D3D12 depth-stencil state object or GPU driver.

## Restricted configurable standard DXIL draw states (staging)

Commit fd9c7d29 implements eight D16 comparison modes, optional depth writes, integer bounded viewport geometry, finite depth-range mapping and half-open scissor rectangles. Default and LESS wrappers preserve the previous reference-device entry points. The staged qualification covers invalid state, empty scissor, rejected overflowing fragments, unchanged depth with writes disabled, and remapped depth/color values. An independent JavaScript oracle checked 24 comparison cases and all 1024 viewport/scissor samples (38 covered, 986 excluded), with expected D16 values 32768 and 16384; zero mismatches. This is not compiled Rust verification. GitHub Actions startup remains unresolved; native validation and main promotion remain blocked. The next bounded reference stage is rasterizer culling/front-face state and pipeline ownership, not yet public D3D12 ABI.

## Native DXIL draw qualification and owned pipelines (staging)

At 884dcede, recovered Actions runs 47912705633 and 47912706264 passed 12/12 real DXC steps and 66/66 hosted PE steps respectively, including 35 Rust tests, real compiler fixtures, hosted draw oracle, native EFI compilation and QEMU boot with the explicit DXIL draw and stack guard gate. The graphics-pool job was skipped in the PR run. The new batched implementation adds front/back/no culling and clockwise/counterclockwise front-face selection before winding normalization, verifies all twelve combinations against complete color/depth images (culled overflow shaders must not execute), and introduces four owned immutable compiled pipeline slots with typed owner/generation handles. It checks capacity, invalid compile, cross-owner and stale handle rejection, failed shader rollback and teardown/reuse. This is private reference-device ownership, not public D3D12 COM/PSO support; owner uniqueness follows the existing device contract. New changes require hosted/native qualification. Stable main remains unchanged.

## Private standard DXIL D3D12-shaped recorded command path (staging)

The opt-in standard DXIL gate now includes the existing D3D12-shaped object controller, RGBA8 output (including alpha), private experimental operations 173/174 and the SVDXIL01 descriptor. Shader bytecode is bounded to 8192 bytes per stage and copied before compilation; commands snapshot 48 bytes of position inputs and retain the pipeline generation and target generation. The existing command preflight and scratch backing transaction publish only on success. Synthetic guest-memory fixtures check bytecode and position ownership, all 1024 RGBA pixels, stale generation after release/recreate, reversed stages, and whole-list rollback following a clear and a failing shader. Both hosted and native boot gates require these checks. This is opt-in object dispatch using synthetic guest memory, not yet a ring-3 PE test or public CreateGraphicsPipelineState ABI. No default build changes intended. New qualification pending.

## Main integration and real DXIL PE clients

Main fast-forwarded by 75 commits to 513bb389 at the user's request, no force push. Run 47917815619 subsequently completed all 12 steps successfully, including the repaired protected synthetic guest-memory test and native standard DXIL recorded RGBA command qualification. Hosted PE regression run 47917816073 was still in progress. The next opt-in dxil-pe-self-test feature stages two original x64 PE clients with embedded real DXC vertex and pixel containers, routes private ops 173/174 through the existing task-local dispatcher, verifies all RGBA pixels (distinct constant depth by PID), mutates recorded positions after submission recording, and checks stale PSO rejection and task cleanup. The bounded native loader allows up to 32 KiB only for this probe. Standard DXC qualification now also triggers on main. New PE build and native gate are not yet qualified; no public D3D12 API or hardware acceleration claim. Ordinary builds do not require DXC or the new fixture.

## Standard DXIL PE qualification and public draw-method bridge

Staging d873d253 passed real DXC run 47918976741 (12/12 steps, 35 Rust unit tests, actual hosted and native recorded RGBA commands, and two isolated x64 PE clients) and PE regression run 47918976905 (66/66 steps; graphics pool job skipped). The next opt-in batch routes a private standard DXIL PSO through the existing public IASetVertexBuffers, SetPipelineState, IASetPrimitiveTopology, OMSetRenderTargets, RSSetViewports, RSSetScissorRects and DrawInstanced dispatch. It accepts one upload-backed 16-byte float4 stride, 3 vertices, 1 instance, zero start offsets and no DSV. View and raster state are captured at recording, upload bytes are read during synchronous execution from staged backing, and stale buffer/PSO generations are rejected. The shared host/native gate now exercises real compiled shaders, descriptor/scissor mutation after recording, updated upload contents before execution, a full RGBA oracle, and stale vertex resource rollback. Public CreateGraphicsPipelineState, actual PE use of the new draw path, and hardware acceleration remain outstanding. New batch not yet compiled or qualified. Existing private paths and non-opt-in features remain unchanged by design.

## Restricted public graphics PSO entry

Staging 9c7e8423 passed all 12 real DXC steps (run 47921136789), including public draw-method dispatch qualification. Full PE regression 47921136971 still running when this was recorded. Added ID3D12Device vtable slot 10 and syscall 175, parsing the natural Win64 656-byte D3D12_GRAPHICS_PIPELINE_STATE_DESC and one 32-byte POSITION input descriptor. Source layout: Microsoft Learn D3D12_GRAPHICS_PIPELINE_STATE_DESC and D3D12_INPUT_ELEMENT_DESC. Supports a deliberately narrow pipeline: one float4 POSITION0, triangle topology, solid/no cull, one RGBA8 single-sample RTV, no other shader stages, stream output, blend, depth/stencil, cache blob or nonzero flags. A private SVROOT00 empty root object is required and its generation is checked at draw/execute. Full serialized root signatures and public device creation remain unsupported. Descriptor, input semantic and shader bytes are copied/compiled; no guest pointer retained. Added hosted/native qualification for unsupported state, bad input pointer/name, missing root, actual vertex signature match, descriptor/shader mutation, bound drawing and stale vertex buffer. This does not yet exercise the new vtable entry from an actual PE client. New batch needs compilation and qualification; main unchanged.

## Serialized root signatures (staging)

Staging 961bb129 passed real DXC qualification 47921849228 (12/12 steps), including restricted public graphics PSO creation and bound draws. The earlier PE regression was cancelled by a newer run, not a test failure. This batch adds ID3D12Device::CreateRootSignature vtable slot 16 and private kernel dispatch 176, accepting bounded root-only DXBC/RTS0 containers with version 1.0 or 1.1, zero parameters/static samplers and only ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT. The parser validates header lengths, offsets and flags; resource tables, embedded shader containers, nonzero node masks and unsupported flags are refused. No guest memory is retained. Both hosted and EFI qualification now require genuine pinned-DXC root blobs, malformed-header and pointer rejection, public PSO creation using the serialized root, input data ownership and stale vertex generation rejection. The two isolated PE clients each call the actual public root-signature method using a different version before their existing private draw test. The public graphics PSO method still needs a real PE caller; general resource binding and public D3D12 device creation remain outstanding. New batch requires hosted/native qualification. Main unchanged.

## Public device-to-draw ABI probe (staging)

Staging 6752daad passed real DXC run 47923726363 (12/12 steps) and hosted PE run 47923726417 (66/66 steps; graphics-pool job skipped), qualifying actual serialized root signature versions 1.0 and 1.1. The new batch routes D3D12CreateDevice only for the dedicated opt-in PE tasks 0x6a01/0x6a02. It validates the default adapter, test-only 0xb000 minimum-level argument, IID, output protection, null-output probe, duplicate acquisition, reference lifetime and removed-device rejection. All ordinary capability probes still honestly report unsupported: this experiment does not establish feature-level 11_0 compliance. The same two PE clients now create the device, serialized root, restricted 656-byte graphics PSO, upload resource and RTV, map/unmap vertex data, bind public IA/OM/RS state and issue DrawInstanced via the actual DLL vtables. They overwrite PSO/input-layout and vertex-view descriptor memory to test ownership; private CPU descriptor-handle and RGBA readback diagnostics remain. The host/native synthetic gate retains the earlier private path tests and adds device constructor negatives. The new serial gate explicitly requires both PE clients to finish the public-method path. No hardware acceleration, general D3D12 compliance or game compatibility claim. New commits need hosted/native qualification; main remains unchanged.

## Public-only DXIL PE graphics calls and mapped texture readback (staging)

093216ca passed real DXC run 47937161611 (12/12 steps, 35 Rust tests, two isolated PE public device-to-draw clients). The new batch adds ID3D12DescriptorHeap::GetCPUDescriptorHandleForHeapStart with the Win64 C++ member aggregate-return ABI (independently checked with Clang targeting x86_64-pc-windows-msvc). The PE source now uses no Sv* imports or direct private syscalls. It queries GetCopyableFootprints, checks 32 rows of 128-byte data with 256-byte row pitch and 8064-byte required footprint, allocates an 8192-byte readback buffer, records a RENDER_TARGET to COPY_SOURCE barrier and CopyTextureRegion, then checks the persistent mapped buffer is zero before submission and verifies all 1024 RGBA pixels and 4096 padding bytes afterward. Copy and vertex descriptors are overwritten after recording. Existing synchronous queue execution and stale-pipeline rejection are preserved. The public handle method also tests protected output pointer rejection. The new batch is not yet compiled or native-qualified; the dedicated constructor remains a test-only ABI experiment, not D3D feature-level compliance. General shader resources and hardware GPU execution remain outstanding. Main unchanged.

## Serialized constant-buffer root binding foundation (staging)

20f21b0c passed all 12 real DXC qualification steps in run 47938709158, including native public-only PE rendering and mapped readback. New work accepts a tightly bounded single root CBV (b0, space0, all stages) from serialized root signature 1.0 or 1.1 (explicit DATA_VOLATILE). The RTS0 parser validates exact canonical parameter layout, register/space, offsets, flags and bounds. Source: LLVM DirectX Container RTS0 format and Microsoft DirectX resource binding specification. Tests use two genuine pinned-DXC CBV root fixtures, exhaustive truncation rejection, malformed fields, public root/CBV binding dispatch, 256-byte alignment and captured resource generation invalidation after release/reallocation. The public PSO compiler deliberately continues to reject resource-bearing roots until DXIL resource metadata, handle creation and cbufferLoadLegacy execution are implemented. Hosted, standalone and native gates require the new CBV tests. This is root layout and binding validation only, not shader constant-buffer reads or general resource support. New batch awaits real compilation/native validation. Main unchanged.

## DXIL constant-buffer metadata inspection (staging)

7deae8d7 passed real DXC run 47939276085 (12/12 steps) and hosted PE run 47939276125 (66/66 steps; graphics-pool job skipped), qualifying both serialized CBV roots and generation-safe binding. This batch independently parses the single-CBV dx.resources graph, checks entry/module resource list identity, rejects other resource classes/multiple records/extensions, handles stripped empty resource names safely, and checks the symbol pointer/struct and five i32 metadata operand types. The new shader-inspect --dxil-cbuffer mode reports unresolved typed value IDs; it deliberately does not interpret the resource ID/register/size numerically or execute loads. Real DXC fixtures compile a single-CBV pixel shader and negative two-CBV/texture/resource-free cases, retain the full bounded metadata/module/body inventory for the next value-binding implementation, and require the previous executable evaluator to refuse the resource-bearing shader. Existing resource-free path additionally refuses contradictory module resource lists. Public format reference: https://github.com/microsoft/DirectXShaderCompiler/blob/main/docs/DXIL.rst (Shader Resources). New changes require compilation and qualification. Remaining: bind numeric resource metadata values and typed handles, implement bounded cbufferLoadLegacy/extractvalue, then integrate captured CBV reads with recorded draws. Main unchanged.

## Offline single-CBV shader evaluator (staging)

fe36ccf0 hosted PE regression 47941146100 succeeded; real DXC run 47941146135 failed at the metadata inventory test because the exact error comparator received a prefix. The logs confirmed the real CBV metadata was parsed, with resource ID/space/register references to i32 zero, range one and byte size 16, and the old evaluator correctly refused it. The new batch corrects the negative-test expectations without relaxing exact diagnostic matching, validates numeric metadata operands and the typed undef resource symbol, cross-checks handle/load intrinsic signatures, and adds explicitly opt-in offline SM6.0 pixel evaluation of createHandle opcode 57 (CBV class 2, index zero), cbufferLoadLegacy opcode 59 (row zero), and extractvalue lanes 0..3. Only a single 16-byte b0 space0 constant buffer and strict finite float arithmetic are accepted. The CLI requires four explicit input and four CBV float values; existing resource-free execution and native graphics pipelines still reject resource-bearing shaders. Real strict DXC fixture and unit tests check multiplication, missing input and NaN rejection. New batch requires compilation and qualification; no shader CBV reads from actual guest resources yet. Main unchanged.

## Native constant-buffer draw execution (staging)

4a0063e4 passed all 12 real DXC qualification steps (47943094588), including the actual strict SM6.0 offline CBV shader. The next batch connects a restricted b0 space0 pixel shader to a public PSO using a matching single-CBV root layout. Recorded draws capture the generation-checked upload-buffer view, validate 256-byte alignment and GENERIC_READ state, and fetch the first 16 bytes from staged backing at execution. CBV and vertex views may share a buffer; the render target may not alias either. Existing resource-free entry points remain separate. The hosted and native EFI synthetic guest-memory gates compile the actual strict DXC pixel fixture and exercise both serialized root versions, captured binding despite subsequent rebind, updated upload bytes, all 1024 RGBA pixels, stale CBV release and late arithmetic overflow with whole-list rollback. The native gate requires an additional serial marker. These new commits have not yet compiled or passed QEMU. Actual PE-client CBV rendering, general resource layouts, texture sampling and hardware execution remain outstanding. Main unchanged.

## Public Windows PE constant-buffer rendering (staging)

3263c079 passed all 12 real DXC qualification steps (run 47943929005), including native EFI CBV rasterization, captured binding and rollback. The new batch preserves the previous resource-free PE pair (0x6a01/0x6a02) and builds a second original Windows x64 client d3dcbv.exe from the same assembly source, using only its own pinned-DXC CBV pixel and serialized root 1.0/1.1 blobs. The new pair (0x6b01/0x6b02) uses public D3D12CreateDevice, CreateRootSignature, CreateGraphicsPipelineState, SetGraphicsRootConstantBufferView, DrawInstanced, CopyTextureRegion and Map/Unmap. Both share a 512-byte per-task upload allocation between vertices at offset 0 and the aligned CBV at offset 256. They rebind after recording and change the captured CBV bytes through a persistent user mapping before submission, then check every RGBA pixel and row-padding byte with independent integer oracles and distinct alpha/depth per process. The native gate requires both pairs' four successful exit statuses, the original qualification markers, object reclamation and supervisor memory scrubbing. The constructor remains confined to dedicated test tasks; production feature-level claims stay unsupported. New batch not yet built or QEMU-qualified. Main unchanged. Next: texture resource binding, sampling and eventually physical GPU support.

## DXIL typed texture resource declaration foundation (staging)

5c5868ee passed real DXC qualification 47944656639 (12/12 steps) and hosted PE regression 47944656670 (66/66 steps; graphics pool job skipped). Both CBV PE tasks completed successfully alongside the prior resource-free PE pair. This batch implements an offline single-SRV metadata reader and module-value binding validator for one SM6.0 pixel-stage t0/space0 Texture2D with F32 element metadata. It validates the shared entry/module resource graph, singleton list, extension tag, typed undef pointer, numerical metadata IDs, shape, sample count and element type. Mixed resources, multiple textures, nonzero registers/spaces, 3D/integer textures and samplers remain unsupported. The new shader-inspect --dxil-texture mode and real DXC fixture gate capture bounded textureLoad body records for subsequent instruction work and reject resource-bearing shaders from existing executable paths. Format references: https://github.com/microsoft/DirectXShaderCompiler/blob/main/docs/DXIL.rst and include/dxc/DXIL/DxilConstants.h. This is declaration validation, not texture loading, descriptor table support or sampling. New batch requires compilation and qualification. Main unchanged.


## Offline Texture2D.Load evaluation (staging)

The texture declaration milestone at ea05c882 passed real DXC run 47946945920 (12/12 steps) and hosted PE run 47946945908. This batch extends the bounded offline SM6.0 pixel evaluator with exact typed createHandle and textureLoad.f32 signatures, a singleton t0/space0 SRV handle, constant nonnegative coordinates, mip zero, unused coordinate/offset operands encoded as i32 undef, and float result extraction lanes 0–3. It cross-binds container and metadata signatures before compilation. The explicit CPU-only row-major RGBA32F view is bounded to 64x64 and refuses invalid dimensions, out-of-range coordinates, missing resources and nonfinite results. The CLI uses an explicit 2x3 image and four input values; a real pinned-DXC fixture checks the selected texel plus input, missing values and NaN refusal. Unit tests additionally check dimensions and row-major addressing. Existing resource-free and CBV modes remain separate. No resource tables, sampler operations, dynamic coordinates, GPU execution or native texture binding are enabled. New compilation and qualification pending. Main unchanged.

Next: qualify real compiler instructions and extend resource lifetime/descriptor-table support before native texture rendering.


## Serialized single-SRV descriptor table layout (staging)

Run 47949582966 passed all 12 DXC and QEMU qualification steps, including 39 Rust tests and the real offline texture-load fixture. This batch adds a shared allocation-free RTS0 parser for one SRV range (t0, space0, one descriptor, table offset zero or APPEND), with all-stage or pixel-only visibility, no static samplers, canonical contiguous offsets and explicit descriptor/data volatility for version 1.1. The CLI --srv-root-table inspects a root-only container; synthetic tests reject all truncations and invalid counts, offsets, visibility, register, space, flags and range types. The DXC harness compiles genuine root-signature 1.0/1.1 fixtures for both accepted visibilities, rejects wrong registers and vertex-only layouts, and rejects truncated and shader-bearing containers. Reference: https://llvm.org/docs/DirectX/DXContainer.html#root-signature-rts0-part . Native root creation deliberately still refuses SRV tables until a generation-checked shader-visible heap and resource binding are implemented. New validation pending; main unchanged.


## Independent shader-visible SRV heap lifetime (staging)

Run 47949995702 passed all twelve DXC/hosted/native steps, including genuine serialized single-SRV root signatures. This batch allows that narrow root layout to be created in the opt-in object controller and adds a separate supervisor-owned, eight-entry shader-visible SRV heap state alongside the existing RTV heap. CPU and GPU handle namespaces are disjoint, with generation-tagged bases and aligned bounded slots. SRV writes validate live resource generations, RGBA8 texture dimensions/backing and default heap. A captured binding checks root, heap, descriptor revision and resource generations; descriptor overwrite, resource release/reallocation, heap recreation, root release, wrong handles and target aliasing are refused. Existing native and hosted DXIL object qualification now exercises these cases, including independent RTV retention. The conservative capture policy rejects any intervening descriptor overwrite; it is not general D3D12 volatility behavior. Public shader-visible heap methods, resource-state transitions for shader reads, PSO texture acceptance and textured rendering are still disabled; the new heap is only used by the qualification. New compilation and QEMU verification pending. Main unchanged.


## Public shader-visible descriptor heap entry points (staging)

Run 47950411087 passed all twelve real DXC and native QEMU steps, qualifying the prior SRV generation state. This batch adds a separate COM heap slot, opt-in CreateDescriptorHeap for shader-visible CBV/SRV/UAV heap type, public CPU/GPU handle getters, default single-mip RGBA8 CreateShaderResourceView, SetDescriptorHeaps and SetGraphicsRootDescriptorTable. CPU and GPU tokens remain distinct; binding requires a current root table and heap, and list reset/heap replacement invalidates the selection. The existing RTV heap remains independent. Hosted/native synthetic dispatch qualification checks descriptor creation, handle output protection, pointer snapshot, binding, release/recreation, and wrong token rejection. The new methods are not yet used by a ring-3 PE client; textured PSOs and draws remain refused, and shader-resource state transitions remain future work. Only the narrow default SRV is accepted. New compilation/native verification pending; main unchanged.


## Textured software pipeline and shader resource transition (staging)

Run 47951740259 passed real DXC and native QEMU qualification for the public SRV heap dispatch. This batch introduces bounded zero-copy RGBA8 UNORM texture views, pixel-only single-SRV pipeline compilation, explicit PIXEL_SHADER_RESOURCE barriers for RGBA8 textures, captured descriptor validation before submission, and transactional texture reads from staged resource data. No extra full texture allocation is used. The hosted actual DXC fixture uploads a 2x3 texture from the vertex upload resource and tests all 1024 output pixels, missing read-state transition, descriptor overwrite, and out-of-range load rollback including texture copy and state. The native kernel build compiles the same path; the new textured case is hosted-only until an actual PE fixture is connected. Local script and CI compile identical shader and root fixtures. General sampling, additional formats, and hardware GPU execution remain unsupported. New checks pending, main unchanged.


## Ring-3 SRV textured executable qualification (staging)

Runs 47952425503 and 47952425567 passed the preceding hosted texture implementation and native regression. This batch adds the d3dsrv.exe mode of the original Win64 PE fixture, compiled against pinned real DXC shader and serialized root signatures 1.0/1.1. Two isolated tasks use public COM device/resource/heap methods, Map/Unmap, CopyTextureRegion, explicit resource barriers, SetDescriptorHeaps, SetGraphicsRootDescriptorTable and DrawInstanced. A first synchronous submission draws using three resource slots; the list is reset and SRV released before allocating padded readback for the second submission. The independent full-frame oracle includes per-task depth, all pixels, all row padding, and stale render target rejection on replay. No new resource slots or guest kernel memory access. Native supervisor SRV rollback qualification is also mandatory in the PE boot gate. New native build/QEMU execution pending; main unchanged. General GPU acceleration, arbitrary PE applications and texture sampling remain unsupported.


## Texture sampling reference foundation (development branch)

Adds an allocation-free normalized-coordinate, mip-zero CPU sampling helper for existing bounded RGBA32F and RGBA8 UNORM images. Implements point and bilinear filtering with clamp addressing, half-texel-centered interpolation, finite-coordinate and participating-texel checks, and edge/single-dimension handling. Three Rust regression tests cover texel centers, point ties, bilinear weights, non-square and degenerate images, UNORM conversion, malformed data, extreme coordinates, and nonfinite values. Real DXC SampleLevel metadata is inventoried while existing shader sampler declarations remain deliberately rejected. This is a sampling reference only: no sampler binding, SampleLevel opcode execution, LOD calculation, or public sampler ABI yet. Prior native PE qualification is still running; keep this batch separate until that run finishes. New tests pending.


## Immutable sampler root signature validation (development branch)

Adds a separate fail-closed parser for one existing t0 SRV descriptor range plus exactly one immutable s0 static sampler, root-signature 1.0/1.1. The accepted policy is point or all-linear filtering, clamp U/V/W, zero mip range/bias, no comparison operation, no anisotropy, space0, all-stage or pixel visibility. The existing unsampled root API still rejects sampler-bearing blobs. Synthetic Rust tests check every truncation, wrong layout/offset and each sampler field; the pinned real DXC harness now compiles accepted and rejected signatures for both versions, including wrong register and wrap addressing. Format reference: https://llvm.org/docs/DirectX/DXContainer.html#static-samplers . This is structural validation, not yet a native sampled-shader or sampler-creation API. The previous native SRV PE qualification passed run 47965879055; full hosted regression remains in progress. New filtering and static sampler tests are unverified.


## Restricted SampleLevel evaluator (development branch)

The full previous PE regression passed 66/66 steps in run 47965879040. The filter/static-root branch has been promoted to staging; its new hosted compiler gates passed, native verification still running. This separate batch extends the offline DXIL compiler to recognize one t0 and one ordinary s0 sampler, validate typed metadata and intrinsic signatures, accept class-3 handles, and execute mip-zero SampleLevel (opcode 62) with normalized UV, unused coordinates and zero offsets only. The sampler policy is supplied explicitly by the caller; existing unsampled resource paths remain strict. Synthetic tests check missing sampler and filter distinction; actual DXC fixture checks point/linear results on a 2x3 texture. Native sampler binding and rendering are not yet wired. New code requires compiler verification; do not merge before qualification.


## Sampled shader pipeline and immutable sampler ownership (development branch)

The previous static-sampler and filtering batch passed its full 66-step PE regression; the SampleLevel compiler batch has been promoted to staging. This separate batch integrates static sampler signatures into public opt-in root creation, with separate internal root layout kinds for point and linear modes, exact pipeline/root filter matching, and immutable filter selection in the compiled software pipeline. Existing descriptor captures, texture upload barriers, submission rollback and stale descriptor checks are reused. The hosted genuine DXC fixtures draw the same shader with both filters, distinguish their output with an independent all-1024-pixel oracle, and reject missing transitions and overwritten descriptors. Unsampled loads still use their existing root and out-of-range rejection. Native sampled PE fixture, general sampler heaps, other filtering/addressing modes, mipmaps and GPU hardware execution remain outstanding. New changes unverified, keep separate while prior CI finishes.


## Filtered Win64 PE client and native rollback qualification (development branch)

Extends the original PE graphics fixture with a fourth mode (d3dsampled.exe). Two isolated clients share the real DXC SampleLevel shader but use different serialized immutable sampler policies: odd PID uses point filtering and root signature 1.0, even PID uses linear filtering and root signature 1.1. The independent integer pixel oracle distinguishes the two filters at x=0, including the top-left pixel and task-specific depth; checks all 1024 RGBA pixels and row padding; reuses existing public upload, copy, transition, descriptor table, draw, reset and stale-resource rejection. The native boot gate also requires supervisor transaction rollback checks for both sampler policies, both new task exit statuses and the previous six clients. No additional resource slots or changes to default execution policy. Both hosted and native tests need to pass before merge. The preceding SampleLevel evaluator has passed real DXC and native regression; its full hosted PE run remains in progress. The sampled pipeline and this PE batch are separate from that running gate.


## Dynamic sampler descriptor foundation (development branch)

Adds a bounded, independent sampler heap model (1–8 descriptors), with distinct CPU/GPU token domains, generation/revision tracking, immutable captures and exact 52-byte D3D12_SAMPLER_DESC parsing. The accepted dynamic descriptor slice is point or all-linear filtering, clamp in U/V/W, mip zero, zero bias, one anisotropy and no comparison operation. The shared hosted/native qualification tests every descriptor truncation and field rejection, CPU/GPU and SRV token separation, alignment/range checks, per-slot overwrite invalidation, rejected writes preserving prior state, release/recreation and generation/revision overflow. This foundation is not yet connected to the public CreateSampler or SetDescriptorHeaps ABI, sampler descriptor tables, or sampled draws. The previous filtered PE branch is still unverified; all new changes are isolated pending ongoing CI. Main unchanged.


## Public sampler descriptor heap ABI (development branch)

Adds opt-in shader-visible sampler heap creation (type 1), descriptor increment queries, CPU/GPU handle aggregate-return methods, and public CreateSampler dispatch through the correct ID3D12Device vtable slot. Sampler descriptors are copied from bounded guest memory and checked before storing. SetDescriptorHeaps now accepts one SRV heap and one sampler heap in either order, rejects duplicate or foreign heaps, and clears binding state on reset/release. Separate slot 14 preserves existing object addresses. New native/hosted qualification exercises public creation, handle protection, immutable descriptor snapshots, binding order, clear, release/recreation and duplicate rejection. Dynamic sampler descriptor tables and dynamic-filter rendering are still unsupported; this only exposes the foundation. New branch is unverified, previous filtered PE CI is running. Main unchanged.


## Dynamic sampler descriptor table root validation (development branch)

Filtered Windows executable qualification passed all 12 real DXC/native steps and all 66 hosted PE steps. The public sampler API branch was promoted to staging. Adds a separate structural parser for root signatures 1.0/1.1 with exactly two descriptor tables: one t0 SRV and one s0 sampler. Restricts register spaces, range counts, offsets, flags, visibility, layout and static sampler count; keeps older parser paths disjoint. Synthetic truncation/field mutation tests and real DXC positive/negative fixtures are included. The new parser still requires verification against compiler serialization, and is deliberately not enabled in native root creation or draw submission until that gate passes. Main unchanged.


## Dynamic sampler draw capture (development branch)

Public sampler API qualification passed 12/12 DXC and 66/66 PE steps. New code enables the two-table root for opt-in PSO creation and binds parameter 1 to a shader-visible sampler descriptor. Draw commands capture the immutable descriptor revision; preflight refuses missing, overwritten or released samplers, and rendering resolves the captured filter on a copy of the PSO rather than mutating shared state. Real DXC hosted tests exercise both point and bilinear filtering, all pixels and rollback, missing sampler binding, descriptor rewrite and heap release. Root changes and command reset clear table binding. Native PE dynamic sampler draw qualification and new hosted verification remain pending; no hardware acceleration or general D3D12 conformance claim. Main unchanged.


## Native dynamic sampler Windows clients (development branch)

The previous dynamic root table parser passed full hosted PE and real DXC qualification. The dynamic sampler draw branch is now staging. This batch adds a fifth original Windows executable mode using the same real DXC shader and dynamic root signature for two isolated processes. Both allocate an independent sampler heap, query the increment, write and bind the second descriptor via public COM, bind both heaps, and verify every pixel and padding for distinct point/linear filters. The additional heap is released after synchronous draw/reset. Native supervisor tests also require sampler lifetime/rollback qualification. New tests are not yet run; no hardware acceleration or general application compatibility claim. Main unchanged.


## Expanded reference texture addressing (development branch)

The dynamic sampler draw batch passed 12/12 real DXC/native and 66/66 hosted PE steps. The dynamic PE client branch has been advanced to qualification. This batch adds bounded explicit per-axis WRAP, MIRROR and BORDER sampling alongside CLAMP. Point taps and bilinear taps use independent integer address transforms, including wrap seam interpolation, mirrored edge duplication and border blending. Finite huge coordinates are reduced without overflow, signed near-zero inputs retain their side of the seam, and the existing clamp path remains unchanged. An addressed sampler can now be supplied to the offline DXIL evaluator. Tests cover seams, negative/large coordinates, RGBA8, non-square/degenerate images, mixed axes and nonfinite inputs. Public static/dynamic descriptor address-mode mapping remains to be implemented; this batch has not been qualified yet. Main unchanged.


## Public dynamic sampler addressing (development branch)

Native dynamic PE qualification passed the real DXC/QEMU workflow (12/12); the full hosted PE regression is still running. New code accepts WRAP, MIRROR, CLAMP and BORDER in dynamic CreateSampler descriptors, preserves all address modes and exact finite border bits in immutable captures, and resolves addressed sampling on a per-draw PSO copy. The static root signature path remains clamp-only. Tests exercise descriptor enum/color mapping and independent full-pixel point-filter oracles for each added mode, alongside existing rollback checks. Unsupported MIRROR_ONCE, mipmaps, anisotropy and comparison samplers are refused. This batch builds on the unverified reference addressing branch and needs CI before merge. Main unchanged.


## Expanded immutable sampler root policy (development branch)

Adds separate parsing for immutable static sampler policies with wrap, mirror, clamp and border addressing per axis and all three ordinary static border colors. The previous clamp-only executable entry point intentionally remains strict. Exhaustive combinations, invalid fields, all truncations and genuine DXC 1.0/1.1 fixture tests are included. Public static sampler execution is not enabled by this batch; it requires integration after verification. The preceding native dynamic sampler workflow passed; full PE regression remains in progress. Main unchanged.


## Static addressed PSO, bounded mip chains and UNORM formats (development branch)

Static root creation now snapshots the validated immutable sampler policy, selects the correct compiled filter, and carries address modes and static border color into execution. Root release and replacement clear the snapshot. The independent hosted draw oracle handles uniform address mode and transparent border; general mixed-axis and nonzero-border pixel oracles still need qualification. The offline texture reference now accepts tightly packed BGRA8, RG8, R8 and RGBA8 UNORM views, and bounded mip-chain storage (up to seven levels) with explicit point or linear/trilinear LOD selection. Shader instruction LOD decoding, public resource mip allocation, subresource copies, barriers and multi-format native SRV binding remain pending. These changes are unverified and kept off main.


## Hardware acceleration bring-up: virtio 3D capability discovery

Added a separate opt-in virtio-3d-capset-self-test feature. It parses the modern PCI device configuration aperture, validates aperture non-overlap, negotiates VIRGL only in the dedicated mode, snapshots the capability count with configuration generation checks, and queries bounded GET_CAPSET_INFO responses through the kernel-owned fenced queue. IDs, sizes, reserved bytes and duplicates are checked. At least one VIRGL capset is required. The existing DMA shutdown/reset owner remains in control, and the 2D path does not negotiate the feature. Structural tests cover valid and invalid device regions and capsets. Reference: OASIS VIRTIO 1.3 section 5.7 (https://docs.oasis-open.org/virtio/virtio/v1.3/virtio-v1.3.html). This is a virtual GPU protocol discovery probe, not accelerated rendering. The opt-in image needs a GL-capable virtio device and host renderer for runtime verification. No physical Intel, AMD or NVIDIA driver is admitted. Completion gates: verified device-specific MMIO, DMA/IOMMU isolation, firmware and reset/recovery, queue and memory management, context and shader submission, hardware-derived readback versus an independent oracle, isolation/fault tests, and actual native hardware runs. CPU rasterization or host software GL cannot satisfy physical acceleration qualification.


### Static addressing and format draw qualification

The opt-in SRV view now accepts the already supported underlying RGBA8, BGRA8, RG8 and R8 resource formats with exact byte lengths, and transitions to PIXEL_SHADER_RESOURCE enforce supported texture formats. The transactional draw path selects the corresponding zero-copy format decoder. The genuine DXC hosted gate additionally compiles immutable point WRAP/MIRROR/BORDER signatures and draws every pixel; the existing unsampled T.Load fixture runs against all four formats, checking channel swizzle and default missing channel values. Native PE variants and mixed static border color rendering still need independent tests. New changes remain unverified.


### Explicit DXIL SampleLevel mip-chain evaluator

The separate offline compiler mode now resolves a scalar float LOD operand (including a shader input) into a bounded SampleMip operation. The explicit mip chain chooses or interpolates levels using the caller's point/all-linear sampler; a mip-enabled program cannot run against the old single-level resource path. Native PSO creation deliberately still rejects nonzero/dynamic LOD until resource allocation and subresource copy/state semantics are implemented. Genuine DXC tests compare point and trilinear results on a two-level texture and require the previous native-compatible path to refuse dynamic LOD. Not yet verified.


## Native mip resource layout and copy foundation

The previous 66-step PE gate passed and the 20-commit graphics batch was advanced to staging. This new branch adds packed mip layout with bounded allocation and per-resource level count, subresource-indexed buffer/texture copies and one-subresource footprint queries. Mip textures require whole-resource transitions (ALL_SUBRESOURCES); mixed subresource states, multi-subresource footprint arrays and mip texture-to-texture copies are intentionally refused. The single-level behavior remains unchanged outside opt-in DXIL. Native mip draw binding and public rendering qualification follow separately. Changes unverified.


### Native explicit LOD draw integration

The prior graphics batch passed all twelve DXC/native QEMU steps (47984218448); hosted PE is still running. A dynamic sampler PSO now first attempts the prior mip-zero compiler and, when needed, compiles explicit LOD operations. The immutable captured sampler carries a finite nonnegative MaxLOD; MinLOD remains zero. The transaction constructs the exact resource mip-chain view and selects the mip shader path only for an explicit-LOD program, while old programs read level zero. No mutable global sampler state is introduced. The new implementation is unverified and still needs native real-DXC mip draw/copy qualification. Static samplers remain mip-zero restricted.


### Native explicit mip qualification

Added a genuine DXC SampleLevel(...,1) fixture and shared supervisor hosted/native draw oracle. A second mip is populated through the public CopyTextureRegion method, and the same shader tests point/linear level-one output and MaxLOD=0 clamping with rollback failures. The texture allocation in this test is a supervisor fixture; public committed-resource creation/footprint and independent multi-mip PE tests still require qualification. Changes are not yet tested.


## Virtio 3D render and fenced readback bring-up

The new opt-in virtio-3d-render-self-test goes beyond capability enumeration: it creates a VirGL context, small RGBA8 render resource and surface, submits two fixed clear commands through the protected queue, transfers each result back into a kernel-owned page, independently checks all 256 pixels and the unused guard bytes, destroys objects/context and requires the existing reset and DMA shutdown before recycling pages. Only fixed kernel-authored commands are accepted. The packet layout was checked against the public Virtio GPU UAPI and VirGL protocol/encoder definitions; no third-party source was incorporated. The probe has not run on a GL-capable host. Even successful virtual clear/readback would not establish physical GPU acceleration, a general shader compiler, or a native NVIDIA/AMD/Intel driver. A host software renderer may pass; physical qualification requires a separately confirmed hardware backend and direct native device tests.


## Native mip subresource states and original Windows clients

The prior explicit mip draw gate passed 12/12 real DXC/native QEMU steps (47985549700). This branch adds independent tracked mip subresource states, transactional per-level transitions and texture-to-texture copies between distinct resources. New d3dmip.exe clients use public COM committed-resource allocation with two levels, disjoint upload footprints, independent MaxLOD settings and full padded readback, plus the existing stale resource checks. The new native PE gate requires both isolated processes to complete. These additions are not yet qualified. Same-resource subresource copies and generalized full DirectX conformance remain outside the restricted path.


### Multi-subresource footprints and independent CI

Added bounded arrays of up to eight mip footprints, with per-entry row count/row size, 512-byte placement and checked aggregate size; nonoverlapping guest output validation and invalid-query sentinel are preserved. Regression tests exercise mixed per-level transitions, copy isolation and rollback. A dedicated virtio GL CI workflow builds the opt-in renderer and runs the actual clear/readback probe using a software GL host, explicitly not counting it as physical acceleration. The focused DXC workflow is also enabled on this branch to run the mip tests and original PE gate without cancelling the previous staging regression. Both new suites require qualification before merge.

The first dedicated GL boot test built successfully, but the host QEMU process aborted in EGL context switching before the 3D probe returned. The dual-console GTK issue is documented upstream (https://gitlab.com/qemu-project/qemu/-/issues/1727). The dedicated 3D mode now uses only the virtio GL display, with the expected read-only PCI family adjusted accordingly; the old 2D configuration is unchanged. Retest required; no acceleration pass is claimed.


## Dynamic sampler LOD ranges and fractional native mip interpolation

The preceding mip subresource/PE qualification passed all 12 DXC/native steps (47986384660) and the preceding staging PE regression passed. Dynamic sampler PSOs now always compile explicit SampleLevel operations into the mip-capable path, including constant zero LOD; this allows nonzero MinLOD to work consistently. Immutable sampler captures validate finite nonnegative MinLOD <= MaxLOD, and clamp the shader LOD before texture-chain selection. Added regression tests for both limits and a fractional-level native trilinear full-pixel oracle. Static samplers still accept mip-zero only. New changes are unverified.


### Virtual GPU backend retest and local hardware-capable host entry point

Both GTK test runs failed inside the QEMU host EGL context, not in a completed GPU rendering oracle. Switch the default GL test to SDL/X11, retaining an explicit GTK override, and add serial markers before queue negotiation, capability queries and context creation. The new `bash scripts/qualify_virtio_3d_host.sh hardware` entry point refuses recognized software GL renderers and requires an active hardware-capable local GL session; its positive result still requires independent QEMU GPU-engine evidence before being classified as accelerated virtual rendering. It cannot establish a native physical GPU driver. The software CI and local test do not install packages, pass through raw PCI hardware, or modify host device ownership. No direct physical device access is available here.


## Virtual GPU region-copy qualification

SDL/X11 resolved the previous GTK host EGL failure: workflow 48044224153 passed all eight steps with Mesa llvmpipe, including independent 3D clear/readback and DMA shutdown. A new fixed supervisor probe creates a second device resource and surface, clears it to a distinct color, copies a non-square interior region using the VirGL resource-copy command, and verifies all pixels of both source and destination plus both backing-page guards. The command layout is based on the public VirGL protocol (https://android.googlesource.com/platform/external/virglrenderer/+/68429e8e1106d0861d9f9f180583bd8381b8bf96/src/virgl_protocol.h). It retains monotonic fences and explicit object teardown. This extends device-side resource operations; it does not yet qualify general shader execution or physical GPU acceleration. New region-copy test unverified.


## Virtual programmable draw probe

The previous device-side region copy passed all eight virtual-render CI steps. The next fixed supervisor-owned probe creates a vertex buffer, vertex elements, two original small TGSI shader programs, viewport, blend, rasterizer and depth/stencil state. It executes a six-vertex centered quad, with fragment arithmetic producing a distinct color, and checks every inside/outside pixel and the DMA guard region. Public VirGL protocol encodings were consulted; no third-party source was incorporated. The new probe is not yet qualified, does not accept application shaders, and does not prove physical GPU execution. General DXIL translation, scheduling and physical driver support remain outstanding.


## Bounded DXIL-to-TGSI shader lowering (development branch)

Adds a no-allocation textual lowering path for validated resource-free, straight-line float4 DXIL: scalar constants, add, subtract and multiply, and output lane mapping. It refuses resource instructions, forward references, nonfinite constants and unsupported shader stages, and clears a partially written output on overflow. The inspector can emit TGSI from genuine DXC vertex/fragment shaders; tests cover operand mapping and the output budget. This is an offline compiler step, not yet connected to native device PSOs or GPU execution; the programmable fixed VirGL draw probe is a separate qualification gate. General DXIL, physical GPU drivers, and physical execution remain outstanding.


### Native runtime translation and device execution gate

The fixed programmable virtual draw passed 8/8 steps in workflow 48048221924. A separate opt-in native fixture now embeds genuine DXC SM6 shaders, validates their container/linkage and resource-free program at runtime, lowers to bounded TGSI and submits it using continuation packets. The full 16x16 readback must match independent position-derived color arithmetic, with guard bytes preserved. The new CI workflow obtains the same checksum-pinned DXC release already used in the project. Software-host virtual GPU qualification remains distinct from physical GPU acceleration. This batch is unverified, uses trusted fixture bytecode rather than arbitrary application PSOs, and does not admit native hardware drivers.

The first native DXIL-to-virtual-device gate passed the synthetic translator unit test and genuine vertex translation but rejected the partial-input pixel fixture in the existing strict DXIL verifier before any GPU submission. Replaced it with the existing qualified strict arithmetic shader pattern (all four input lanes used, explicit precise multiply) and adjusted the independent color oracle. Retest required.


### Physical-host virtual GPU evidence

The optional local hardware test now requires positive process-attributed render-engine activity from Linux DRM fdinfo counters (https://www.kernel.org/doc/html/latest/gpu/drm-usage-stats.html) or NVIDIA graphics-process SM samples (https://docs.nvidia.com/deploy/nvidia-smi/). It deduplicates clients, requires a physical driver and PCI identity for DRM, ignores copy-only engines and rejects GPU-wide or unrelated process utilization. Missing evidence fails hardware qualification rather than crediting software rendering. Parser tests cover wrong driver, malformed fields, duplicate IDs, missing deltas and wrong PID. No direct physical hardware test was possible in the development environment. This is host-assisted virtual rendering evidence, not direct sysVoid GPU driver completion.

The strict compiler fixture and native EFI build passed. The first runtime translation attempt stopped after the kernel entered shader translation, before a translated draw was confirmed. The new virtio DXIL feature was still using the normal 1 MiB bootstrap stack, unlike the existing 4 MiB DXIL qualification image. It now shares that opt-in larger stack and verifies the canary before upload and draw, with phase-level diagnostics. This is a suspected stack-budget correction, not a verified root cause or pass. Retest required.


## Default offline GPU development profiles

The translated DXC virtual device qualification passed 9/9 (48049706426), and the prior staging DXC and hosted PE workflows passed. Advanced that verified virtual backend to staging. This branch embeds NVIDIA, AMD and Intel development profiles in the boot kernel and includes all three on preview ISO/ESP media. PCI display inventory and installer selection run even in the normal preview build, without binding physical hardware. Hybrid adapters are retained independently. No executable vendor drivers or firmware are shipped by this change; native driver implementation and the real disk-writing installer remain outstanding. Changes await qualification.

### Read-only physical GPU resource inventory

Normal boot additionally captures exact PCI identity, subsystem IDs, assigned 32/64-bit BAR addresses and PCIe/MSI/MSI-X capability offsets for detected NVIDIA, AMD and Intel display adapters. Malformed or unavailable resource snapshots preserve detection but mark inventory incomplete and leave drivers unbound. No BAR sizing writes, mappings, DMA, interrupt enablement or device-specific register operations are performed. Hosted tests cover all three vendor identities, malformed capability chains and changed PCI identities. New CI builds the ordinary preview and checks actual profile bytes in the ISO and its appended ESP, then requires the catalog markers in a QEMU boot. These are installer preparation and driver bring-up prerequisites, not functioning GPU drivers.


## Native GPU firmware resource contract

The earlier offline catalog/ISO suite passed 9/9 (48052727598). This branch captures firmware-provided PCI BAR lengths using the read-only UEFI PCI I/O GetBarAttributes call, accepts only bounded identity-translated memory descriptors, checks natural alignment and overlap, and frees returned firmware allocations. The final EFI memory map must explicitly classify every byte as MMIO, with no overlap with other enumerated GPU resources; missing information fails closed. The check is diagnostic only, and neither maps memory nor grants access. Hosted tests include malformed/truncated descriptors, alignment, overflow, overlapping apertures, map gaps and RAM conflicts. UEFI 2.11 PCI I/O protocol is the reference: https://uefi.org/specs/UEFI/2.11/14_Protocols_PCI_Bus_Support.html. Physical firmware and vendor-device qualification remain pending; no executable vendor driver is claimed.


### GPU interrupt and DMA foundation

The previous firmware resource catalog gate passed 9/9 (48053459694) and hosted PE 66/66 (48052877357). Added read-only MSI/MSI-X capability decoding, vector count checks, table and pending-array range validation against known BAR apertures, and normal boot diagnostics. The MSI-X layout reference is https://docs.altera.com/r/docs/683297/current/implementing-msi-x-interrupts. Added a standalone bounded software DMA mapping ledger with device-scoped generation tokens, aligned address bounds, IOVA and physical range overlap rejection within a ledger, and explicit prepare/publish/retire/invalidation transitions. Retiring mappings cannot be reused. The ledger is not an IOMMU backend: it cannot pin physical pages, prevent DMA, prove invalidation completion, or isolate across domains by itself, and is not connected to hardware. Both additions need qualification; vendor devices remain unbound. Main unchanged.


## IOMMU discovery and offline translation table preparation

The previous MSI/MSI-X and DMA ledger qualification passed 9/9 (48054615587). The new branch reads the UEFI ACPI 2.0 root pointer and validates bounded RSDP/XSDT/DMAR/IVRS data before any device initialization; reads are restricted to ACPI reclaim/NVS in the final memory map. Unit addresses and segments are recorded only as diagnostics. Intel DMAR scope data are structurally checked; neither Intel nor AMD requester routing/reserved-memory requirements are resolved. A separate offline Intel VT-d legacy four-level 4 KiB page-table image encoder supports checked 48-bit IOVA, read/write permissions, atomic edits and rollback, bounded page pool and page-table self-overlap rejection. This is not a live hardware backend, pinning layer, or proof of DMA isolation. New tests and an emulated Intel IOMMU discovery boot gate were added. Reference: Intel VT-d architecture specification https://cdrdv2-public.intel.com/774206/vt-directed-io-spec%20.pdf and AMD IOMMU specification 48882. Physical hardware activation remains disabled. Main unchanged.

Added the separate QEMU AMD-Vi boot oracle, requiring the real firmware IVRS discovery marker while explicitly leaving translation disabled. QEMU command-line reference: https://www.qemu.org/docs/master/system/invocation.html. It is distinct from a native AMD Radeon GPU driver and remains unverified until its CI run completes.
