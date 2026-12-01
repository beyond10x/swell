// sec-exports-runtime-semantics-evaluation: export from, export star and export of a list compile to nothing; their entries are the module's
export { a } from "m";
export { b as c, d } from "n";
export * from "m";
var e;
export { e, e as "f g" };
