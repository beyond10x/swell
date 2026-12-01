---
format: aep.planning-md/3
id: review-result:slice-16-round-1-panel
kind: review-result
status: active
title: 'Slice 16, round 1: the four plan critics and the read of the revision'
relations:
- reviews: story:finalization-registry-and-cleanup-jobs
- reviews: story:slice-16-conformance-close
- reviews: story:weak-ref-and-kept-objects
revision: 1
---
## What was read

The draft stories of slice 16 (weak references) on the plan branch, read once by the four plan
critics on 2026-11-29; the decomposer revised on their findings (head `415a4197` of the
plan branch) and the coordinating session read the revision.

## The scope critic

needs-revision

1. `story:weak-ref-and-kept-objects` and `story:finalization-registry-and-cleanup-jobs` — blocking — Wrong base counts in the Context and in the acceptance equation.
   - Place: weak-ref lines 53 and 97, registry lines 51 and 96.
   - The acceptance says `awk '$6 ~ /WeakRef is not defined/' ... | wc -l` prints 0 and "54 over the base run, restricted to the part". Registry says 86. Restricted to each part the base gives 52 and 82. The whole-file counts are 54 and 86, which include the close's 4-case list.
   - Evidence, restricting `.out/test262-base/runs.tsv` to the story list plus both guard lists:
     ```
     $6 ~ /WeakRef is not defined/                -> 52
     $6 ~ /FinalizationRegistry is not defined/   -> 82
     whole file                                   -> 54 and 86
     ```
   - Context lines 53 and 51 say "54 runs ... among the 62" and "86 runs ... among the 90". The list's own runs read 52 of 62 and 82 of 90.
   - Context line 51 says `typeof FinalizationRegistry is function` reads in 6 runs "among the 90". The list has 4. The whole file has 6, which includes 2 runs of the close's 4-case list.
   - Settle: use 52, 82 and 4, or say the numbers are whole-file counts. The check after the change is still 0.

2. `story:slice-16-conformance-close` — blocking — The determinism change cannot be done as the acceptance bounds it.
   - Place: line 51 (change), line 70 (acceptance, "`git diff --stat ... shows only added lines of the corpus`"), line 51 ("No new test").
   - The corpus entry must have "the test host run ... `run_job`" and the transcript must include "held values of every cleanup job".
   - The determinism host only records the kind and keeps no `Job`: `crates/swell/tests/determinism.rs:238-247` writes `format!("host_enqueue_finalization_registry_cleanup_job {:?}", job.kind())` and nothing else.
   - Running `run_job` and recording held values means new host code and driver code in that file. That contradicts "only added lines of the corpus".
   - The setup probe is also tied to the script list. `determinism.rs:772` says "the second probe runs 19 of the 27 scripts" and the test already takes 6.1 to 6.9 CPU s in collect mode. The close does not say what two more scripts cost.
   - Settle: state the host and driver change in Change and in the Writes line, and replace the `git diff` acceptance with a check that fits. Name the CPU bound the test keeps with the added scripts.

3. `set` (epic acceptance 5) — blocking — A promise narrowed silently.
   - Place: `.engineering/planning/epic/slice-16-weak-references.md`, Acceptance 5, "A script that uses `WeakRef`, `FinalizationRegistry` and `$262.gc`, run twice ... prints the same bytes".
   - The close's corpus is in `crates/swell/tests/determinism.rs`. It reads `agent.collect()` and has no `$262`, which exists only in `crates/test262`.
   - The runner test `the_gc_member_of_262_asks_for_a_collection` (weak-ref line 78) checks that a collection is requested, not that two runs match.
   - No story acceptance runs a script with `$262.gc` twice. Q1 option A also changes when `gc()` collects, so this is where it would show.
   - Settle: add to story 1's runner test, or to the close, one script with `$262.gc` run twice in two agents that prints the same bytes. Or state in the close that acceptance 5 is read through `collect()`.

4. `story:finalization-registry-and-cleanup-jobs` — note — `Job` fields and `Agent::run_job` overlap with slice 14.
   - Place: Parallel work, line 86.
   - Slice 14's epic claims timeout jobs: `slice-14-shared-memory.md:27` "`Atomics.waitAsync` timeouts as timeout jobs handed to the host (`HostEnqueueTimeoutJob`".
   - Slice 14's stories are not committed on the base, so I could not read their claim. If both build `Job` with a root, both will mark it done.
   - Settle: slice 14's story must say it extends the kind enum and `run_job` and does not build `Job`. The coordinator should check that when the plans meet.

