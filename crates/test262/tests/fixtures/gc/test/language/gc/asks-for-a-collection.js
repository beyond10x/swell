// Written for the tests of swell-test262.
/*---
description: >
  $262.gc is a function of the realm's $262 that answers undefined and asks for a collection.
  A WeakRef makes its target a kept object until the microtask checkpoint after the script
  returns (ClearKeptObjects), so the target a case dropped is still answered by deref() after
  $262.gc() in the same script, as many times as the collection runs.
---*/

assert.sameValue(typeof $262.gc, "function", "gc is a member of $262");
assert.sameValue($262.gc.name, "gc", "its name");
assert.sameValue($262.gc.length, 0, "its length");

var target = {};
var ref = new WeakRef(target);
target = undefined;
assert.sameValue($262.gc(), undefined, "gc answers undefined");
var seen = ref.deref();
assert.sameValue(typeof seen, "object", "the target is kept after the collection");
seen = undefined;
$262.gc();
$262.gc();
assert.sameValue(typeof ref.deref(), "object", "and after two more");
