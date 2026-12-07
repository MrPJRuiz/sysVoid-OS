define i32 @arithmetic(i32 %a, i32 %b, i1 %c) {
entry:
  br i1 %c, label %yes, label %no
yes:
  %sum = add i32 %a, %b
  br label %join
no:
  %diff = sub i32 %a, %b
  br label %join
join:
  %r = phi i32 [ %sum, %yes ], [ %diff, %no ]
  %s = phi i32 [ %a, %yes ], [ %b, %no ]
  %out = add i32 %r, %s
  ret i32 %out
}
