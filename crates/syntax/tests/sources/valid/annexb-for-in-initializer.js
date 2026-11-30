// sec-initializers-in-forin-statement-heads: parses
// sloppy-only
for (var a = 0 in x) {}
for (var b = (1, 2) in x, y) {}
for (var c = function () {} in x) body();
