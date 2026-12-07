define <4 x float> @arithmetic(<2 x float> %a, <2 x float> %b) {
entry:
  %r = shufflevector <2 x float> %a, <2 x float> %b, <4 x i32> <i32 1, i32 2, i32 0, i32 3>
  ret <4 x float> %r
}
