// sec-math.f16round: normal "NaN|5|1.3369140625|0|65504|Infinity|0|5.960464477539063e-8|true|-Infinity|0|NaN|65504|true|true|1|-Infinity|NaN|0.00006103515625|0.00006103515625|1.0009765625|0#1|1.5|0|2|a"
var values = [Math.f16round(), Math.f16round("5"), Math.f16round(1.337), Math.f16round(5e-324),
 Math.f16round(65519.99999999999), Math.f16round(65520), Math.f16round(2 ** -25),
 Math.f16round(2 ** -25 * 1.0000000000000002), Object.is(Math.f16round(-0), -0),
 Math.f16round(-65520), Math.f16round(null), Math.f16round("abc"), Math.f16round(65504),
 Object.is(Math.f16round(-5e-324), -0), Object.is(Math.f16round(-(2 ** -25)), -0),
 Math.f16round(true), Math.f16round(-Infinity), Math.f16round(NaN),
 Math.f16round(2 ** -14), Math.f16round(2 ** -14 - 2 ** -25),
 Math.f16round(1 + 2 ** -11 + 2 ** -40), Math.f16round(1 + 2 ** -11) - 1].join("|");
var calls = 0;
var r = Math.f16round({ valueOf() { calls++; return 1.5; } });
var order = "";
var s = Math.f16round({ valueOf() { order += "a"; return 2; } }, { valueOf() { order += "b"; return 3; } });
var once = calls + "|" + r + "|" + Math.f16round.call(undefined, 1.5) * 0 + "|" + s + "|" + order;
values + "#" + once;
