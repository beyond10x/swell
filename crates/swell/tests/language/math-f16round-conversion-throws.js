// sec-math.f16round: normal "true|true|true"
function throwsTypeError(f) {
  try {
    f();
  } catch (e) {
    return e instanceof TypeError;
  }
  return "no throw";
}
[throwsTypeError(function () { Math.f16round(1n); }),
 throwsTypeError(function () { Math.f16round(Symbol("x")); }),
 throwsTypeError(function () { Math.f16round({ valueOf() { return 1n; } }); })].join("|");
