define i32 @arithmetic(i32 %a, i1 %c) {
entry:
  br label %loop
loop:
  br i1 %c, label %loop, label %done
done:
  ret i32 %a
}
