---
format: aep.planning-md/3
id: review-result:adversary-close11-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit close11: green, 2 cases, none failing, 3 notes on older gaps, 3 mutants each failing a test'
relations:
- reviews: story:slice-11-conformance-close
revision: 1
---
Adversary pass 1 on the unit close11 of wave big-3, on impl/close11 at 428d2221 (the unit's work), 2026-11-29.
The adversary's own report follows as it was given.

unit: close11
verdict: green
cases: executed 31→33, red 0
origin: introduced 0, pre-existing 3, undecided 0
wrote-outside-worktree: <scratch>/wave3/close11/adversary-1/ (scripts, plant copies, job logs, target.rs.orig)
needs-coordinator: no

The unit's facts check out. I found no defect it introduced. All three findings are notes about older gaps.

**What I re-derived on my own (sh and awk only, no unit scripts)**
- **Item 1, the incoming cases.** My candidate script over start, base and head gives the same 15 cases as the unit. 13 come in and 2 stay out. None of the 13 lists a harness file in `includes`. In the 13 cases, the fixtures they load (`sm/module/*_FIXTURE.js`, `top-level-await/*_FIXTURE.js`) and `assert.js`, `sta.js` and `doneprintHandle.js`, no token of slice 12 or later appears. The only raw hit is "escapes" in the front matter.
  - No `typeof`-guard mistake and no mirror of it: no candidate includes a harness file.
  - Another 904 cases of later slices pass now but also passed at the start, so the rule does not take them.
- **Item 2, the rule lines.**
  - `sm/module/` holds 7 files, of which 2 are `_FIXTURE` files. All 5 cases pass. No longer line exists and no case has two lines.
  - `future-reserved-words.js` had 8 counted refusals at the start. I count 8 `eval`s that start a statement with `import` or `export` (assignment and label forms, normal and strict). On `f962c324` the only refusals were slice 11's (import and export declarations, dynamic import, `import.meta`), slice 12's BigInt literal and four slice-18 refusals. The case reaches none of the latter. So all 8 were slice-11 refusals.
- **Item 3.** `2nd-param-with-undefined` holds no BigInt literal and only names the feature. The other 3 fail on the BigInt refusal in both runs. `head-await-using-bound-names-in-stmt` needs `await using`. Both stay out by the rule's feature line (the rule's own reason).
- **Item 4, slice-11 cases passing for another reason.** I grouped the pass messages of all 391 negative cases of slice 11 (350 parse, 33 resolution, 8 runtime), chosen by `negative:` in `meta.tsv`.
  - I read every "unexpected …" pass by path: 36, plus 40 "unexpected token import" in `dynamic-import/syntax/invalid`. I read the fixtures of all 8 runtime negatives, and all 15 "loading rejected" passes.
  - No run in the whole file carries a loader message ("names no file", "module type", "cannot be read").
  - Passing on a refusal is impossible: the runner fails every run with a refusal (`crates/test262/src/run.rs:41-48`). None found.
- **Item 5.** 18 failing cases of slices 12 to 19 touch module parts: 6 on the BigInt refusal (slice 12) and 12 on `using` / `await using` (slice 15, one of them in `staging/`). None fails on behaviour slice 11 delivers.
- **Item 6, the numbers.** My own counter over the block and `meta.tsv` matches the block output on all 22 lines. Slices 1 to 19 hold 44931 / 85794 and the total is 53801 / 103360.
  - Head runs: slice 11 has 1294 cases, 1846 runs, 0 failed. Slice 19 passes 607 at the start, 620 on the base and 607 after.
  - Every number in the added paragraphs checks: 12 module cases, 11 with only the flag `module`, the directory counts, the 4 slice-12 cases. Each `close-into-11.tsv` line is 5 fields, sorted, with its third field a line of the block and its fourth field found in the start message.
  - No private name, home path or decision number in the added lines or the commit message.
- **Item 8.** Confirmed: `test262-moves-check` reads field 1 (the token) and field 2 (the slice). Field 3 (the item) is only required to be non-empty (`taskfiles/test262.yml:404`). The design's added sentence tells the reader the three items name refusals the parser no longer makes.
- **Item 10.** No comment names slice 11 for another slice's part, or the reverse.

**Item 7, plants on copies**
| plant | (1) | (2) | (3) | (4) | (5) |
|---|---|---|---|---|---|
| unchanged | 0 | 0 | 0 | 0 | 0, `slice 1281 lists 1281 incoming 0` |
| a slice-11 run that failed at the start set to Failed | **1** | 0 | 0 | 0 | 0 |
| a slice-11 run that passed at the start set to Failed | **1** | 0 | **1** | 0 | 0 |
| an incoming run set to Failed | **1** | 0 | 0 | **1** | 0 |
| a `close-into-11.tsv` line for a failing case | 0 | 0 | 0 | **1** | 0 |
| a `close-into-11.tsv` line for a passing slice-19 case | 0 | 0 | 0 | **1** | 0 |
| a case taken out of a story list | 0 | 0 | 0 | 0 | **1** |
| an incoming case's tsv line dropped, block line kept | 0 | 0 | 0 | 0 | 0 |

