---
format: aep.planning-md/3
id: review-result:gateroom-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit gateroom after one adversary pass and two extensions: ready to merge; the step time is measured after the merge'
relations:
- reviews: story:the-gate-test-steps-keep-room-under-their-budget-on-the-forge
revision: 1
---
Coordinator's read of the unit `gateroom`
(`story:the-gate-test-steps-keep-room-under-their-budget-on-the-forge`, wave big-4) after
one adversary pass and two extensions, 2026-11-30. Verdict: ready to merge into the wave
branch. The story's bar, `gate-time test-steps` at or under 96 s on the forge, is not
shown yet: the step time after the second extension is measured on the build node and on
the forge after the merge.

What the unit is. The forge's run of the gate read `gate-time test-steps 128.9 of 120` on
the wave's pull request. The unit lowers the CPU of the test steps in three commits and
one merge of the wave branch (`883dd023`): `8b6b4400`, `77e8f850`, `525932b9`, then
`7e29d6a5`, `9d01780b` and `80e69404` for the findings of the pass.

First commit (`8b6b4400`): the CPU of the three test steps at 0.90 of the base, no test
removed and no assertion dropped. The collector skips the pass that releases pending
weak entries until a weak table has one pending, runs the pass after marking only when
the mark phase traced a table it serves, inlines its small mark and trace functions, and
records the sites of a collection only for a test that reads them: step `test-collect`
at 0.744 of the base. The planted run of 20,000 tests of one gate script is gone; its
checks run on the run of 2,000.

Pass 1 (on `8b6b4400`): nothing red in the code; 17 cases; 7 mutants each failing a test.

- No test failed when the pass after marking got an arm (a planted Proxy arm) that the
  flag of the mark phase does not cover, so a later kind could be added without the flag.
- The comment of the gate script said a list split over several arguments is refused at
  any length; a planted form of many arguments printed `ok`.
- Two library tests took 26.4 s and 19.9 s alone with a collection at every safe point,
  at the dev profile.
- The story's bar of 96 s is not met at ratio 0.90 (about 116 s projected).

Extension 1 (`77e8f850`): `AfterMark` in `heap/collect.rs` is the one list of the kinds
the pass after marking serves; the mark phase sets its flag from `AfterMark::of`, and the
pass reaches a record only through `of` and `release`. A library test makes one heap per
kind and checks that the pass served that record. The opt-level 0 part of step `test`
and the planted scripts were measured and left: each cut would cost more build CPU than
the step loses.

Extension 2 (`525932b9` and after): the planted-defect scripts of `tests/gate/` leave the
timed steps. `tests/gate/sources.txt` lists their sources (29 paths, 268 files);
`tests/gate/selftest.digest` holds the SHA-256 of them, written only by
`task gate-selftest-digest` after every script passed with no source changed during the
run. The gate's step `gate-selftest-check` compares the digest and checks that each
listed path is in both `paths:` blocks of the workflow of the lane `slow`. The lane runs
the scripts in a new part when a change touches a listed path, on a push to `main` and by
hand. Three new planted scripts hold this, each red against its planted defect. The
WeakRef arm of the wave branch became the variant `AfterMark::WeakRefTarget`. 16 of the
17 cases of the pass are the unit's. With a variant and an arm in `release` but none in
`of`, the build fails; with the variant in the list of kinds too, the test fails. The
comment of the gate script names the two refused forms. The two slow library tests take
1.91 and 1.38 CPU seconds in the profile the gate's step uses; the 26.4 s and 19.9 s
were read at a profile no step uses for them.

Results the unit reports on `80e69404`, read in this host's pool while the build node
was full: `task gate-selftest` 123 passed, 0 failed; the new part of the lane `slow`
77.4 s against its bound of 900; `cargo fmt` and clippy exit 0. In the last run on the
build node before extension 2 the planted scripts were 103.7 of 359.2 CPU seconds of the
test steps. Not run on `80e69404`: the gate (`check-runner`), so no `gate-time
test-steps` line exists for this head.

Read by the coordinator: the three reports, the pass, the notes for the coordinator. Not
run by the coordinator before the merge: the gate. For the merge: the digest of the
test262 sources changes with the engine sources and is written by the next full run; the
words for `AGENTS.md` and the changelog line are the coordinator's; the unit of the
finalization registry adds its own variant of `AfterMark` when it merges. Open, for the
coordinator: the gate still builds the release runner of test262 for the planted scripts,
which only a run by hand uses now.
