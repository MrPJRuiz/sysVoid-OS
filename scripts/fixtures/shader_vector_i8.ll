define <2 x i8> @arithmetic(<2 x i8> %a, <2 x i8> %b) {
entry:
  %result = add <2 x i8> %a, %b
  ret <2 x i8> %result
}