5. `story:finalization-registry-and-cleanup-jobs` — note — This story is larger than the others and has a clean cut.
   - Cut A: the registry kind, the builtin, the cells and their charge, and the clearing. These carry the 45 cases and no HOST requirement.
   - Cut B: the hook call in `collect_now`, `Job` with a root, `run_job`, HOST-87, HOST-130 and HOST-134.
   - Cut B needs cut A, which would put a third story in order 2. I do not insist, because 12 tests and about 20 files are within earlier waves' sizes. The register-time charge for the `Job` (Q4) is the part that crosses the cut.

6. `story:slice-16-conformance-close` — note — The report for the 15 `host-gc-required` cases is optional.
   - Place: line 49, "or no line".
   - Checked: all 15 are `test/staging/sm/`. The base gives 10 first failing on `$262.gc` and 5 on `ArrayBuffer` or `Uint8Array`. They are slice 19's under the design rule (line 3856).
   - The epic's outcome names "the cases flagged `host-gc-required`". If the close takes none, nothing records why.
   - Settle: the report names each of the 15 as in or out, with its first failure.

7. `story:slice-16-conformance-close` — note — No check of the joined realm count.
   - The stories' own acceptances read 357 and 358 lines of `realm_places.txt`. Joined, the file is 355 + 2 + 3 = 360.
   - Neither the close nor any story checks 360 or the partition test after the join.
   - Settle: put `grep -c . crates/swell/tests/fixtures/realm_places.txt` printing 360 in the close, or name the coordinator's gate run as the check.

Checked and right:
- `lists.sh` prints `slice 82 lists 82 incoming 0`. The lists are 31, 45, 4 and 2 (82), and `close-later.tsv` is empty.
- Guards: 227 and 643 cases union to 870, with 1,733 runs, all `Passed` on the base. 870 + 31 = 901 and 870 + 45 = 915, as the bounds say.
- Base failing runs on the story lists are 62 and 90. Test counts are 9 + 1 + 1 = 11 and 11 + 1 = 12. The `later-parts.tsv` lines 349 and 350 are right.
- `HOST-87/89/130/131/134` are the five `pending slice 16` lines. Every promise of the epic outcome traces to a story, apart from the epic acceptance 5 gap in finding 3. Both `test262-slice 16` line formats match the passing slices' lines. Every symbol the stories name exists in the tree.

Decomposer's open questions, scope view:
- Q1: A. It is the one new public name and it is named in `surface.txt`.
- Q2: A, if slice 14's story says the converse (finding 4). Otherwise C.
- Q3: A.
- Q4: A.
- Q5: A.
- Q7: A. The close states both paths, and the move needs the `Int32Array` token lines.
- Q8: A. No case of the slice reads a cleanup call. A held `Job` keeps its registry rooted in the runner, so the runner's test should not run enough collections to matter.
- Q6 is not in the report; the numbering skips it.

Out of my lane:
- Design: whether `request_collection` served at the next safe point lets `$262.gc` then `deref()` in one entry behave as the 10 `host-gc-required` cases expect.
- Parallel: the shared `BuiltinId` part-selection lines and fault lists in `object/builtin_function.rs`.

```findings
- file: docs/plan/slice-16/../../.engineering/planning/story/weak-ref-and-kept-objects.md
  line: 97
  category: scope
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "the acceptance says 54 runs read WeakRef is not defined over the base restricted to the part, the part holds 52 (54 is the whole file); the finalization-registry story says 86 where its part holds 82"
- file: .engineering/planning/story/slice-16-conformance-close.md
  line: 51
  category: scope
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "the determinism change needs the test host to keep and run Jobs (determinism.rs:238-247 records only job.kind()), which the acceptance at line 70 'only added lines of the corpus' forbids"
- file: .engineering/planning/epic/slice-16-weak-references.md
  line: 1
  category: scope
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "epic acceptance 5 (a script using $262.gc run twice prints the same bytes) is checked by no story: the close corpus lives in crates/swell and has no $262, the runner test only checks a collection is requested"
- file: .engineering/planning/story/finalization-registry-and-cleanup-jobs.md
  line: 86
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "Job with a root and Agent::run_job are claimed here and by slice 14's timeout jobs, and slice 14's drafts do not say they only extend the kind"
- file: .engineering/planning/story/slice-16-conformance-close.md
  line: 49
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the 15 host-gc-required cases named by the epic outcome may be left with 'or no line' and nothing records each one's outcome"
```


