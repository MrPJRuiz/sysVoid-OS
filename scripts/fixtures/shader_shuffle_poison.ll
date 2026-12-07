define <2 x i32> @arithmetic(<2 x i32> %a, <2 x i32> %b) {
entry:
  %r = shufflevector <2 x i32> %a, <2 x i32> %b, <2 x i32> <i32 0, i32 poison>
  ret <2 x i32> %r
}
