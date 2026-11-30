---
format: aep.planning-md/3
id: review-result:iterground-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit iterground after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:iterator-constructor-helper-objects-and-from
revision: 1
---
Coordinator's read of the unit `iterground`
(`story:iterator-constructor-helper-objects-and-from`, wave big-4, slice 15) after one
adversary pass and one correction, 2026-11-30. Verdict: ready to merge into the wave
branch.

What the unit is. The `Iterator` constructor (abstract: `new Iterator()` throws, a
subclass constructs), the accessors `constructor` and `@@toStringTag` of
`%Iterator.prototype%`, `Iterator.from` with `%WrapForValidIteratorPrototype%`, and the
seam of the helper objects: the record of an iterator helper (`ObjectKind::IteratorHelper`,
its box charged by `helper_box_bytes`), `%IteratorHelperPrototype%` with `next` and
`return`, and three empty groups (`lazy.rs`, `consumers.rs`, `statics.rs`) that the method
stories fill. `builtins/iterator.rs` becomes the directory `builtins/iterator/`.
`get_iterator_flattenable` takes a `PrimitiveHandling`. Two commits on the base
`45981326`: `52984ad9` and `33a00cc2` (the correction). 16 files, 2271 added lines, 16
removed.

Pass 1 (on `52984ad9`): no defect in the code; 24 cases, none red.

- Mutants that passed the unit's tests: the step charged before each helper step removed;
  `helper_box_bytes` answering 0; `mark.object(iterator)` or `mark.value(next)` dropped
  from the trace of the wrapper; the wrapper's `return` reading the key `next` (held only
  by test262).
- Redundant: the `keep(value)` in the helper's `next`, because the result object roots
  its own arguments.

Correction (`33a00cc2`): the pass's 24 cases are the unit's (twelve ground tests, twelve
helper tests with the extensions of the test probe), three of them split or cut under
2 s with a collection at every safe point. The five mutants each fail a named test. The
redundant keep is removed with a comment, every test green in both modes. The older test
`builtins_iterators::iterator_prototype_iterator_answers_this` expects 1 own string-keyed
name of `%Iterator.prototype%` (the `constructor` accessor) and is green.

Results the unit reports on `33a00cc2`: the lib tests of the iterator 22 passed in each
mode; its filter over the main binary 69 passed in the default mode and 68 with a
collection at every safe point; `swell-test262` 87 passed; `cargo fmt`, clippy and the
check of the generated test list exit 0. The slowest case with a collection at every safe
point takes 1.55 CPU seconds (`iterator_from_flattenable_and_identity`), in the default
mode none over 0.12 s. The part run: `test262-slice 15 40 80 0 0 40 39 1 0`; the one case
that does not pass, `built-ins/Iterator/from/get-next-method-only-once.js`, calls
`toArray` and belongs to `story:iterator-consumers`.

Read by the coordinator on `33a00cc2`: the stat of the diff against the base, the diff of
`helper.rs` between the two commits, and the reports. Named by the unit under the ruling
on older tests, not edited by it: five older tests red in the lane of the realm sizes
(`builtins_map_upsert::group_by_over_an_endless_iterable_ends_at_the_memory_budget` at
64, `private_methods::a_direct_eval_finds_a_name_outside_ascii_and_through_escapes` at
128, `builtins_bigint_json_and_number::json_stringify_at_the_memory_budget` at 128 and
200, `bigint_arithmetic::a_long_result_over_the_limit_is_refused_before_any_charge` at
200). Not run by the coordinator: the gate and the full run. Three method stories were
started on `52984ad9` before the correction; the correction changes no seam.