## The acceptance critic

needs-revision

1. `weak-ref-and-kept-objects` and `finalization-registry-and-cleanup-jobs` — **blocking** — Change, the tests `a_stale_target_found_by_deref_ends_the_run_in_an_engine_fault` and `a_planted_stale_cell_target_ends_the_run_in_an_engine_fault`.
   - Both are placed in the integration binary (`tests/builtins_weak_ref.rs`, `tests/finalization_registry.rs`), with the clearing "planted off by a `cfg(test)` switch as `plant_keep_every_entry` does".
   - `plant_keep_every_entry` is a lib unit test: `crates/swell/src/object/weak_collection.rs:431`. An integration binary links the lib without `cfg(test)`, so the switch does not exist there.
   - `fault-injection` is a Cargo feature (`crates/swell/Cargo.toml:21`), but none of the acceptance commands enable it.
   - Epic acceptance 6 rests on these two tests.
   - Settle: move both into the lib `mod tests`, which changes the "9 tests under `builtins_weak_ref::`", the "11 tests under `finalization_registry::`" and the lib counts. Or specify a `FaultPoint` behind `fault-injection` and add `--features fault-injection` to the commands.

2. `weak-ref-and-kept-objects` and `finalization-registry-and-cleanup-jobs` — **blocking** — the base figures in Context and Acceptance are the slice's, not the story's. I counted over the story lists and the part lists in `.out/test262-base/runs.tsv`.
   - `WeakRef is not defined`: 52 over the part list, not "54 over the base run, restricted to the part" (weak-ref story, Acceptance, line 97).
   - `FinalizationRegistry is not defined`: 82, not 86 (registry story, line 96).
   - `typeof FinalizationRegistry is function`: 4, not 6.
   - 54, 86 and 6 are the sums over the slice, with the close's 4 joint cases and 2 typed-array cases included.
   - Settle: change them to 52, 82 and 4, and make the same change in the Context paragraphs (lines 53 and 51).

3. `weak-ref-and-kept-objects` and `finalization-registry-and-cleanup-jobs` — **blocking** — Acceptance, `grep -c . realm_places.txt` prints 357, and prints 358 in the other story.
   - Each figure is true only on a base without the other story. Both stories regenerate the file, and each unit "merges the wave branch into its head" before reporting.
   - With both in, the file has 355 + 2 + 3 = 360 lines.
   - Settle: state "357 before the other order-1 story is merged, 360 with both", or check `grep -c '^global\.WeakRef'` and `grep -c '^global\.FinalizationRegistry'` only.

4. `slice-16-conformance-close` — **blocking** — Acceptance (5) and Change, Q7 path: the equation does not follow from `lists.sh`.
   - `lists.sh` counts `close-later.tsv` as a list. A case on it that is no longer counted in slice 16 prints `outside` and exits 1.
   - The two typed-array cases sit on `close-slice-13.cases.txt`. A line for each in `close-later.tsv` (line 49) makes them `twice`, and exits 1.
   - A counted `incoming.tsv` case is on no list, so it prints `missing`.
   - So "over the run after the change ... the sum of the lists equals the count of the line `test262-slice 16`" cannot hold after any move or any incoming case.
   - Settle: say that a moved case leaves `close-slice-13.cases.txt` for `close-later.tsv`. Name the `lists.sh` output expected after the change, or drop the second half of (5).

5. `slice-16-conformance-close` — **blocking** — Change (determinism, line 51) against Acceptance (line 70).
   - The test host's cleanup hook records only `job.kind()` and drops the `Job` (`crates/swell/tests/determinism.rs:238-246`). `run_item` (line 1054) runs one script and one `collect()`, and never calls `run_job`.
   - "whose job the test host runs with `run_job`" therefore needs changes to the hook and to `run_item`, not just two `CORPUS` strings.
   - That contradicts "No new test" and `git diff --stat ... shows only added lines of the corpus`.
   - Where the entries go is also unstated. `corpus_setup` measures the scripts before `var h = []; while (true) h.push(...)` (lines 750-770), so an entry placed before it changes the measured budget.
   - The corpus has no `$262.gc` or `request_collection` call, but epic acceptance 5 names "a script that uses WeakRef, FinalizationRegistry and $262.gc".
   - Settle: list the hook and driver changes as writes and loosen the diff check to match. Name the entry positions (after the `h = undefined` item). Add a host function that calls `cx.request_collection()`, or say where `$262.gc` determinism is held.

