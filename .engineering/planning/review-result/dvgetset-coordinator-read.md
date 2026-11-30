---
format: aep.planning-md/3
id: review-result:dvgetset-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit dvgetset after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:data-view-get-and-set
revision: 1
---
Coordinator's read of the unit `dvgetset` (`story:data-view-get-and-set`, wave big-4,
slice 13) after one adversary pass and one correction, 2026-11-30. Verdict: ready to merge
into the wave branch.

What the unit is. The 22 `get` and `set` methods of `DataView.prototype`, in
`builtins/data_view/get_set.rs`, on the typed array ground of the wave. Commits on the
base `faebee43` (the wave branch at `1844b324` with the ground before its correction):
`bc6a3357` (the unit), `87b629ec` (the correction) and `ff16133f` (the corrected ground
and the wave branch taken).

Pass 1 (on `bc6a3357`): 12 cases, none red; 18 mutants planted.

- 10 mutants failed one of the unit's two tests.
- 8 failed only a case of the pass: the view's offset dropped, the value converted before
  the index, `this` checked after the conversions, `setInt8` of length 1, `getFloat16`
  read as Float32, `getBigInt64` read as BigUint64, the index masked to 32 bits, a
  `RangeError` before the `TypeError` of a detached view.
- 2 are equivalent: the bounds of `get` read before `ToBoolean` (which runs no script),
  and `littleEndian` of a one-byte type.
- A note: the method's name was built with `format!` on every call, where the story says
  a call that succeeds allocates nothing but the BigInt of a BigInt `get`.

Attacked and not broken: handles across safe points with a collection at every safe point
(a BigInt made from a String, a Boolean and an object; index and value objects that
allocate; a view that alone holds its buffer; `call`, `Reflect.apply` and bound
functions); a resize, a detach and a grow inside a conversion; the edge values of every
type in both byte orders; NaN payloads; the step and the memory budget; the heap after
loops of caught errors.

Correction (`87b629ec`). The pass's 12 cases are the unit's (14 library tests in
`get_set.rs`; the unit's held-handles test is joined into the pass's). The two cases the
pass kept out of the mode with a collection at every safe point run there with smaller
counts (the encode table takes every 20th case; the memory-budget loop takes its base from
a probe agent of the same realm). The name of the method is built where an error is
thrown; the `RangeError` of an index past the end names the method now. 19 mutants (the
pass's 16 with variants, and one for the message) each fail a named test of the unit; the
two equivalent ones are named in the module's doc comment.

Results the unit reports on `87b629ec`: the library filter 14 passed in both modes; the
tests of `builtins_symbol_values` 12 passed; clippy and `cargo fmt` exit 0; the part run
of the story reads `passed 1197 bound 1197 B 739 F 458 R 0` (all 458 cases of the list).
Each test alone: at most 0.66 s in the default mode and 1.40 s with a collection at every
safe point (wall seconds of a run with one test thread; no CPU reading was taken). The
collect rule keeps five of the new names.

`task test-realm-sizes` on `bc6a3357` (the realm with 22 places more): 14 red runs, all in
tests older than the unit; two of them were in no list before:

- `super_property::the_home_object_is_traced_and_its_cycle_freed`, with a collection at
  every safe point;
- `async_generators::a_script_that_queues_requests_without_end_ends_at_a_budget`, k 200.

The first is red on the ground's branch itself and goes to the ground's correction; the
second to the second round of the realm-room story.

Not done by the unit: the error text of all 22 names (four are checked);
`task test-realm-sizes` after the correction (no place changed).

Read by the coordinator: the reports, the pass, the diff of `get_set.rs` on `bc6a3357`,
the diff stat of the correction (2 files). Not run by the coordinator: the gate and the
full run. The places file and the sizes line are regenerated at the merge into the wave
branch, since eleven units add places beside this one.
