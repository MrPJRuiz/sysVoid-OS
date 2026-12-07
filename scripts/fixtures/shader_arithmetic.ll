; Original, intentionally tiny pure scalar LLVM arithmetic fixture.
; No wrapping flags, globals, attributes, memory operations or calls.
define i32 @arithmetic(i32 %a, i32 %b) {
entry:
  %sum = add i32 %a, %b
  %result = xor i32 %sum, %b
  ret i32 %result
}
