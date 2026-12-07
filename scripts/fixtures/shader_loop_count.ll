define i32 @arithmetic(i32 %limit, i32 %seed) {
entry:
  br label %loop
loop:
  %i = phi i32 [ 0, %entry ], [ %next, %loop ]
  %acc = phi i32 [ %seed, %entry ], [ %sum, %loop ]
  %next = add i32 %i, 1
  %sum = add i32 %acc, %next
  %again = icmp ult i32 %next, %limit
  br i1 %again, label %loop, label %done
done:
  ret i32 %sum
}
