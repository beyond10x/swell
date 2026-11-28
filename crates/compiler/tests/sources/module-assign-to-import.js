// sec-module-environment-records: an import binding is immutable, so an assignment to it throws the TypeError of a const binding
import { a } from "m";
a = 1;
function f() { a++; }
