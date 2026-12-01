---
format: aep.planning-md/3
id: review-result:dispstack-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit dispstack after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:disposable-stack
revision: 1
---
Coordinator's read of the unit `dispstack` (`story:disposable-stack`, wave big-4, slice 15)
after one adversary pass and one correction, 2026-11-30. Verdict: ready to merge into the
wave branch.

What the unit is. The `DisposableStack` constructor and its prototype (`use`, `adopt`,
`defer`, `move`, `dispose`, `disposed`, `@@dispose`, `@@toStringTag`) on the disposal core
of the wave, in `builtins/disposable_stack.rs`, and the requirement HOST-281. Commits on
the base `5c5f393c` (the wave head `b85ae4d1` with the disposal core before its
correction): `06ea22ab` (the unit), `7894dd06` (the correction) and `429829ea` (the wave
branch at `00b595d4` taken).

Pass 1 (on `06ea22ab`): 14 cases, one red. Six findings.

- `use` appended to the stack's own list after it read the method: a `[Symbol.dispose]`
  getter that calls `move()` left the resource on the old, disposed stack, where the draft
  appends to the DisposeCapability record that the new stack took.
- The test of HOST-281 passed with the termination ignored in the dispose loop: an
  exhausted step budget stops every later method anyway.
- Five step charges (of `pending_stack`, `stack_begin_dispose`, `stack_disposed`, a round
  of the disposal and a method call) were held by no test of the unit.
- A second function object for `@@dispose`, a setter on `disposed` and `adopt` of length
  1 were held by test262 only.
- The charge of the stack's box was held by no test.
- One test took 0.64 s for 15,000 operations where 200 resources show the same.

Attacked and not broken: values that only a disposing stack reaches, across collections;
chains of SuppressedError; 12 kinds of `this`; the order of the draft's steps in every
method; two realms; the memory budget in a loop of `use`.

Correction (`7894dd06`, 2 files, 723 added lines). The stack records the stack `move`
gave its list to (`DisposableStack::moved_to`, traced, in `ops/disposal.rs`), and
`push_resource` follows it to the stack that holds the list; the red case is green and
covers a getter that moves twice, a collection after the move and a dropped new stack. A
getter that calls `dispose()` during `use` leaves the resource in the emptied list, never
disposed: the draft's answer, pinned by a test. `adopt` and `defer` run no script between
their state check and the append. The pass's 14 cases are the unit's
(`crates/swell/tests/builtins_disposable_stack.rs`, 17 tests). The test of HOST-281 has a
memory-budget form with two counting host functions that must not run. 24 mutants (the
pass's 22 planted again by the unit, 2 for `moved_to`) each fail a named test of the unit,
in the default mode, before the merge.

A cost the unit names: an old stack that was moved keeps the stack it moved to reachable
for as long as the old one is.

The merge of the wave branch (`429829ea`): eight files in conflict, settled by the unit in
the commit's body: the shared lists take the unit's entries after the wave's last entry
(`object/builtin_function.rs` with the variant after `DataView` and six groups in part e,
`realm/intrinsics.rs`, `realm/global_object.rs`), the wave's list for `object/array.rs`,
the wave's rows and then HOST-281 in `conformance/host/requirements.txt`,
`tests/main.rs` written by its script, the places regenerated (413: the wave's 406 and
the 7 of DisposableStack) and the sizes line set from the test's print (`[210, 203]`).
`ops/disposal.rs` merged without a conflict.

Results the unit reports on `429829ea`: default mode, the main filter 46 passed, the
library filter 66 passed, `swell-test262` 99 passed, the whole of `swell::main` 2,474
passed; with a collection at every safe point 45 and 59 passed; `cargo fmt`, clippy and
`host-surface-check` exit 0; the part run reads `passed 591 bound 591 B 503 F 88 R 0`.
Each test of the unit alone: at most 0.1 s in the default mode and 0.6 s with a
collection at every safe point (wall seconds of one thread).

Red on `429829ea`: `task host-requirements-check`, one line (HOST-281 is in
`requirements.txt` and not yet in `docs/design/host-interface.md`; the paragraph is the
coordinator's, written with the merge). `task test-realm-sizes`: 14 runs red, none a test
of the unit; six older tests, among them
`list_steps::a_refused_compile_leaves_the_agent_at_its_base` at every size, which
`story:the-tests-that-read-the-realms-room-hold-at-every-size-of-the-realm` takes.

Not done by the unit: the mutants on the merged tree and in the collect mode; `task
gate-selftest-check` and a full run of test262 (ordered not to run them).

Read by the coordinator on `429829ea`: the reports, the pass, the diff of the correction
in `ops/disposal.rs`, the diff stat against the wave head (11 files). Not run by the
coordinator: the gate and the full run. The walk along `moved_to` in `push_resource`
charges no step; each hop was made by a `move` that was charged.
