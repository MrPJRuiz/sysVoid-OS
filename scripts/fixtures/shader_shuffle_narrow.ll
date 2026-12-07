define <2 x i32> @arithmetic(<4 x i32> %a, <4 x i32> %b) {
entry:
  %r = shufflevector <4 x i32> %a, <4 x i32> %b, <2 x i32> <i32 7, i32 1>
  ret <2 x i32> %r
}