6. `finalization-registry-and-cleanup-jobs` — note — Change, collector (line 72): "a second visit of the marked objects" after the sweep visits nothing. `Arena::sweep` calls `clear_marks` (`heap/arena.rs:495`) and `visit_marked_mut` reads those marks. Settle: name the link through the registries, or a visit of all live records, as the only form.

7. `finalization-registry-and-cleanup-jobs` — note — Change (lines 71-72): "make its job without allocating" from "the reservation".
   - The `Job`'s `Root` comes from `RootTable::hold`, which pushes onto `slots` when `free` is empty (`heap/roots.rs`). That table is not charged, and the reservation is a byte count only.
   - `collect_allocations` is set inside `collect::collect` (`collect.rs:444`), before `collect_now` makes the `Root`, so `a_collection_allocates_nothing_with_registries` cannot see it.
   - Settle: say how a root slot is reserved at `register`, or say that the `Root` is made after the collection and the test covers it.

8. `weak-ref-and-kept-objects` and `finalization-registry-and-cleanup-jobs` — note — Context sub-counts do not match the lists. WeakRef: `prototype/deref` is 8 and the constructor's own files are 16, not 9 and 15. Registry: `prototype/unregister` is 9 and the constructor's own files are 15, not 8 and 16. The totals (28, 44) are right; I counted with `sed 's|/[^/]*$||' story-*.cases.txt | sort | uniq -c`.

9. `weak-ref-and-kept-objects` and `finalization-registry-and-cleanup-jobs` — note — the test bounds are untimed, as the report says, and two loops are at the risk level.
   - The loops are 10,000 `deref()` calls (weak-ref) and 2,000 objects × 2 registrations (host_134).
   - `determinism.rs:764-772` records 1.6 CPU s for one corpus run in the collect mode, with 5 to 50 iterations per script.
   - The bound is under 2 s with a collection at every safe point.
   - Settle: give the loop sizes per mode, for example 1,000 in the collect mode.

10. `weak-ref-and-kept-objects` and `finalization-registry-and-cleanup-jobs` — note — "prints two lines that start with `test `" (and "three lines"): `grep -n` output starts with the line number. Settle: `grep -c '^HOST-89 test \|^HOST-131 test '` prints 2, and the same for the three of the registry story.

11. `set` — note — "Text needed before the first story" (report, last section): section 18 on `Cx::request_collection`, the `Job` root and `run_job` details, and the collection order in `engine.md`. Both stories say "the text ... before this story starts" and write no `docs/design`. No story owns it, and no acceptance checks it (they grep `surface.txt` only). Settle: an owner as in wave big-3's `story:modules-design-text`, plus a grep per story.

12. `slice-16-conformance-close` — note — Q7 option A makes the acceptance depend on whether slice 13 is on the base, which no file shows. Settle: depend on slice 13 as fact, or take B now.

Checked and right:
- 31 + 45 + 4 + 2 = 82. `lists.sh` over the base prints `slice 82 lists 82 incoming 0` and exits 0.
- The part sets are 901 cases / 1,795 runs and 915 / 1,823, with 870 guards (227 + 643) passing in every base run and 62, 90, 8 and 4 failing runs on the four lists.
- Test counts 9 + 1 + 1 = 11 and 11 + 1 = 12.
- The five `pending slice 16` lines (87, 89, 130, 131, 134), `later-parts.tsv` 349 and 350, and `expected.txt` line 238 for slice 16.
- `ROOT_SITES` is 6 on the base, and `collect_pending` already exists.
- The 355-line base file.

Not in my lane: `Job` and `run_job` shared with slice 14 (Q2), the shared files of both order-1 stories (`collect.rs`, `agent.rs`, `builtin_function.rs`), and the epic-level order of the closes that write section 12 and `expected.txt`.

Open questions:
- Q1: A. It is consistent with design section 18 (safe points only), and no case of the slice calls `gc`.
- Q2: A, with a `depends_on` edge or a fixed order against slice 14's story so that one `Job` lands first.
- Q3: A.
- Q4: A, since a looped `register` reaching `MemoryBudget` can be tested.
- Q5: A.
- Q7: A if slice 13 is a dependency of the close (finding 12); otherwise B.
- Q8: A, since the runner already keeps jobs in `jobs: Vec<Job>` (`crates/test262/src/host.rs:301`).


