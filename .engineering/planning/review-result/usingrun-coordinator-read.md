---
format: aep.planning-md/3
id: review-result:usingrun-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit usingrun after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:using-declarations-run
revision: 1
---
Coordinator's read of the unit `usingrun` (`story:using-declarations-run`, wave big-4,
slice 15) after one adversary pass and one correction, 2026-11-30. Verdict: ready to merge
into the wave branch.

What the unit is. `using` declarations run: the compiler lowers a scope that holds them
as a try with a finally (`crates/compiler/src/resources.rs`, the instructions
`PushResources`, `AddDisposable` and `DisposeResources`), the interpreter keeps the list
on the operand stack and runs the disposal core of the wave at every exit
(`interp/using.rs`), and the hold `using declaration` of the parser is lifted. The
requirement HOST-283. Commits on the base `ae6c7cda` (the wave head `b85ae4d1` with the
disposal core before its correction): `ff86eef5` (the unit), `597ae1dc` (the correction)
and `78e526b4` (the wave branch at `90d42b1e` taken, with the corrected core and the
DisposableStack unit).

Pass 1 (on `ff86eef5`): 15 cases, two red. Two findings.

- The pending throw site was put back in the `Ok` arm of `DisposeResources`, which never
  runs for a throw: the site of an uncaught throw was lost across a clean disposal.
- After a termination, a generator resumed many times left bytes charged, with and
  without `using`; the pass left the origin open.

Correction (`597ae1dc`). The site rule: a throw that stands after the disposal keeps the
site where it first arose, and the SuppressedError the disposal makes when a method throws
over a pending throw is a new throw, sited at the scope that raises it;
`using_scope_exits::the_site_of_an_uncaught_throw_stands_across_a_disposal` pins eleven
forms. The second finding is older than the unit and no leak: the same source without
`using` on the base reads the same growth (411,429 to 755,493 bytes at 16,000 steps), a
second round adds nothing, and what stays charged is the capacity of the arenas, which the
charged reading keeps by design; the case stays in a form that reads the second of two
rounds. The pass's cases are the unit's (`crates/swell/tests/using_scope_exits.rs`, 33
tests; 16 in `using_declarations.rs`). A sweep of memory budgets refuses the list at each
of its growths from 0 to 20 declarations: no method runs and the heap equals that of a run
to its end. Ten mutants each fail a named test; one (`pushed?` before `put_resources`) is
equivalent, since a refused growth ends the run and the dropped list credits itself.

The merge of the wave branch (`78e526b4`): one conflict, `conformance/host/requirements.txt`
(the wave's rows, then HOST-283). `ops/disposal.rs` is the wave's file
byte for byte; `tail.rs` is the wave's with the unit's blocker text; the places and the
sizes line are the wave's, since the unit adds nothing to the realm.

Results the unit reports on `78e526b4`: default mode, the main filter 76 passed, the
whole of `swell::main` 2,506 passed, `swell-compiler` 62 and `swell-syntax` 201 passed;
with a collection at every safe point the main filter 76 passed; `cargo fmt` and clippy
exit 0; the part run reads `passed 5039 bound 5039 B 4988 F 51 R 0`. Each test alone: at
most 1.08 s in the default mode and 1.80 s with a collection at every safe point (wall
seconds of one thread), after four long tests were split and their counts cut in the
collect mode.

Red on `78e526b4`: `task host-requirements-check`, one line (HOST-283 is in
`requirements.txt` and not yet in `docs/design/host-interface.md`; the paragraph is the
coordinator's, written with the merge).

Not done by the unit: `task gate-selftest-check` and a full run of test262 (ordered not
to run them).

Read by the coordinator on `78e526b4`: the reports, the pass, the diff stat against the
wave head (30 files). Not run by the coordinator: the gate and the full run.
