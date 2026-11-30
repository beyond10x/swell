// sec-math.f16round: normal "1|f16round|true|false|true|1|function|false|true|false|true|0|true"
var d = Object.getOwnPropertyDescriptor(Math, "f16round");
var n = Object.getOwnPropertyNames(Math);
var l = Object.getOwnPropertyDescriptor(Math.f16round, "length");
var nm = Object.getOwnPropertyDescriptor(Math.f16round, "name");
var construct;
try {
  new Math.f16round(1);
  construct = "constructed";
} catch (e) {
  construct = e instanceof TypeError;
}
[Math.f16round.length, Math.f16round.name, d.writable, d.enumerable, d.configurable,
 n.indexOf("f16round") - n.indexOf("fround"), typeof d.value,
 Object.prototype.hasOwnProperty.call(Math.f16round, "prototype"),
 l.configurable, l.writable, nm.configurable, Object.keys(Math).length, construct].join("|");
