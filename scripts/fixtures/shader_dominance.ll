define i32 @arithmetic(i32 %a, i32 %b, i1 %c) {
entry:
  br label %common
common:
  %sum = add i32 %a, %b
  br i1 %c, label %yes, label %no
yes:
  %r = mul i32 %sum, %b
  ret i32 %r
no:
  ret i32 %sum
}
