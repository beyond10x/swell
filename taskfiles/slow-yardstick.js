// The fixed work of the lane slow's yardstick (taskfiles/test262.yml, task slow-test262): calls
// of functions by builtins, property reads of objects and globals, and Strings, the work that
// none of the cuts of story slow-test262-keeps-room-under-its-bound-on-the-slower-runner
// helps. Its CPU seconds per run are the unit the test262 run's CPU seconds are read in; a
// change to this file, or to the engine's speed on it, moves the unit, and the bound is
// measured again on the code the forge read.
var o = { a: { b: 1 }, c: 2, d: "xy" };
var n = 0;
function g(x, i) {
  n = n + o.a.b + o.c + x.length + o.d.length;
}
var arr = new Array(2000).fill("ab");
for (var k = 0; k < 80; k++) arr.forEach(g);
var points = [];
for (var k = 0; k < 400; k++) points.push({ x: k, y: k * 2, tag: "p" + k });
var total = 0;
function score(p) { return p.x + p.y + p.tag.length; }
function pick(p) { return p.tag.charCodeAt(0) === 112; }
for (var r = 0; r < 70; r++) {
  total = total + points.filter(pick).map(score).reduce(function (a, b) { return a + b; }, 0);
}
if (n !== 1120000 || total !== 16862300) throw new Error("slow-yardstick: " + n + " " + total);