- `test262-check` reads no run lines and no `docs/plan/` file, and `test262-moves-check` reads only `moves.tsv`, so neither sees any of these plants. A failed run would show only in the full run's comparison with `expected.txt`.
- The defect none of them sees is the last row (finding 2).

**Item 9, the ESS target test.** It holds all three points of the ruling:
- the await answers the module's own request;
- the `import()` request stays recorded;
- its promise is still pending after a checkpoint.

Mutants, one pool job each, with my two cases present:
- **M1, the `import()` request dropped at the hook:** fails `an_import_call_request_stays_recorded_while_a_module_load_is_awaited` (`target.rs:3269`) and my `adversary_two_import_call_requests_around_a_module_request`. 31 passed, 2 failed.
- **M3, the module request's referrer lost when an `import()` request stands before it:** fails the same two (`:3281`, `:3321`).
- **M4, the await removing the oldest request instead of the one it answers:** fails the same two (`:3290`, `:3327`).
- I did not re-run the unit's own mutant (the await answering any referrer).

**Findings**
1. **`spec/domains/host.yaml:298`.** The model says the referrer of an `import()` load is a Script or Realm Record. An `import()` in a module body has the module as its referrer. My case `adversary_an_import_call_of_a_module_body_is_answered_with_the_module_as_referrer` passes: the target records the module's id and the await answers the request as a stated `ModuleLoad`, although its payload is a promise capability. No committed test held this before. Reached by any scenario whose module body calls `import()`. Origin: pre-existing.
2. **`docs/design/engine.md:3851`.** No check compares `close-into-11.tsv` with the block's `dir … 11` lines, and none checks the token condition of an incoming line. The last plant leaves (1) to (5), `test262-check` and the moves check green. The design admits part of this in point 4. Origin: pre-existing.
3. **`docs/design/engine.md:4887`.** `head-await-using-bound-names-in-stmt` passes on `unexpected token x`, not on its own early error (`var x`). The parser neither parses nor refuses `using` / `await using`, so 61 slice-15 cases pass on such a generic parse error. The added paragraph lists the case as passing without saying so. Origin: pre-existing.

**Cases added (uncommitted)**
- In `<trees>/swell-impl-close11/conformance/ess/src/target.rs`:
  - `target::tests::adversary_two_import_call_requests_around_a_module_request` (line 3305);
  - `target::tests::adversary_an_import_call_of_a_module_body_is_answered_with_the_module_as_referrer` (line 3336).
- Both pass on the unit's head (0.016 s and 0.032 s).

**Commands and result lines**
- My scripts in the work directory: `sh adversary-1/cand.sh` (919 lines, 15 with a failed start), `sh adversary-1/item5.sh` (18 lines), `awk -f adversary-1/count.awk` (equal to the block), `sh adversary-1/plant.sh` (the table above).
- Job 0, baseline: `RUSTFLAGS="-D warnings" SLOT_TIMEOUT=30m cargo nextest run --locked --manifest-path conformance/ess/Cargo.toml --profile default --config-file .config/nextest.toml target::tests::` gave `33 tests run: 33 passed, 6 skipped`, exit 0.
- Jobs M1, M3 and M4: the same command with `--no-fail-fast`, each `33 tests run: 31 passed, 2 failed`, exit 100. The file was restored after each.
- `git status --short` now shows only ` M conformance/ess/src/target.rs`: my two cases, 64 lines added and none removed against the saved original.

**Not attacked**
- No full test262 run of my own: no finding depended on one.
- No `task conform-engine` scenario run and no `cargo fmt` check of my cases.
- Not reviewed: `for-coordinator.md` and the unit's `swell --lib` run.
- Not looked at: the 2 Budget runs of slice 19.
- The pre-existing slice-3 failure, `String/prop-desc.js`, is outside this unit.

```findings
- file: spec/domains/host.yaml
  line: 298
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: The model says an import() load has a Script or Realm referrer, but an import() in a module body has the module as referrer and the target answers it as a stated ModuleLoad, which only the adversary case now holds.
- file: docs/design/engine.md
  line: 3851
  category: boundary
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: No check compares close-into-11.tsv with the block's dir lines of slice 11 or checks the token condition of an incoming line, so dropping an incoming case's tsv line leaves checks (1) to (5), test262-check and the moves check green.
- file: docs/design/engine.md
  line: 4887
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: head-await-using-bound-names-in-stmt and 60 other slice-15 cases pass on a generic parse error because the parser neither parses nor refuses using declarations, and the added paragraph lists the case as passing without saying so.
```
