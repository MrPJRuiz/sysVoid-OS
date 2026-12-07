define <2 x float> @arithmetic(<2 x float> %a, <2 x float> %b) {
entry:
  %c = fcmp olt <2 x float> %a, %b
  %r = select <2 x i1> %c, <2 x float> %a, <2 x float> %b
  ret <2 x float> %r
}
