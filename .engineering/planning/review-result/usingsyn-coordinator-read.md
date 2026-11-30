---
format: aep.planning-md/3
id: review-result:usingsyn-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit usingsyn after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:using-declarations-syntax-and-early-errors
revision: 1
---
Coordinator's read of the unit `usingsyn`
(`story:using-declarations-syntax-and-early-errors`, wave big-4, slice 15) after one
adversary pass and one correction, 2026-11-30. Verdict: ready to merge into the wave
branch.

What the unit is. The parser of `swell-syntax` reads the `using` and `await using`
declarations: the statement-list item, the head of a `for`, of a for-of and of a
for-await-of, with each early error under a message of its own, and holds the construct
(`using declaration is not supported before slice 15`, and the same for `await using`)
until the run stories lift the hold. `DeclKind` gains `Using` and `AwaitUsing`; a second
lookahead token (`Parser::peek_second`) serves `await using <name>` and `using of
<token>`. Two commits on the base `45981326`: `84333735` (the parser, 16 source files
read by three older tests) and `1a01c837` (the correction). 31 files, 1,656 added lines,
337 of them under `crates/syntax/src` and `crates/compiler/src`.

Pass 1 (on `84333735`): no defect; four mutants passed the unit's tests.

- No source of the pass got past the hold, no `direct` state leaked out of a `case`
  clause, the second token was lexed right after `/`, a template and at the end of the
  input, and a ledger that refuses each charge in turn over 31 sources through script,
  module and eval always came back to zero.
- Of 15 mutants the unit's 149 tests let five through. One cannot be seen by any test
  while the hold stands (the call of `await_at_top_level` for `await using` and for the
  `for await` head: a module with either is refused before the flag can be read). The
  other four: the escaped test of `await using`, the refusal of `await using` in a `for`
  head outside an async function, `{` as the start of a refused pattern, and the escaped
  test of `of` in a `for` head.
- One dead field (`script_body` of the parser, written and restored, never read) and no
  held source through `parse_module`.
- Correction 1 (`1a01c837`): the adversary's two test files are the unit's
  (`using_places.rs`, `using_messages.rs`, twelve tests), with two early-error sources,
  one language script (0.02 CPU seconds, 0.18 with a collection at every safe point)
  and two held sources of a module; each of the four mutants fails a test, shown once;
  the dead field is gone. `swell-syntax` runs 161 tests, 0 failed.

Read by the coordinator on `1a01c837`: the diff of the correction under
`crates/syntax/src` (the field and its save and restore, nothing else), the commit's
file list, the reports. Two points differ from the story's text and stand:

- `for (using of of [0, 1, 2])` is the expression `using` before the for-of's `of`
  (the grammar's lookahead restriction and the test262 case `using-for-using-of-of.js`);
  the story said it declares `of`.
- Part (b) of the acceptance, read as written, counts 228 of 233 runs: five runs carry
  the runner's cause `counted refusal` in place of the hold's text (a refusal inside
  `eval`, and three in an imported module). They are the hold. The part run's line is
  `passed 5052 bound 5052 B 5052 F 0 R 0`.

Left for the run stories: the test that reads `Module::top_level_await` for `await
using` at a module's top and for the `for await` head. Not run by the coordinator: the
gate and the full run. The unit of scripts with millions of statements changes the same
matches on `Stmt::Var`; that pair is merged and checked when it lands.
