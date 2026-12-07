define i32 @arithmetic(i32 %a, i32 %b, i1 %c) {
entry:
  br i1 %c, label %yes, label %no
yes:
  %sum = add i32 %a, %b
  ret i32 %sum
no:
  %diff = sub i32 %a, %b
  ret i32 %diff
}
