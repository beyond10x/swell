---
format: aep.planning-md/3
id: review-result:fncaller-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit fncaller after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:annexb-function-caller
revision: 1
---
Coordinator's read of the unit `fncaller` (`story:annexb-function-caller`, wave big-4,
slice 18) after one adversary pass and one correction, 2026-11-30. Verdict: ready to
merge into the wave branch.

What the unit is. An ordinary non-strict function made by a declaration, an expression
or `Function(...)` gets an own data property `caller` with { [[Value]]: undefined,
[[Writable]]: false, [[Enumerable]]: false, [[Configurable]]: true }, added at the end
of `instantiate_function` (`crates/swell/src/object/ecmascript_function.rs`, 17 added
lines, the only source change) after `length`, `name` and `prototype`. A strict
function, an arrow, a method, an accessor, a generator, an async function and a class
constructor have none and find the accessor of `%Function.prototype%` whose getter and
setter are `%ThrowTypeError%`. The value is never a function
(`#sec-forbidden-extensions`); the real caller is not built. Two commits on the base
`c4a79e4a`: `572cd63f` and `9762b9f3` (the correction, tests only). 5 files.

Pass 1 (on `572cd63f`): no defect in the engine, three findings on the tests.

- The unit's word for the descriptor could not tell an own accessor with both halves
  undefined from the data property: that mutant passed the unit's tests.
- No test of the unit pinned the key order (`caller` after `length`, `name`,
  `prototype`).
- Two older tests the unit had edited to a prefix check (`classes.rs`,
  `computed_names_and_object_spread.rs`) accepted any key after `prototype`.
- What held: every kind of function has or lacks the property as the clause says, the
  property is ordinary (it can be deleted and redefined), making a function spends no
  step for it, the bytes of the property are charged and given back.

Correction (`9762b9f3`): the pass's seven cases are the unit's (two dropped as
duplicates of the older tests made exact, one merged); the word reads `=undefined` for
a data property and `get/set` for an accessor; the first test asserts
`Reflect.ownKeys(declaration).join() === "length,name,prototype,caller"`; the two older
tests compare the whole key list per mode again. Three mutants (an accessor in place of
the data property, `caller` before `length`, the test of strictness removed) each fail
`a_sloppy_function_has_an_own_undefined_caller_and_a_strict_one_has_none`
(`builtins_function.rs:499`) and others. The filter of the correction: 172 passed in
the default mode, 169 with a collection at every safe point; `swell-test262`: 87
passed.

The heap readings the pass asked about. After a run that ended in the memory budget,
`heap_bytes()` stays 114,688 bytes above its reading before the run (399,706 to
514,394), with the property and with it planted off, for a sloppy function, a strict
one and a plain object alike; `live_bytes()` comes back to its reading (287,055).
`heap_bytes()` is documented as the capacity of the arenas, which stays charged. The
coordinator reads it as the unit does: capacity the run grew, not bytes of the
property. The test asserts what holds (`live_bytes()` equal before and after).

Read by the coordinator on `9762b9f3`: the diff of `ecmascript_function.rs`, the diff
of the step pin in `proxy_shape_traps.rs` (the for-in over a function with a named key
visits one more key: 69 to 70), the reports.

The part run of the story on `9762b9f3`: `test262-slice 18 23 23 0 0 23 23 0 0`,
`passed 23 bound 23 B 0 F 23 R 0`. Thirteen cases that assert a value of `caller` stay
out of the run by name (the token `caller-value`, written by the close of slice 19).
`task test-realm-sizes` ran once before the correction: the unit's tests green, one
older test red (`builtins_bigint_json_and_number::json_stringify_at_the_memory_budget`,
size 200, with a collection at every safe point), not edited by the unit. Not run by
the coordinator: the gate and the full run.
