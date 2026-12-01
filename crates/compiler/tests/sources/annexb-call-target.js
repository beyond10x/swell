// sec-runtime-errors-for-function-call-assignment-targets: the call is evaluated, its value dropped, and the reference throws before the right side
f() = g();
f() += 1;
f()++;
for (f() in o) ;
