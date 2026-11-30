// sec-initializers-in-forin-statement-heads: the initializer is put to the var once, before the head expression
for (var a = 0 in o) ;
function h() { for (var b = 1 in o) ; return b; }
