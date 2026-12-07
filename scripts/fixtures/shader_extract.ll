define float @arithmetic(<4 x float> %a, i32 %index) {
entry:
  %v = extractelement <4 x float> %a, i32 %index
  ret float %v
}
