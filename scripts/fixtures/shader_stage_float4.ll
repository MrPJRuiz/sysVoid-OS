; Private float4 stage ABI, not a standard DXIL shader.
define <4 x float> @arithmetic(<4 x float> %a, <4 x float> %b) {
entry:
  %sum = fadd <4 x float> %a, %b
  ret <4 x float> %sum
}
