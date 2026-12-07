define float @arithmetic(float %a) {
entry:
  %sum = fadd float %a, 1.5
  %result = fmul float %sum, 2.0
  ret float %result
}
