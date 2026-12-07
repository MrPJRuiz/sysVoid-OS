define <3 x i32> @arithmetic(<3 x i32> %a, <3 x i32> %b, i1 %c) {
entry:
  %r = select i1 %c, <3 x i32> %a, <3 x i32> %b
  ret <3 x i32> %r
}
