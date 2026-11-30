// Written for the story:weak-ref-and-kept-objects.
/*---
description: >
  A collection asked for with $262.gc() inside a promise job leaves a target the job read with
  deref(): the kept list is cleared only when the checkpoint that runs the job returns.
flags: [async]
---*/

var target = {};
var ref = new WeakRef(target);
target = undefined;

Promise.resolve().then(function () {
  var seen = ref.deref();
  seen = undefined;
  $262.gc();
  $262.gc();
  var answer = typeof ref.deref();
  var other = {};
  var otherRef = new WeakRef(other);
  other = undefined;
  $262.gc();
  var otherAnswer = typeof otherRef.deref();
  if (answer === "object" && otherAnswer === "object") {
    $DONE();
  } else {
    $DONE(new Test262Error("cleared inside the job: " + answer + "," + otherAnswer));
  }
});
