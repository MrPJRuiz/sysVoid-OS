define i32 @arithmetic(i32 %a, i32 %b, i32 %limit) {
entry:
  br label %loop
loop:
  %x = phi i32 [ %a, %entry ], [ %y, %loop ]
  %y = phi i32 [ %b, %entry ], [ %x, %loop ]
  %i = phi i32 [ 0, %entry ], [ %next, %loop ]
  %next = add i32 %i, 1
  %again = icmp ult i32 %next, %limit
  br i1 %again, label %loop, label %done
done:
  %scaled = mul i32 %x, 100
  %r = add i32 %scaled, %y
  ret i32 %r
}
