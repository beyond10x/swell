---
format: aep.planning-md/3
id: review-result:close11-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit close11 after one adversary pass: ready to merge'
relations:
- reviews: story:slice-11-conformance-close
revision: 1
---
Coordinator's read of the unit `close11` (`story:slice-11-conformance-close`, wave big-3,
slice 11) after one adversary pass and one correction, 2026-11-29. Verdict: ready to merge
into the wave branch.

What the unit is. The close of slice 11, `modules`: the paragraphs and numbers of section
12 of `docs/design/engine.md`, the lines of the block that take 13 cases of `test/staging/`
into the slice, their list `docs/plan/slice-11/close-into-11.tsv`, the expected file of
the full run and its digest, line 1 of the comments of the Map and Set modules (they named
slice 11 for a part of slice 9), and three tests of the ESS conformance target.

The branch `impl/close11`, base `5f09f906`, head `466fa846`, two commits; 7 files, 233
lines added and 11 removed:

- `428d2221`, the unit's work (7 files, 156 lines added and 11 removed).
- `466fa846`, correction 1 (2 files, 79 lines added and 2 removed).

The unit was built beside the last story of the slice that changes the engine's library
(`story:dynamic-import`, in the base) and before `story:cli-module-loader`, which changes
the command-line host only and no case of test262. Before it started, the coordinator
ruled one addition to the story: a unit test of the ESS target that an `import()` request,
which the model does not state, stays recorded and pending while the await of a module
load answers the module's own request (the read of the dynamic import unit had handed
that test to this story).

What the close found. Every one of the 1,281 cases of the slice passes in every run on
the base, so no case moves to a later slice and `moves.tsv` gains no line. 15 cases of
slices delivered later failed at the start of the slice and pass now. 13 of them hold no
part of a later slice and come in from slice 19: the 5 cases of `test/staging/sm/module/`
by one line of the block, 8 by a line each. Two stay where they are by a `feature` line
of a later slice (`explicit-resource-management`, slice 15; `BigInt`, slice 12). The slice
reads `test262-slice 11 1294 1846 0 0 1294 1294 0 0`, slice 19 `1072 1994 0 0 1072 607
463 2`, and `test262 total 53801 8982 7 44812 38370 6440 2` does not change.

Pass 1 (on `428d2221`): green, no finding on the unit's commit, three notes on older
gaps, two cases added to the target's tests, both passing. The adversary derived with
scripts of its own, from the three sets of run lines and the pinned checkout: the same 15
candidates and the same 13; that no candidate includes a harness file and no token of a
later slice stands in the 13 cases or the fixtures they load; that the 8 counted refusals
of `sm/misc/future-reserved-words` at the start were all refusals of slice 11; that the
directory line takes 5 cases and 2 fixture files and nothing else; all 22 lines of the
block and every number of the added paragraphs. It grouped the pass messages of all 391
negative cases of the slice and found none that passes on a refusal or on a message of
the runner's loader. Of the cases of later slices that touch a part of slice 11 and
fail, 6 fail on the BigInt refusal and 12 on `using` declarations; none fails on what
slice 11 delivers. It planted three mutants of the target; each failed the unit's test
and one of its own.

The three notes, none of the unit's making:

- The host model's comment says the referrer of an `import()` load is a script or a
  realm; in a module body it is the module, and the target answers such a request as a
  stated load. A backlog draft holds it
  (`story:the-host-model-states-the-module-referrer-of-an-import-call`).
- No check compares the list of incoming cases with the block: a line of the block whose
  line of the list is dropped passes the five checks of the acceptance, `test262-check`
  and the moves check. A backlog draft holds it
  (`story:a-close-check-compares-the-incoming-lines-with-the-block`).
- The case of slice 15 that the close leaves out passes on another parse error than the
  one it is written for, since the parser reads no `using` declaration yet; the unit's
  paragraph named it as passing and did not say so.

Rulings of correction 1, which the unit built in `466fa846`:

- The adversary's two cases join the unit under names without the prefix, no assertion
  changed: `two_import_call_requests_stay_recorded_around_an_awaited_module_request` and
  `an_import_call_of_a_module_body_is_answered_with_the_module_as_referrer`. The doc of
  the second says it holds what the target does, not what the model says.
- Section 12 gains one sentence on the case of slice 15: its passing run ends with
  `parse: SyntaxError: unexpected token x (18:18)` in the head of its `for` statement,
  and not on the `var x` of the body the case is written for.

No second pass: the first was green and the correction changed no source of the engine,
of the runner or of the target, only two tests and one sentence. In its place the
coordinator read the correction's diff whole and ran the story's checks that read files,
on the head:

- The two tests assert what the adversary's cases asserted (each `assert_eq!` and
  `assert!` of the pass is in the head); two `panic!` calls are laid out again.
- Check (1) prints `0`; check (4) exits 0; the head's run lines count 1,294 cases and
  1,846 runs in slice 11; `conformance/test262/expected.txt` holds the three lines above;
  `close-into-11.tsv` has 13 lines; the two `grep` commands of the acceptance count 0.
- No private name, home path or decision number stands in the lines the branch adds.

On the head, by the unit's runs: the full run of test262 (one pool job, made on the
unit's first commit; the second commit changes no source it reads) with the lines above
and 0 of 85,556 run lines changing their outcome against the base; checks (1) to (5), the
last with `slice 1281 lists 1281 incoming 0`; `test262-check` (`22 slice lines equal the
design`); `test262-moves-check` (`2031 case(s) moved`, `slices 1 to 19: 44931 85794`);
`host-requirements-check` with slice 11 as delivered (`208 test, 17 pending`, none of
slice 11); `swell --lib` 307 passed; `conform-engine: 3 test binaries: 39 passed` and `60
scenarios: 24 passed, 0 failed, 0 error, 36 unsupported`; the formatter's checks of the
workspace and of the target's manifest exit 0.

Not done by the pass or by this read:

- No second full run on `466fa846`, and none by the adversary.
- No mutant was planted against the two adopted tests after their renaming; the
  adversary's three mutants failed them under their first names.
- No CPU reading of the three target tests; each ran 0.014 to 0.016 s of wall time.
- The whole gate was not run on the branch; the coordinator runs it on the join.

What the unit leaves for the coordinator, on the join: `11` in
`conformance/slices-delivered.txt`; `website/data/status.json` written again; the counts
and the resolver bullet of `epic:slice-11-modules`; the entry of `docs/plan/waves.md` on
`import()` and JSON modules in the command-line host; the numbers of `AGENTS.md` and
`README.md`; the entry of `CHANGELOG.md`.