## The design critic

**needs-revision**

1. **Close story, blocking.** Its determinism acceptance cannot be met as written.
   - Place: `slice-16-conformance-close.md:51` and Acceptance (line 70).
   - It asks for a corpus script "whose job the test host runs with `run_job`", transcripts that include "held values of every cleanup job", and a diff of "only added lines of the corpus".
   - `crates/swell/tests/determinism.rs:238-246` has a cleanup hook that logs only `job.kind()` and drops the `Job`. Nothing keeps a job, runs it or records a held value. Corpus scripts cannot do that. It needs harness code (job keeping, a `run_job` call in `run_item`, a transcript line per job).
   - Settle: scope the harness change in `determinism.rs` explicitly and drop "only added lines of the corpus". The hook line should also show the registry or held value so that HOST-134 is not a comparison of identical `kind()` strings. Say to append the two scripts after the keeping loop (`CORPUS`, line 629 onward). The constants `FREE_OBJECT_SLOTS` and `LEAST_ROOM` depend on the scripts before it.

2. **Both order-1 stories, blocking.** They write a file that is written only at a release.
   - Place: `weak-ref-and-kept-objects.md:74`, `finalization-registry-and-cleanup-jobs.md:76`, and the acceptances `grep -c 'request_collection' conformance/host/surface.txt` prints 1 and `grep -c 'run_job' ... prints 1`.
   - `surface.txt` is headed `# swell 0.12.0`. Its commits are all `release: swell …`. The slice 10 stories (`job-queue-and-microtask-checkpoint.md:113`, `promise-constructor-then-and-jobs.md:114`) say it "is written at a release only". Between releases `host-surface-check` compares the tree with it and requires the names under `### Host interface` of `## [Unreleased]` in `CHANGELOG.md`.
   - Editing it hides the change from that check, and the grep acceptances then test the wrong thing.
   - Settle: drop the `surface.txt` hunks and the greps. Run `slot task host-surface-check`, report its lines, and let the coordinator name `Cx::request_collection`, `Agent::run_job` and the HOST lines in `CHANGELOG.md`, as the slice 10 stories do.

3. **Both order-1 stories, blocking.** Two base-run counts are wrong, and the acceptance equations repeat them.
   - Place: `weak-ref-and-kept-objects.md:53` and `:97`, `finalization-registry-and-cleanup-jobs.md:51` and `:96`.
   - Evidence: I counted the base `runs.tsv` over each story's list. `WeakRef is not defined` is **52** runs, not 54 (54 is the whole slice: 2 more are in `story-close`). `FinalizationRegistry is not defined` is **82**, not 86 (86 is the slice; `story-close` has 4). The `typeof FinalizationRegistry` runs in the registry list are **4**, not 6.
   - The acceptance says "54 over the base run, restricted to the part" and "86 over …". Restricted to the part they are 52 and 82. The 62 and 90 failing runs, 1,795 and 1,823 runs, 901 and 915 cases and 870 guards all check out.
   - Settle: replace 54, 86 and 6 with 52, 82 and 4 in both places.

