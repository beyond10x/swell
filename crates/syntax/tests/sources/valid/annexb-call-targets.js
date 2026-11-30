// sec-runtime-errors-for-function-call-assignment-targets: parses
// sloppy-only
f() = 1;
f() += 1;
f()++;
++f();
f()--;
--f();
for (f() in x) {}
for (f() of x) {}
async() = 1;
async() += 1;
async function a(x) { for await (f() of x) {} }
f() **= 1;
f() <<= 1;
f() >>>= 1;
