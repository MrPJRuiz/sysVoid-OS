define <3 x i32> @arithmetic(<3 x i32> %a) {
entry:
  %v = extractelement <3 x i32> %a, i32 2
  %x = add i32 %v, 7
  %r = insertelement <3 x i32> %a, i32 %x, i32 0
  ret <3 x i32> %r
}
