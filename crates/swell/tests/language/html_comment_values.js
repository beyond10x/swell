// sec-html-like-comments: normal "1|undefined|8|10|true/2|4|16/0|1|true:3:k|7"
var log = [];
var x = 1 <!-- 2
log.push(x);
function r() { return <!-- x
  1 }
log.push(String(r()));
var d = 7; var c = function (v) { return v + 1; };
var q = c <!-- c
(d);
log.push(q);
var y = 10;
y
--> y = 99
log.push(y);
var z = 3; var w = z /* a */ --> 0;
log.push(w + "/" + z);
var u = 4; var v = u /*
*/ --> y
log.push(v);
var s = 8, t = 1; var o = s <<!-- t;
log.push(o + "/" + t);
log.push(`${ 1 <!-- x
}`);
log.push(/<!--/.test("<!--") + ":" + "-->".length + ":" + /* <!-- */ "k");
var k = 7
/* a */ --> k = 0
log.push(k);
log.join("|");
