// sec-source-text-module-record-initialize-environment: each import binding is a slot of the module environment before every other, each request once, and a read of it checks its binding's state
var v = a + b + d;
import a, { b, c as d } from "m";
import "n" with { type: "json" };
import { b as e } from "m";
