// Written for the tests of swell-test262.
/*---
description: >
  A case that makes WeakRefs (and a FinalizationRegistry where the engine has one), drops their
  targets, calls $262.gc() and ends by throwing a Test262Error whose message is the transcript
  of its deref() answers, so that the cause field of its run line carries the bytes the two
  runs of the case are compared by.
---*/

var log = [];
var target = {};
var ref = new WeakRef(target);
if (typeof FinalizationRegistry === "function") {
  new FinalizationRegistry(function () {}).register(target, "held");
}
var symbol = Symbol("s");
var symbolRef = new WeakRef(symbol);
target = undefined;
symbol = undefined;
log.push(typeof ref.deref());
$262.gc();
log.push(typeof ref.deref());
log.push(typeof symbolRef.deref());
$262.gc();
$262.gc();
log.push(ref.deref() === undefined ? "gone" : "kept");
throw new Test262Error(log.join(","));
