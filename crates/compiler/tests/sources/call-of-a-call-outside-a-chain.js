// sec-function-calls-runtime-semantics-evaluation: a call whose callee is a call, outside every chain and after a closed chain, puts its this value (undefined) under the function before the callee runs
f()();
a?.b;
f()();
