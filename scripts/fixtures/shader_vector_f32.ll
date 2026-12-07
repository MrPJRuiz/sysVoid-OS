define <4 x float> @arithmetic(<4 x float> %a, <4 x float> %b) {
entry:
  %sum = fadd <4 x float> %a, %b
  %result = fmul <4 x float> %sum, %b
  ret <4 x float> %result
}
