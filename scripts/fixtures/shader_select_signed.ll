define i8 @arithmetic(i8 %a, i8 %b) {
entry:
  %c = icmp sgt i8 %a, %b
  %r = select i1 %c, i8 %a, i8 %b
  ret i8 %r
}
