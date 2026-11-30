---
format: aep.planning-md/3
id: review-result:strescape-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit strescape after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:annexb-string-and-escape-functions
revision: 1
---
Coordinator's read of the unit `strescape`
(`story:annexb-string-and-escape-functions`, wave big-4, slice 18) after one adversary
pass and one correction, 2026-11-30. Verdict: ready to merge into the wave branch.

What the unit is. The String and global functions of Annex B: the thirteen HTML methods
of `String.prototype` (CreateHTML), `substr`, `trimLeft` and `trimRight` (the function
objects of `trimStart` and `trimEnd`), and the global functions `escape` and `unescape`.
Two commits on the base `c4a79e4a`: `37d6ba63` and `8b6746c3` (the correction). 8 files,
1550 added lines, 6 removed; 1033 of the added lines are tests.

Pass 1 (on `37d6ba63`): no case the code gets wrong. One finding on the tests: 15 of the
16 mutants the pass planted in `escape`, `unescape`, CreateHTML and `substr` passed the
unit's own tests, which pinned limits, errors and step counts but not the text the
functions answer. Only the part run of test262 held the semantics, and that run is not
in the test lane of the crate. The pass wrote 15 cases against models written from the
clauses (every one of the 65,536 code units through `escape`, named and generated inputs
of `unescape`, the thirteen HTML methods, 1,568 calls of `substr`, the String limit,
memory sweeps, exact step counts) and all were green against the unit's code.

Attacked and not broken: the unescaped set and the hex case of `escape`; the clause
cases of `unescape`; the order of conversions of the HTML methods and of `substr`; the
reserved length against the written length at the String limit; the heap after a
`RangeError` and after a memory-budget ending; linear steps and no quadratic scan in
`unescape` of a million units; the receiver and the attribute String across a conversion
that allocates.

Correction (`8b6746c3`, one file: `crates/swell/tests/builtins_string.rs`, 898 added
lines): the cases of the pass are the unit's, renamed, cut to the weight bounds and split
into 25 tests. Each of the 16 mutants was planted alone and fails a named test.

Results the unit reports on `8b6746c3`: its filter 93 passed in the default mode and 92
with a collection at every safe point; the library filter 22 passed; `swell-test262` 87
passed; `cargo fmt` and clippy exit 0; the part run read
`test262-slice 18 140 280 0 0 140 140 0 0` and `passed 140 bound 140 B 0 F 140 R 0`.
The heaviest case alone reads 0.85 s in the default mode and 1.78 s with a collection at
every safe point; the second number was read before the count of that case was cut from
100 to 60 inputs and was not read again.

Not done by the unit after its last two cuts of counts: the mutant runs (the two mutants
that fail the cut case fail four other tests each) and the single reading of the cut
case.

Older tests the unit names red in `task test-realm-sizes`, none of them its own and none
edited: `builtins_weak_collections::weak_maps_filled_in_a_loop_end_at_the_memory_budget`
(size 64, collect), `bigint_arithmetic::a_long_result_over_the_limit_is_refused_before_any_charge`
(size 128, default), `builtins_bigint_json_and_number::json_stringify_at_the_memory_budget`
and `generators::a_generator_suspended_at_a_step_budget_termination_resumes_in_a_later_entry`
(size 128, collect).

Read by the coordinator on `8b6746c3`: the reports and the diff stat of the correction
(the test file only). Not run by the coordinator: the gate and the full run. For the
merge: the realm gains 16 places; the places file and the sizes line are regenerated on
the merged tree. The texts for the engine document and the changelog are the
coordinator's to write.
