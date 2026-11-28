// sec-source-text-module-record-initialize-environment: a function declaration of the top level is a slot that InitializeEnvironment fills before the body runs, so a call before it reads the slot
f();
export function f() { return g; }
function g() {}
