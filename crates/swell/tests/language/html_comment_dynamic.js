// sec-html-like-comments: normal "undefined|1|8|true|-->|9|1|function|function|SyntaxError|SyntaxError|SyntaxError|SyntaxError|SyntaxError|SyntaxError"
var log = [];
log.push(String(eval("-->")));
log.push(eval("1\n--> 2"));
log.push(eval("  /* c */ --> x\n8"));
log.push(eval("/-->/.test('-->')"));
log.push(eval("`-->`"));
log.push(eval("--> a\n--> b\n9"));
log.push(new Function("--> x\n return 1")());
log.push(typeof Function("a", "-->"));
log.push(typeof Function("\n-->", ""));
function thrown(f) { try { f(); return "none"; } catch (e) { return e.name; } }
log.push(thrown(function () { Function("-->", ""); }));
log.push(thrown(function () { Function("a /*", "*/ --> b"); }));
log.push(thrown(function () { Function("a", "*/ --> b"); }));
log.push(thrown(function () { eval("x = 1; --> 0"); }));
log.push(thrown(function () { eval("1 /* c */ --> 0"); }));
log.push(thrown(function () { (0, eval)("1; --> 0"); }));
log.join("|");
