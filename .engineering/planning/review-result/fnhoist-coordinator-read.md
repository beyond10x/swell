---
format: aep.planning-md/3
id: review-result:fnhoist-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit fnhoist after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:annexb-function-code-hoisting
revision: 1
---
Coordinator's read of the unit `fnhoist` (`story:annexb-function-code-hoisting`, wave
big-4, slice 18) after one adversary pass and one correction, 2026-11-30. Verdict: ready
to merge into the wave branch.

What the unit is. The `var` binding of a block function in non-strict code (B.3.2.1 of
the pinned draft) for function code, and the ground the script and eval stories build on:
the candidates found by the early-error walk (`Scope::annex_b`), the resolver site
`Site::AnnexB`, the copy at the declaration's position, `Code::annex_b`,
`Instruction::AnnexBStore`, the bits of a frame and `Agent::enable_annex_b`, and the
duplicate declarations of B.3.2.4. Commits on the base `6b4c1cbd`: `95223f46` (the unit),
`7ae7bf6d` (the correction) and `f9a28405` (the wave branch at `55646990` taken).

Pass 1 (on `95223f46`): 6 cases, 4 red; 12 mutants planted, 1 passed every test.

- A `with` body between the block and the `var` skipped the store (4 rows, and one row
  each of two other tables with the same cause).
- A block function named `arguments` was dropped where the draft only skips the creation
  of the binding (2 rows).
- The mutant that removes the charge in `enable_annex_b` passed: the frame test read the
  frame's counter and not the heap's.
- `SetEnv` one hop short failed one test of the unit, by accident of its source.
- The `Vec<u64>` field cost every frame 24 bytes for bits only script and eval frames
  use.

Attacked and not broken: the candidate rule (about 45 rows in function code); the time
of the store; script, eval and `Function` code answering as the base; an index of
`u32::MAX` to `enable_annex_b` (refused, nothing allocated).

Correction (`7ae7bf6d`).

- `Site::AnnexB` is no lookup by name for a `with` record, which counts as a hop: the
  store reaches the function's VariableEnvironment and a setter of the `with` object does
  not run.
- A candidate named `arguments` stores into a `var` or a top-level function of that name;
  with the arguments object bound it is no candidate, as the pinned test262 case
  `block-decl-func-skip-arguments.js` asserts. In an arrow function, which has no binding
  `arguments`, it is not stored: a named deviation, pinned by one test with the draft's
  step in its comment, and an omission line for the close story of the slice.
- `Frame::annex_b` is `Option<Box<AnnexBBits>>`, 8 bytes, `None` until the first bit;
  `Frame` is 232 bytes (224 before the story, 248 at the pass). The three pins of the
  size moved once.
- One test reads the heap's bytes around `enable_annex_b`, one byte short of a limit and
  after `pop_frame`; one test stores a captured `var` across three scopes and more.
- The pass's six tables are the unit's (`crates/swell/tests/block_function_tables.rs`,
  8 tests). The loop's step pin runs 300 entries: at 1,000 it took 1.96 CPU seconds with
  a collection at every safe point, 0.49 after.
- 15 mutants (the pass's 12 planted again from its table, and 3 new) each fail a named
  test.

The merge of the wave branch (`f9a28405`): one conflict in `crates/syntax/src/early.rs`
(two methods added at one place, both kept). The unit regenerated three disassembly
files of `crates/compiler/tests/list_order/`, two cases of
`crates/syntax/tests/list_order.expected` (the duplicate error B.3.2.4 removes) and two
step counts of `crates/swell/tests/list_steps.rs` (80 to 86, 113 to 118): tests of the
wave that record the base's answers.

Results the unit reports on `f9a28405`: the whole main binary in the default mode, 2,485
passed, 3 skipped; the unit's filter 441 passed in the default mode and 422 with a
collection at every safe point; the library 399 and 372; `swell-compiler` 62;
`swell-syntax` 202; `cargo fmt` and clippy exit 0. The part run of the story reads
`test262-slice 18 159 159 0 0 159 159 0 0`. Each test of the unit alone: at most 0.56
CPU seconds in the default mode and 0.49 with a collection at every safe point.

Not done by the unit: `task gate-selftest-check`, `task check`, `task test-realm-sizes`
and a full run of test262 (ordered not to run them).

Read by the coordinator on `f9a28405`: the reports, the pass, the diff stat against the
wave head (33 files). Not run by the coordinator: the gate and the full run. The two
units built on `95223f46` (script code, eval code) take the wave branch after this merge.
