---
format: aep.planning-md/3
id: review-result:bigbuiltin-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit bigbuiltin after two adversary passes: ready to merge'
relations:
- reviews: story:bigint-constructor-and-prototype
revision: 1
---
Coordinator's read of the unit `bigbuiltin` (`story:bigint-constructor-and-prototype`,
wave big-3, slice 12, order 8) after two adversary passes and two corrections, 2026-11-29.
Verdict: ready to merge into the wave branch, after the unit of the values story.

What the unit is. `%BigInt%` with NumberToBigInt, ToBigInt and StringToBigInt,
`BigInt.asIntN` and `BigInt.asUintN`, `%BigInt.prototype%` with `toString`,
`toLocaleString`, `valueOf` and its `@@toStringTag`, and the BigInt object that ToObject
makes: `crates/swell/src/builtins/bigint.rs` (395 lines), the group `BuiltinId::BigInt`,
`OrdinaryData::BigInt`, the intrinsics `BigInt` and `BigIntPrototype` and the global
`BigInt`.

The branch `impl/bigbuiltin`, base `74a3eab6` (the head of the values unit), head
`ad0dab32`, three commits; 14 files, 2,974 lines added and 44 removed;
`crates/swell/tests/builtins_bigint.rs` 2,475 lines with 29 tests:

- `0e42719d`, the unit's work (14 files, 1,253 lines added and 37 removed; 11 tests).
- `89980aea`, correction 1 (2 files, 1,496 lines added and 21 removed: the group moved
  to part e of `run_builtin`, the rest tests).
- `ad0dab32`, correction 2 (1 file, 242 lines added and 3 removed, tests only).

The order of a conversion, as built: the lower bound of the result's bit length is
compared with `bigint_bits` where it is known before computing (NumberToBigInt from the
Number's exponent, StringToBigInt from its digits, `asIntN` and `asUintN` from the bits
and the value); the steps and the temporary are charged by the cost functions of
`swell-num`; the value is computed; the record is made limited; the temporary is given
back. StringToBigInt charges a step per code unit before it reads the String. `toString`
in a radix other than 10 charges its conversion before it runs, throws the `RangeError`
of `string_length` before the String is made and charges a step per code unit of the
text. `BigInt` called with a NewTarget throws a `TypeError` before it reads its argument.

Deviations from the story's text, which stand: the control of the `asUintN` refusal is a
round trip through `asIntN` (the story's control ran out of the step budget); a method
of `String.prototype` given a BigInt primitive does not look up `@@split`, `@@replace` or
`@@search` on `BigInt.prototype` (the pinned specification looks only at an Object, and
test262 asserts it); the radix of `toString` is taken by SnapToInteger. Three tests
outside the story were fitted, because each had fitted its memory room to one size of
the realm and the lane of the realm sizes went red with six more places:
`regexp_objects::a_backtrack_stack_past_the_memory_budget_terminates_the_entry`,
`private_methods::a_direct_eval_finds_a_name_outside_ascii_and_through_escapes` and
`private_methods::instances_are_charged_to_the_memory_budget`. Pass 1 planted the defect
each of them is for and each still fails.

Pass 1 (on `0e42719d`): green, 13 cases added, none failing, 7 findings, 6 of the unit
and 1 older; 31 mutants planted, 8 of them, and one equivalent, passed its tests: the record made
without the limit in ToBigInt of a Boolean, in StringToBigInt and in `asIntN` and
`asUintN`, the edge of `string_length`, `toLocaleString` reading a radix, the held bytes
of StringToBigInt and of NumberToBigInt set to zero, and the temporary of StringToBigInt
given back before the record. One finding was the doc comment of `run_builtin` saying
nine groups a part and ten in part d. The older one: one `toString` of 8,192 limbs ran
0.763 s without reading the interrupt. What held: every value of the constructor,
`asIntN` and `asUintN` (1,218 comparisons) and `toString` in every radix from 2 to 36
(893) against a reference written apart from `swell-num`, the receivers, a second realm,
the wrapper object across collections.

Rulings of correction 1, which the unit built in `89980aea`:

- The 13 cases join the unit; the two readings marked ignored are deleted. Each of the
  eight mutants fails a named test; two new tests read the least room in which a
  conversion answers and hold the two temporaries to the byte.
- The BigInt group runs in part e of `run_builtin`: nine groups a part is the
  repository's rule, and the coordinator's brief had named part d. The stack lane ran on
  the new head, exit 0. No place of the realm moved.
- The long `toString` is not the unit's: it joins the backlog draft
  `story:an-interrupt-ends-a-long-bigint-operation-within-a-fixed-amount-of-work`.
- `to_string_in_every_radix` was split for its CPU seconds with a collection at every
  safe point (1.43 s to 0.62 s), every radix and value kept.

Pass 2 (on `89980aea`): green, 2 cases added, none failing, 3 findings: nothing counts
the groups of a part of `run_builtin` (older than the unit); two refusals of the memory
budget were not followed by a reuse of the agent; the String test of the temporary rests
on a premise about the heap's growth. All 7 findings of pass 1 closed or decided; no
assertion of the 13 cases weakened. Every mutant of the pass that changes behaviour
fails a test; two are equivalent. What held: each function of the group through a call,
`new`, `Reflect.construct`, `call`, `apply`, a bound function and another realm; the
least room as a threshold over every room near it.

Rulings of correction 2, which the unit built in `ad0dab32`:

- The 2 cases join the unit. The helper of the held temporaries uses the agent again
  after the refusal. The premise of the String test stays an assertion whose message
  says that a failure is a change of the heap's growth and not a defect.
- The missing count of the groups is a backlog draft:
  `story:a-check-counts-the-groups-of-each-part-of-run-builtin`.
- `private_methods::instances_are_charged_to_the_memory_budget` read 1.406 s lowest with
  a collection at every safe point on the head and 1.517 s on the base: the unit did not
  slow it, and it stays as it is.

No third pass, by the wave's budget of two. What I read on `ad0dab32` myself: the tree is
clean; `grep -ci adversary` reads 0 in `builtins_bigint.rs`; 29 `#[test]` there; no line
adds `unsafe` and no manifest changed; `builtins/bigint.rs` whole and the diff of the six
other files of the engine: the arm of ToObject for a BigInt, the trace arm of
`OrdinaryData::BigInt`, the two intrinsics, the global, the group last in `BuiltinId` and
named in the refusals of parts a to d. The unit's runs on that head: the filter of the
correction 136 passed in the default mode and 131 with a collection at every safe point,
`cargo fmt --all -- --check`, `task clippy` and `sh taskfiles/test-main.sh check` exit 0;
the part run of test262, 398 cases, all passed (`passed 398 bound 398 B 299 F 99 R 0`).
On `89980aea`, the last head with a change under `crates/swell/src`: the library tests
307 and 303 passed in the two modes, the stack lane exit 0. On `0e42719d`: `task
test-realm-sizes` ended `realm-sizes: 0 run(s) red`. CPU seconds alone, lowest of three,
with a collection at every safe point: `as_int_n_and_as_uint_n` 1.322 s, no other test of
the unit over 1 s; none over 1 s in the default mode.

What follows at the merge: the join with the two sibling units (the line `PENDING` of
`bigint_values.rs`, the generated `tests/main.rs`), the sentence of `AGENTS.md` on the
parts of `run_builtin`, the full test262 run and the gate on the merged head, the stack
lane and the lane of the realm sizes.