4. **Order-1 stories, note: the design text is not owned.** The report lists text "needed before the first story" (`Cx::request_collection` in section 18, AddToKeptObjects at construction, `Job`'s root, the collection order). Both stories list `docs/design/` as "Not written" and say the text exists "before this story starts". No artifact or edge carries it. Settle: the coordinator commits it on the plan branch before the wave, or an order-0 story carries it with `depends_on` edges from both.

5. **Registry story, note: Job allocation inside a collection.** `RootTable::hold` (`heap/roots.rs:82-100`) does `slots.push` when the free list is empty. The story makes the `Job` and its `Root` in `collect_now` after `collect::collect`. The allocation counter covers only `collect::collect` (`collect.rs:444`), so `a_collection_allocates_nothing_with_registries` cannot see it. The "reservation" at `register` is a byte charge, not spare slot capacity. Settle: say that `register` reserves the root slot, or that the test counts `collect_now` whole.

6. **Both order-1 stories, note: loop sizes in the collect mode.** The tests run in both modes under 2 CPU s. They include 10,000 `deref()` calls, 1,000 distinct targets and a 2,000-object script run in two agents. The existing tests cut loop sizes in this mode (`determinism.rs:620`, `SQUARES` 50 to 5; `steps_per_entry` 2,000). A safe point after every instruction runs a full collection over the whole realm. Settle: name a smaller size for the collect mode.

7. **Close story, note.** `.out/test262-start` is a coordinator product that acceptance (3) reads, and its provenance is only "made by the coordinator". Acceptance (1) passes only if slice 13's typed-array constructors are in (Q7). The close does not say so under Acceptance. Add it as a precondition.

8. **Both order-1 stories, note.** Each regenerates `realm_places.txt` and is acceptance-checked alone: 357 lines and 358 lines. After the join the file has 360 lines, and slices 13 to 15 add more from the same 355. Settle: state 360 for the join in `waves-section.md`.

9. **Registry story, note.** `run_job_of_a_job_of_another_agent_answers_foreign_handle` is HOST-154, which `requirements.txt:154` marks `pending slice 14`. Settle: say that slice 14 closes the HOST-154 line against this test, or that this story moves it.

Checked and right:
- Edges: 3 declared, all inside the set, no cycle. The two order-1 stories are not a chain, and their shared insertion points are named per hunk (`array.rs:158` and `KIND_SITES` conflict textually; both say keep both).
- Acceptance reads: 4 traced to a producer in the set, 2 edges. I did not trace the close's reads of `.out/test262-start` and slice 13's typed arrays; both are outside the set.
- The partition `slice 82 lists 82 incoming 0` holds.
- Counts: 31, 45, 4 and 2 sum to 82, and the 164 runs match.
- Guards: 870 cases and 1,733 runs.
- Test counts: 9 and 11 named tests, plus 2 and 1 more, give 11 and 12.
- `ROOT_SITES` has 6 entries.
- `later-parts.tsv` lines 349 and 350 are as stated.
- `collect_pending` already exists, and `safe_point` runs after every dispatched instruction, so Q1 option A works for `$262.gc`.

Open questions:
- **Q1:** A. `collect_pending` and the safe point per instruction already exist.
- **Q2:** A holds under two conditions.
  - First, `Job` carries a private work enum (`Cleanup(Root)`) with `kind()` derived from it, not a single `Root` field beside a separate `kind`. Slice 14's Generic and Timeout jobs then add variants and do not rewrite the struct.
  - Second, slice 14's plan names the edge. Its `waves.md` entry puts its job story after the registry story, or its stories rebase onto it. Slice 14 has no commits yet, so no edge can be recorded from here.
  - Option C is not demonstrable alone: `Job` has private fields and nothing but a registry makes one. B puts a hard dependency on a plan that does not exist.
- **Q3:** A.
- **Q4:** A. The count of jobs is at most the count of emptied cells, so per-cell reservation covers them. See finding 5.
- **Q5:** A.
- **Q7:** A. Slice 13 is delivered before 16, so no move rule applies. Add the precondition from finding 7.
- **Q8:** A. The runner already pushes every job onto `host.jobs` (`host.rs:301`), so no change.


## The parallel critic

needs-revision

1. `story:weak-ref-and-kept-objects` and `story:finalization-registry-and-cleanup-jobs` (both) — blocking. Both stories write `conformance/host/surface.txt`, but that file is the snapshot of the last release.
   - Evidence: `docs/releasing.md:158-166` says "`conformance/host/surface.txt` holds it as it was at the last release". The gate step `host-surface-check` (`Taskfile.yml:151`) fails until `### Host interface` of `## [Unreleased]` names each new public item. The earlier stories assert `git diff --quiet "$BASE" -- ... conformance/host/surface.txt` (for example `array-from-async.md`). Here story 1's acceptance is `grep -c 'request_collection' conformance/host/surface.txt` printing `1`, and story 2's is the same for `run_job`.
   - The result: an implementor edits a release-only file, and the check passes without the changelog naming `Cx::request_collection` or `Agent::run_job`. Both stories say `CHANGELOG.md` is not written.
   - Settle it: drop `surface.txt` from both Writes and from both acceptances. Each story adds its name under `### Host interface` of `## [Unreleased]` and its acceptance runs `task host-surface-check`. `CHANGELOG.md` is then a third shared file, with both entries under one heading, so name it in both Parallel work sections. If the coordinator writes the entries, say that.

2. `set` — blocking. "Text needed before the first story" (report, last section) has no owner.
   - It names `host-interface.md` section 18 (`Cx::request_collection`, kept-list timing, `Job` root and `run_job` details) and the order inside a collection in `engine.md` Collector.
   - `grep request_collection docs/design/host-interface.md` prints nothing. Both stories say "Not written: `docs/design/`". The close writes only `engine.md` section 12, and it is order 2. The slice-17 story writes `host-interface.md` too.
   - Both stories say the text exists "before this story starts". Nothing in the set produces it, and no edge or step orders it.
   - Settle it: a text story or coordinator step at order 0 with `depends_on` edges from both order-1 stories. Or add the sections to each story's Writes with a named hunk. Then name the `host-interface.md` collision with slice 17.

3. `set`, the file-by-file answer. Every collision below is textual. Each is resolved by keeping both sides except where marked "regenerate".
   - `object/mod.rs`: both insert the variant, `KindTag`, trace and tag arms at the same anchor, after `WeakCollection` (lines 244, 272, 319, 348), before `ModuleNamespace`. Cited, both bodies. Keep both sides.
   - `object/array.rs:158`: both edit the one line `| ObjectKind::WeakCollection(_) => true,`. The last arm must be re-closed by hand, and a compile error shows a miss.
   - `heap/collect.rs`: both add an arm in the `visit_marked_mut` closure before `_ => 0` (line 427), and both push a record in the `mod tests` kind-site test. Story 1 alone changes `ROOT_SITES` and `mark_phase` (lines 334-339). The `KIND_SITES` anchors differ and are not adjacent.
   - `conformance/host/requirements.txt`: story 1 changes line 131 and story 2 changes line 130. Adjacent lines conflict. Lines 87 and 89 do not.
   - `builtins_symbol_values.rs:1483` (`assert_eq!(sizes, vec![184, 169])`) and `realm_places.txt`: regenerate. This needs a pool job of up to 30 minutes after the first merge. The acceptance lines `357` and `358` hold only on a lone branch. After both merge the count is 360, and slices 13, 14, 15 and 18 change it again. State the acceptance as "+2" and "+3 over the unit's base".
   - `limits.rs` (`BINDINGS_REALM_HEAP_BYTES`): both list it "only if the reading passes it". If both change it, the value must be re-measured on the join, not kept from either side.
   - `crates/swell/tests/main.rs`: excluded from both scopes. Both acceptances need `test-main.sh check` to pass, which needs each story's own `mod` line (`builtins_weak_ref`, `finalization_registry`). Add it to both Writes lines. The `mod` lines land at different places, so the merge is clean.
   - Clean, with at least one line between the hunks: `builtins/mod.rs`, `global_object.rs` (lines 101 and 102), the `intrinsics.rs` hunks (lines 237/243, 319/321, 686/687, 481/483) and the `builtin_function.rs` hunks (the fault-list pairs sit two lines apart).
   - In `agent.rs` and `host/mod.rs` the hunks are far apart. The `agent.rs` hunks are the `kept_alive` field, `collect_now` and `run_job`.
   - Verdict: no semantic collision, and two implementors can build both at once. The merge is mechanical only if the names in findings 1 and 3 are added to the Parallel work sections.

4. `finalization-registry-and-cleanup-jobs` — note, inferred. The anchors "after BigInt" (the last `BuiltinId` variant, part e, `global_object.rs:102`, `Intrinsic`, the struct, the list, the making) are the tail of every list. Slices 13, 14, 15 and 18 add globals and will pick the same tail. Their plans are not in the tree, so I cannot cite them.
   - Settle it: an anchor in the middle of each list for this story, or one anchor table per wave that gives each slice its own spot.

5. `story:finalization-registry-and-cleanup-jobs` — note. After `sweep()` the mark words are cleared (`arena.rs:495`). So "a second visit of the marked objects" after the sweep, to find registries with `emptied` set, sees nothing. The story needs either a link field or a new arena method. Neither `heap/arena.rs` nor `heap/mod.rs` is in its Writes. Name the file, or have the flag-visit run in the pass before the sweep and keep only the hook call after it.

6. `story:weak-ref-and-kept-objects` — note. "Not shared: `host/mod.rs`" is wrong, because story 2 lists `host/mod.rs` for `mod job;`. The runner's test file is unnamed ("`runner.rs` or the module"). `crates/test262/tests` holds `run.rs` and `runner.rs`, and slices 13 and 14 add `$262` members beside it. Name the file.

7. Both stories — blocking, wrong equations. Each acceptance says `awk ... 'WeakRef is not defined' | wc -l` prints `0` with "54 over the base run, restricted to the part", and 86 for `FinalizationRegistry`.
   - I ran the awk over the 901 and 915 case parts of `runs.tsv`. It prints 52 and 82.
   - The 54 and 86 are the whole-file counts. The extra 2 and 4 runs belong to the 4 joint cases and the 2 slice-13 cases, which sit on other lists.
   - Context also says "54 runs ... and 6 ... among the 62", but 54 + 6 = 60. The measured split is 52, 6 and 4 other messages (`prop-desc`, `prototype-from-newtarget-abrupt`).
   - Settle it: write 52 and 82, and fix the 54 + 6 and 86 + 6 sentences.

8. `story:finalization-registry-and-cleanup-jobs`, `Job` and `Agent::run_job` with slice 14. This is named, but only as "the lines in `hooks.rs` and `run_job` conflict". Without slice 14's plan I cannot check it.
   - If slice 14 adds `Generic` and `Timeout` work at the same lines, the options are an edge, or splitting `Job` into its own story (Q2 C).

Checked and right:
- The count 31 + 45 + 4 + 2 = 82, the parts 901 and 915, and 1,795 and 1,823 runs. The 62 and 90 failing runs match the base file. The guards share no case. The close's edges to both order-1 stories cover its 3 reads of their output (the joint cases, the pending count, `run_job` in the corpus).
- Surfaces: 3 stories placed as cited (the new files are marked inferred, and the files do not exist yet), 0 unplaceable. Reads traced to a producer in the set: 3, and the two `depends_on` edges record all 3.
- Slice 17 touches no source file of slice 16. It shares `requirements.txt`, `host-interface.md` and the gate files of the close, and the close names the gate files.

Out of my lane:
- Both "planted fault" tests sit in `crates/swell/tests/*.rs` and use "a `cfg(test)` switch". An integration binary links the library without `cfg(test)`.
- The existing plant, `plant_keep_every_entry`, is a unit test in `weak_collection.rs` that writes `agent.heap` directly. The acceptance counts 9 and 11 tests in the new test files.
- Move them to the lib unit tests or use `fault-injection`.

Open questions:
- Q1: A.
- Q2: A is parallel-safe only if slice 14's plan adds its kinds as new hunks. If it does not, C (a shared story) is the only option that removes the collision.
- Q3: A.
- Q4: A.
- Q5: A.
- Q6: missing from the list (it goes from Q5 to Q7). Say what it was, or renumber.
- Q7: A. Option B edits `moves.tsv`, `later-parts.tsv` and `engine.md` section 12, which are shared with the other closes.
- Q8: A. Option B would write `crates/test262/src/host.rs`, which slices 13 and 14 also write.


## The read of the revision

Read by the coordinating session on 2026-11-29, on the revision of the plan branch. Verdict:
the three stories are taken as revised; the close is not dispatched before the typed-array
constructors of slice 13 are on the wave branch.

- The blocking findings are settled in the story text: the base counts of the two
  order-1 stories are the part's (52, 82 and 4); `conformance/host/surface.txt` leaves
  both writes and both acceptances, since it is written at a release only; the two
  planted-fault tests are tests of the library; the count of realm places is stated as
  lines added over the unit's base and the joined count is the close's check; the close
  scopes its change of the determinism host and driver and names where the two scripts
  go; the acceptance of the epic on `$262.gc` is held by a test of the runner in the
  first story.
- Decided by the coordinating session: the questions of the decomposition on option A;
  `Job` carries a private work enum with one variant, so the timeout jobs of slice 14 add
  variants and rewrite no field; the design decisions of the weak references are carried
  by the stories, and the paragraphs for the design documents come from the units' notes;
  no split of the registry story.
- Checked on the revision: `aep plan artifact validate` prints `valid`; `lists.sh` over
  the base run prints `slice 82 lists 82 incoming 0`.
- Open at the start of the close, and settled before it is dispatched: the CPU bound the
  decomposer wrote for the determinism test with two more scripts (4 s in the default
  mode, 8 s with a collection at every safe point) is above the bound of a gate test in
  `AGENTS.md`; the close is given the bound the test holds on its base, read on the build
  node, and adds no more than its two scripts cost.
- The test of `$262.gc` in two runs is in the default mode only: the runner's crate does
  not forward the collect feature.
