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
