---
format: aep.planning-md/3
id: review-result:bigjson-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit bigjson after two adversary passes: ready to merge'
relations:
- reviews: story:bigint-json-number-and-joined-cases
revision: 1
---
Coordinator's read of the unit `bigjson` (`story:bigint-json-number-and-joined-cases`,
wave big-3, slice 12, order 9) after two adversary passes and two corrections, 2026-11-29.
Verdict: ready to merge into the wave branch, after the four units it was cut from.

What the unit is. `JSON.stringify` of a BigInt (SerializeJSONProperty steps 2, 4 and 10),
`Number ( value )` of a BigInt (step 1.b) and the tests of the joined cases: an operator
given a BigInt object or an object whose `valueOf` answers a BigInt, which needed no code
of this unit. With it the list `PENDING` of `bigint_values.rs` is empty: no source of the
fault table ends in an engine fault.

The branch `impl/bigjson`, base `23e3e7f0` (a join of the coordinator: the head of the
values unit with the units of comparison, arithmetic and the constructor merged, each
read), head `e28d6dd1`, three commits; 5 files, 2,164 lines added and 14 removed;
`crates/swell/tests/builtins_bigint_json_and_number.rs` 2,096 lines with 24 tests:

- `5b122a72`, the unit's work (5 files, 390 lines added and 14 removed; 6 tests).
- `09ec2563`, correction 1 (2 files, 1,734 lines added and 62 removed: `number.rs` and
  the tests). It was begun by one implementor and finished by a second that took the
  tree over after the first was stopped from outside.
- `e28d6dd1`, correction 2 (1 file, 102 lines added, tests only).

The engine, as built. In `builtins/json/mod.rs` step 2 reads `toJSON` for an Object or a
BigInt (GetV: the lookup on the wrapper ToObject makes, the BigInt the receiver); step 4
knows a BigInt object of any realm; step 10 throws the `TypeError` "Do not know how to
serialize a BigInt" from `json_bigint_error`, out of line. In `builtins/number.rs` steps
1.b and 1.c are behind one call, `numeric_to_number`, out of line: a Number is answered,
a BigInt is charged a step per limb (`to_f64_cost`) and then converted
(`BigInt::to_f64`, ties to even, the infinities from 2^1024 - 2^970 on), anything else is
the fault.

Deviations from the story's text, which stand:

- The story has step 4 hand the BigInt of a BigInt object on and step 10 throw. The unit
  throws the `TypeError` of step 10 at step 4: the variant of step 4 carries no BigInt,
  because carrying it grew the frame of `json_serialize_property`, which every `toJSON`
  re-entry pays, from 1,952 to 2,080 bytes in the `stack-debug` build. Between the two
  steps the pinned draft only reads the value's type. Pass 1 compared the error's kind,
  realm and message and the order of the logged calls at 9 places for `1n`, `Object(1n)`
  and a large BigInt object, in a second realm and around the re-entry depth: the same.
- The frame of `number_constructor` is 456 bytes, 32 over the base's 424 (536 on the
  first commit). The constructor matches the completion of the call and does not take it
  by `?`, which reads 488, under `#[expect(clippy::question_mark)]` with its reason. The
  correction's target of 440 is not met; the 32 bytes are the call's completion. I take
  it: `new Number(o)` re-enters script far below the `toJSON` path that sets the stack
  constant, the stack lane exits 0, and `host/limits.rs` is unchanged.

Pass 1 (on `5b122a72`): green, 16 cases added, none failing, 3 findings, 2 of the unit
and 1 older; 14 mutants planted, 13 fail a test of the unit. The findings: the frame of
`number_constructor` had grown and the unit had not read it; the charge moved behind the
conversion passes every test and cannot be told apart by a script or a host (the same
steps, the same refusal, nothing allocated); two rows of the fault table (`WeakRef`,
`FinalizationRegistry`) answer a `ReferenceError` because neither global exists yet,
which is older than the unit and no BigInt arm. What held: `Number` of 212 values against
a rounding written in the test; the steps by limbs and the refusal one step short, the
agent answering after; `JSON.stringify` refused at every step budget below the entry's
and at the memory budget with everything given back; the lookup wrapper given back over
10,000 calls; 16 operators, `Number` and `JSON.stringify` with a BigInt held only by the
operation across collections.

Rulings of correction 1, which the unit built in `09ec2563`:

- The 16 cases join the unit; one row is dropped as a duplicate of the unit's own test.
- With a collection at every safe point most tests run a named subset, so that no test
  is over 1.5 CPU seconds there and the file's sum is under 6 (it was about 11.6 with
  the cases as written): 2.7 s in the default mode and 4.8 s with collections, lowest of
  three on the build node. The default mode runs every input.
- One attempt on the frame, as above.
- The two rows of the fault table stay: the table asserts "no fault". They are a note
  for the close of the slice, no draft: the globals come with their own slice.

Pass 2 (on `09ec2563`): no failing case among 144 in each mode, 2 cases added, 1 finding
(low): a constant extra step in the charge of `Number` of a BigInt passed every test,
because the step tests compared BigInts with each other; its new case reads against
`Number` of a Number. No assertion of the 16 cases weakened. The subsets of the collect
mode keep every path a collection can change: each place where an operator keeps its
operand has a row there, and five planted rooting defects all fail with the subsets.
`numeric_to_number` answers alike every way `Number` is entered; with `new` the
prototype is read after `valueOf`. Two arms of it cannot be reached by a script (the
Number arm and the fault arm): notes. The `#[expect]` holds: clippy fails without it.

Rulings of correction 2, which the unit built in `e28d6dd1`:

- The 2 cases join the unit; the mutant of the extra step fails
  `number_charges_a_step_per_limb_and_no_more` (10 steps against 9).
- The two arms that cannot be reached stay: a fault, not a panic, where the
  specification says a state cannot occur.

No third pass, by the wave's budget of two. What I read on `e28d6dd1` myself: the tree is
clean; `grep -ci adversary` reads 0 in the test file; 24 `#[test]` there; no line adds
`unsafe` and no manifest changed; the whole diff of `json/mod.rs` and of `number.rs`;
`PENDING` is `&[]`. The unit's runs on that head: the filter of the story's acceptance
144 passed in each mode, `cargo fmt --all -- --check`, `task clippy` and `sh
taskfiles/test-main.sh check` exit 0. On `09ec2563`, the last head with a change under
`crates/swell/src`: the stack lane exit 0 (`stack-debug: 7 passed, 0 failed, 53
skipped`); 18 mutants each fail a named test. On `5b122a72`: the part run of test262,
341 cases with 681 runs, all passed (`passed 341 bound 341 B 334 F 7 R 0`), the 43 cases
of the story's list among them; `Number`'s answers did not change after it. CPU seconds
alone, lowest of three: no test over 0.46 s in the default mode or over 0.86 s with a
collection at every safe point.

What follows at the merge: the unit merges after its four bases; the full test262 run
and the gate on the merged head, the stack lane; the epic's Out of scope line on
`Number`; the close of the slice asserts `PENDING` empty.
