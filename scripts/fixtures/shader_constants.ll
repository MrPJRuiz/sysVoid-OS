define i32 @arithmetic(i32 %a) {
entry:
  %sum = add i32 %a, -3
  %result = mul i32 %sum, 5
  ret i32 %result
}
