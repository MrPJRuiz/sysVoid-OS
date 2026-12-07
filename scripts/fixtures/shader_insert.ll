define <4 x float> @arithmetic(<4 x float> %a, float %b, i32 %index) {
entry:
  %v = insertelement <4 x float> %a, float %b, i32 %index
  ret <4 x float> %v
}
