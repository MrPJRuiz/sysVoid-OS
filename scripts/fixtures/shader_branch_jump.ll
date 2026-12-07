define i32 @arithmetic(i32 %a, i32 %b) {
entry:
  %sum = add i32 %a, %b
  br label %next
next:
  %result = mul i32 %sum, %b
  ret i32 %result
}
