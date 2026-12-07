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
