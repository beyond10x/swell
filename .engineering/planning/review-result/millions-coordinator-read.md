---
format: aep.planning-md/3
id: review-result:millions-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit millions after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:a-script-of-millions-of-statements-fits-the-memory-budget
revision: 1
---
Coordinator's read of the unit `millions`
(`story:a-script-of-millions-of-statements-fits-the-memory-budget`, wave big-4, slice 19)
after one extension, one adversary pass and one correction, 2026-11-30. Verdict: ready to
merge into the wave branch.

What the unit is. A flat script of 4,194,303 empty blocks
(`test/staging/sm/regress/regress-610026.js`) ended in the memory budget of 512 MiB. The
statement node goes from 144 to 56 bytes: the records of `for`, for-in and `try` and the
labels of `break`, `continue` and a labelled statement are boxed. The three walks that
held one entry per statement of a flat list (the early errors, the resolver, the compile
step) walk it one statement at a time. The floor of a flat list of empty blocks goes from
232 to 80 bytes per block. Three commits of the unit (`1c9335d2`, `05505e15`, `04e5f0f3`)
and two merges of the wave branch into the unit's branch.

The story's named fixes (the boxing and the resolver) left the case over the budget; the
peak was in the walk of the early errors and in the compile step. Extension 1 added both
files to the unit's writes.

Pass 1 (on `f2f797a7`): the flat list held in every attack. 19 cases written, 6 red.

- The 6 red cases are one finding: 65,535 empty blocks nested in a block, a function body,
  an arrow body, a `case` clause, a static block or a `try` block end in the memory budget
  in the room in which the flat list answers. The base fails the same way with larger
  figures; the story's text claims the flat list. Filed as the backlog draft
  `a-nested-statement-list-of-millions-of-statements-fits-the-memory-budget`.
- A mutant in which the resolver pushes the whole list again passed the unit's tests.
- Three mutants are equivalent; one (the cursors left out of the resolver's scratch bytes)
  cannot be seen from outside, since the ledger is settled after a compile.

Attacked and not broken: the order of the early errors for 119 sources in five modes, each
also padded; the compiled code of 23 sources; the step counts of 11 scripts; every memory
refusal and every interrupt point of a long list ends in a stop and credits the ledger; a
refused compile at each 128 bytes of room leaves the agent at its base; the charge of the
boxed records equals the tree.

Correction (`04e5f0f3`, 41 files, 4043 added lines, tests only): the pass's 13 green cases
are the unit's, renamed, in `crates/syntax/tests/list_order.rs`,
`crates/compiler/tests/list_order.rs` and `crates/swell/tests/list_steps.rs`, with their
expected files. The 6 nested cases are not in the tree; they wait for the draft. The
200-statement case is dropped (the 40-statement case holds the same property and is cut
from every 128 bytes of room to every 2,000). Two mutants each fail a named test: the
resolver pushing the whole list (peak bound 4,096 bytes, head 539), and a statement node
of 64 bytes.

Results the unit reports on `04e5f0f3`: `swell-syntax` and `swell-compiler` 228 passed;
`swell` in the default mode 2551 passed; the collect filter 147 passed; `swell-test262` 98
passed; `cargo fmt` and clippy exit 0; the part run reads `test262 total 251 0 0 251 251 0
0` and `passed 251 bound 251 B 250 F 1 R 0`, and both modes of `regress-610026.js` pass.
The unit read wall times, no CPU seconds; no new test is over 1 s.

Read by the coordinator on `04e5f0f3`: the reports and the diff stat. Not run by the
coordinator: the gate and the full run. The text for decision 4 of the engine document is
the coordinator's to write.
