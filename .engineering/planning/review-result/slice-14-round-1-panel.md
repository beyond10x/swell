---
format: aep.planning-md/3
id: review-result:slice-14-round-1-panel
kind: review-result
status: active
title: 'Slice 14, round 1: the four plan critics and the read of the revision'
relations:
- reviews: story:atomics-object-and-element-access
- reviews: story:atomics-read-modify-write
- reviews: story:atomics-wait-notify-and-wait-async
- reviews: story:ess-target-job-commands
- reviews: story:host-job-tokens-and-run-job
- reviews: story:shared-array-buffer
- reviews: story:slice-14-conformance-close
revision: 1
---
## What was read

The draft stories of slice 14 (shared-memory) on the plan branch, read once by the four plan
critics on 2026-11-29; the decomposer revised on their findings (head `69d9b0b4` of the
plan branch) and the coordinating session read the revision.

## The scope critic

needs-revision

1. **blocking** — `story:host-job-tokens-and-run-job`, Context "Needs of slice 16" and Change (`Job`, `host/job.rs`, `run_job`). The story claims the same outcome as slice 16's `finalization-registry-and-cleanup-jobs`, with an incompatible record shape.
   - Slice 16 says (its Change, `hooks.rs` bullet): `Job` gets private fields "the agent key, the realm and `work`, a private enum whose one variant is `Cleanup(Root)`; `kind()` is derived from `work` ... so that slice 14 adds `Generic` and `Timeout` variants to `work` and rewrites no field".
   - It also builds `Agent::run_job` (foreign handle, `outermost_entry` in the job's realm), `host/job.rs` and `mod job;`. Its "Needs of other slices" says slice 14 "extends the `work` enum of `Job` and `run_job` of this story and builds neither".
   - This story misreads that shape: "private fields agent key, `Root`, `kind` and `realm`", plus a new `root` and `result` field. Slice 16 has no `root` or `kind` field.
   - If both merge, they collide at the `Job` struct in `hooks.rs` (lines 31 to 52). The fallback "builds the record and `run_job` itself" (D7 default A) collides at `run_job` and `host/job.rs`. "Keeps both stories' lines" cannot reconcile two different struct definitions.
   - HOST-154 is also claimed twice. Slice 16 writes `run_job_of_a_job_of_another_agent_answers_foreign_handle`, and says slice 14 "closes that line and may name" it. This story writes `host_154_a_job_of_another_agent_answers_foreign_handle` in the same file, hedged with "not written twice".
   - Settle it by rewriting the story as an extension of slice 16's story:
     - Add `Generic { promise: Root, result: WaitResult }` and `Timeout { promise: Root }` to `work`, with arms in `kind()`.
     - Add `enqueue_generic_job` and `enqueue_timeout_job`.
     - Add two `run_job` arms and the empty `time_out_waiter`.
     - Add the two compile_fail tests for HOST-88 and HOST-151.
     - Name slice 16's test for HOST-154 and drop the story's own. The test count becomes 5, and so does the acceptance.
     - Remove the fallback, or make it the exact enum shape above.
     - Order it after slice 16's story (the coordinator adds the edge). D7 is then option B, because slice 16's story is already active.
   - The hook-struct hunk and the `git grep 'come with slices 10 and 14'` acceptance change with the shape.

2. **blocking** — `story:slice-14-conformance-close`, Acceptance, first sentence. The line `test262-slice 14 <c> <r> 0 0 <c> <c> 0 0` puts `0 0` in the excluded and not-applicable fields.
   - Its own Change gives `598 1192 112 7 479 479 0 0`, and check (7) says the line "carries `112 7`". The base line is `598 1192 112 7 479 0 479 0` (`conformance/test262/expected.txt:236`).
   - A literal reader would remove the 112 exclusion to get `0 0`, which widens the 112 and the 7.
   - Settle it by writing `112 7` in that sentence, so the acceptance matches the Change line.

3. **note** — `story:slice-14-conformance-close`, Change "The ESS target" and Writes (`conformance/ess/src/target.rs`, `lib.rs`, `taskfiles/conform-engine.yml`). This is reach beyond the epic, and the story is too large for one unit.
   - The epic never names the ESS target or the `conform-engine` floors. The only source is the code comment "slice 14 brings it" (`target.rs:68`, `:547`).
   - The same story's Out of scope says "Any engine, compiler, parser or runner source file", which contradicts writing target code with two new tests.
   - It also waits on three full runs and writes section 12.
   - Slice 11 made this its own story (`ess-target-module-commands`). Take D6 option B: a seventh story after `atomics-wait-notify-and-wait-async`, with the target changes and floors, and add one outcome line to the epic.

4. **note** — `epic:slice-14-shared-memory`, "Open, to be settled by this epic's first story". The decomposer answered both items: the 112 are already excluded (598 = 479 + 112 + 7), and 615 = 598 + 12 `immutable-arraybuffer` + 5 slice-19 cases. No story is "the first story" that records the answers. They are only in the close's Context.
   - Settle it by having the coordinator move the answers into the epic text.

5. **note** — the 5 staging cases (`sm/Atomics/cross-compartment.js`, `detached-buffers.js` and three `*-variable-length-typed-arrays.js`).
   - Slice 19's plan lists them in `docs/plan/slice-19/later-14.cases.txt`. Slice 14's close decides by rule whether they come in. The two plans agree, and no case is lost or counted twice. The coordinator should check that the slice-19 close reads `close-into-14.tsv`.

**Checked and right**
- The epic has 6 acceptance items and 4 outcome bullets, and all are traced to a story. The hook is in `shared-array-buffer`, timeout jobs and the runner loop in `atomics-wait-notify-and-wait-async`, not-applicable in the close, and `Atomics.pause` in `atomics-object-and-element-access`.
- The 112 and 7 stay out. `not-run.sh` printed `agents 112` and `can-block 7`.
- `lists.sh` printed `slice 479 lists 479 incoming 0`. The sums 218+45+106+109+1 = 479 and the directory counts hold: rmw 16+6×15 = 106, wait 47+35+27 = 109, core 45.
- The joint case reads `Atomics.add` and `waitAsync`, and sits only on the close.
- The four part sizes (577, 404, 465, 5,410) match the union of each list with its guards. Overlap with the case lists of slices 13, 15, 16 and 19 is 0.
- The 9 `immutable-arraybuffer` cases in the `Atomics` directory line account for 389 vs 380.
- No story narrows the 112 or the 7. The wait story keeps `CanBlock` false and adds no `$262.agent`.

**Decomposer's open questions**
- D1: A (a flag on the buffer record).
- D2: A, following slice 13's rule if it states one.
- D3: A.
- D4: A.
- D5: A.
- D6: B (a seventh story; finding 3).
- D7: B, or A only with the exact `work`-enum shape of slice 16 (finding 1). Slice 16's story is already active, so wait for it.

Files: the stories are under `<trees>/swell-plan-slice-14/.engineering/planning/story/`, and slice 16's is `<trees>/swell-wave-big-3/.engineering/planning/story/finalization-registry-and-cleanup-jobs.md`.

Out of lane, not set on the verdict:
- The acceptance of `atomics-read-modify-write` and `atomics-wait-notify-and-wait-async` both regenerate `realm_places.txt` and `builtins_symbol_values.rs` (parallel-safety lane).
- The wait story edits the runner's `judge_async`, which slices 15 and 16 may also touch (parallel-safety lane).


## The acceptance critic

needs-revision

1. `slice-14-conformance-close`, Acceptance line 75 (`blocking`). The first line it prints is wrong: `test262-slice 14 <c> <r> 0 0 <c> <c> 0 0`.
   - The fields are cases, runs, excluded, not applicable, run, passed, failed, budget (`crates/test262/src/count.rs:532`).
   - The sentence puts `0 0` in excluded and not applicable and `<c>` in run. Check (7) of the same Acceptance and the Change's `expected.txt` text both say `... 112 7 479 479 0 0`.
   - It cannot be satisfied as written. Fix: `test262-slice 14 <c> <r> 112 7 <n> <n> 0 0`, with `<n>` the run cases after the moves.

2. `slice-14-conformance-close`, Context line 42 and Acceptance check (1) at line 75 (`blocking`). Both say 958 runs for the 479 run cases. The real number is 954.
   - `awk -F'\t' '$2=="14" && $5!="Passed"' base/runs.tsv | wc -l` prints `954`. Four cases have one run each.
   - The four story parts sum to 432 + 90 + 212 + 218 + 2 (joint) = 954.
   - 1,192 is 954 plus 238, the runs of the 119 cases not run. Fix: 954 in both places.

3. `set` (the four test262 stories: `shared-array-buffer`, `atomics-object-and-element-access`, `atomics-read-modify-write`, `atomics-wait-notify-and-wait-async`) (`blocking`). Acceptance can be met on a base that lacks slice 13, and it does not say what it reads when slice 13 is there.
   - The dependency on slice 13 appears only in the `Writes` paragraphs ("cannot pass its list before slice 13 is delivered"), not in any Acceptance.
   - The base run hides the dependency, because it records only the first failure. In the object story, 42 of 90 runs read "Atomics is not defined". A grep over the case files finds cases that read typed-array, DataView or `ArrayBuffer(` names: 185 of 218 (SAB), 26 of 45 (object), 85 of 106 (rmw), 99 of 109 (wait).
   - The paragraph "A case of the list that ends on a part outside this story (a harness constructor of slice 13 that is not built on the unit's base, say) ... the coordinator takes it off the list" lets a unit with no slice 13 drop most of its list. It still gets `check.sh` exit 0 on the rest, and the dropped cases go to `close-later.tsv` with no owner.
   - Check (b) (no "X is not defined" line) passes on such a base, and check (a) passes on the reduced list.
   - Fix, in each of the four test262 paragraphs:
     - Open with a base condition read from the base run, for example `awk -F'\t' '$2=="13" && $5!="Passed"' .out/test262-base/runs.tsv | wc -l` prints `0`. Say that no acceptance is claimed when it prints more.
     - Limit the hatch to a failure whose message names no slice-13 constructor (`Int*Array`, `Float*Array`, `BigInt*Array`, `DataView`, `ArrayBuffer`, `testTypedArray.js`).

4. `atomics-wait-notify-and-wait-async`, `atomics-read-modify-write`, Acceptance (a) (`note`). It prints the literal `B 5301 F 109` (wait) and `B 359 F 106` (rmw) "over the base run the coordinator made on the join".
   - Those two stories start after the object story is merged. `Atomics` exists on their base and `Atomics.wait` is undefined, so a case that only asserts a `TypeError` passes with no code. The wait list has 12 runs that fail today on "Expected a TypeError but got a ReferenceError".
   - B and F then move against each other. `bound` (5410, 465) does not move, because it is B+F−R.
   - Fix: make `exit 0`, `passed` equal to `bound` and `R 0` the criterion, and have the unit report the B and F it measured.

5. `host-job-tokens-and-run-job` (`note`).
   - The Change opens with "the five lib tests", then lists six names, and the report and Acceptance say 6.
   - Acceptance says the listing "lists the 6 tests ... the file may hold slice 16's tests too". A count of 6 cannot hold when slice 16 is on the base. Fix: name the six tests in the Acceptance.
   - The jobs guard prints `passed 2097 bound 2097 B 2097 F 0 R 0` before and after, and the Acceptance says so itself. That reads the same with or without the work, so the six tests and the `compile_fail` pair are the real check. Fix: say so, and do not count the guard as a check of the story.

6. `atomics-read-modify-write`, Change "Termination" (`note`). It says a stop "ends the call before the write; the element is as it was".
   - The same Change orders the work as read old bytes, apply, write, then answer the old value as `RawBytesToNumeric`. For a 64-bit element that answer makes a BigInt through `new_bigint`, which charges. A `MemoryBudget` stop there comes after the write.
   - No test can show either reading: the story adds none, and test262 sets no memory budget.
   - Fix, either of:
     - make the old value (BigInt included) before the write, and add one test under 1.5 s that reaches the budget on `Atomics.add(big64, 0, 1n)` and reads the element unchanged;
     - reword to "a stop at the BigInt answer leaves the write done".

7. `atomics-object-and-element-access` and `atomics-read-modify-write`, the two stories with no test of their own (`note`). Is the part run enough to hold their charges and limits?
   - Object: yes, as far as the story claims. It allocates nothing apart from the BigInt in `new_bigint`. The walk (`builtins_symbol_values`) calls each new function once, in both modes, and `grep -c '^global\.Atomics'` equal to 4 holds the places. `realm_places.txt` has no `Atomics` line today: the SAB and Atomics grep prints 0.
   - Rmw: the walk and the `+7` count hold the places only. See finding 6 for the unheld claim.
   - Neither story lists `crates/swell/src/host/limits.rs` (`BINDINGS_REALM_HEAP_BYTES`) under writes, as `shared-array-buffer` does conditionally. A red `test-realm-sizes` from the new object has no file to fix it in. Fix: add the same conditional line to the object story.

8. `slice-14-conformance-close`, Change, ESS floor (`note`). Acceptance says "the two values of `taskfiles/conform-engine.yml` equal the measured ones".
   - Only `ESS_UNSUPPORTED_MAX` (line 5) is a value. The floor 24 is text in the description (lines 9 and 30) and a literal in the awk (line 92).
   - Fix: name those lines and add `grep -n 'fewer than' taskfiles/conform-engine.yml` as the check. The module comment to drop is at line 67, not 65.

9. `slice-14-conformance-close`, Acceptance (`note`). It is one paragraph of about ten independent checks, plus the ESS arms and the taskfile edit. This is the same shape as the close of slice 12, so it is not blocking. D6 below would split the ESS part off.

Checked and right:
- Recount over the base run (`runs.tsv` is byte-identical in the worktree):
  - `lists.sh` prints `slice 479 lists 479 incoming 0`.
  - `not-run.sh` prints `agents 112` and `can-block 7`.
  - Each part, with the decomposer's two lines confirmed:

    | Part | Cases | Runs | Line | `failing` lines |
    |---|---|---|---|---|
    | `shared-array-buffer` | 577 | 1,139 | `passed 359 bound 359 B 359 F 218 R 218` | 432 |
    | `atomics-object-and-element-access` | 404 | 797 | `passed 359 bound 359 B 359 F 45 R 45` | 90 |
    | `atomics-read-modify-write` | 465 | 919 | `passed 359 bound 359 B 359 F 106 R 106` | 212 |
    | `atomics-wait-notify-and-wait-async` | 5,410 | 10,598 | `passed 5301 bound 5301 B 5301 F 109 R 109` | 218 |
    | `host-job-tokens-and-run-job` (jobs guard) | 2,097 | 4,147 | `passed 2097 bound 2097 B 2097 F 0 R 0` | none |

  - Guard sizes: realm 707 runs, async 9,542, jobs 4,147. All three guards pass in every run on the base and none overlaps slice 14.
  - The "not defined" counts (SAB 242, Atomics 42, 56 and 102), the part percentages, the 355 lines and 7 places of `realm_places.txt`, and the `swell::lib::host::job::tests::` form of HOST-154 all match the files.
  - The test counts (3, 4 plus 2, 6 plus 2) match the lists in Change. Every test module the filters name exists.
- The `expected.txt` lines the close writes for `built-ins/Atomics` (`389 121 7 261 261 0 0`) and `built-ins/SharedArrayBuffer` match the field layout and sum correctly. Check (5) printing `2` is right. I did not run the runner or any build.

Decomposer's open questions (my lane only):
- D6: option B, a seventh story. The ESS arms, `target.rs`, `lib.rs` and the taskfile touch none of the close's files, and it removes the multi-check paragraph of finding 9.
- D2: option A is consistent with the SAB acceptance (`new SharedArrayBuffer(2 ** 40)` is a `RangeError`, a grow past the charge is `Terminated(MemoryBudget)`). Both are checkable. Keep A.
- D7: option A, with the Acceptance naming both cases (slice 16's story on the base or not). The `git grep 'come with slices 10 and 14'` check prints nothing in both cases, so only the lib tests tell them apart.

Out of my lane: stories 4 and 6's `realm_places.txt` and `builtins_symbol_values.rs` partition sizes are regenerated by two stories at once. Whoever merges second must rerun the task on the join.


## The design critic

needs-revision

1. `story:host-job-tokens-and-run-job` — blocking. The record `Job` does not fit slice 16's, so the story would rewrite fields rather than add variants.
   - Place: Context line 25, Change lines 40 and 44, Acceptance line 57.
   - Slice 14 text: Change line 40 says "`Job` gets the private fields `agent`, `root: Root` and `result: Option<WaitResult>` after `kind` and `realm`". Line 25 says "this story adds the field `result` ... to what it built".
   - Slice 16 text (`finalization-registry-and-cleanup-jobs.md:80`): `Job` has "the agent key, the realm and `work`, a private enum whose one variant is `Cleanup(Root)`; `kind()` is derived from `work` ... and is no field, so that slice 14 adds `Generic` and `Timeout` variants to `work` and rewrites no field".
   - So after slice 16 there is no `kind` field and no `root` field. The `Root` sits inside the variant, and `result` belongs to the `Generic` variant only.
   - Slice 16's design fits slice 14 as the order "16 first, then 14". The slice 14 text does not.
   - Settle it by rewording to this primary case. Add `Generic { promise: Root, result: WaitResult }` and `Timeout(Root)` to `work`. Add their two arms to `kind()` and to the `run_job` match. Add no field. `WaitResult` is not `Option`. `Job::new` becomes the constructor slice 16 left, or one per variant, and the unit says which.
   - The fallback (slice 16 not on the base) keeps the same shape: `Job { agent, realm, work }` with only the variants `Generic` and `Timeout` plus `Cleanup`. The fields `kind`, `root` and `result` are dropped from the text. That way the two stories cannot diverge on the struct.

2. `story:host-job-tokens-and-run-job` — blocking. Four sentences are wrong when slice 16 merges first.
   - a. Acceptance line 57: `git grep -n 'come with slices 10 and 14' -- crates` "prints nothing (one line on the base)". Slice 16 rewrites the `Job` doc comment, so the base may already print nothing. Word it as "prints nothing", with no count on the base.
   - b. Context and Change say `FinalizationRegistryCleanup` "answers `Terminated(EngineFault)`" in this story's arm. With slice 16 on the base that arm is real, so say "left as slice 16 built it".
   - c. `run_job` is "in `host/job.rs`" and "the same file". Slice 16 allows `host/job.rs` or `host/agent.rs` (its line 80). This story's Writes excludes `agent.rs`, so say "in the file slice 16 put it in".
   - d. `outermost_entry` is a private `fn` of `host/agent.rs` (line 685). A `host/job.rs` of this story cannot call it unless `agent.rs` changes. In the fallback this story needs a `pub(super)` on it. Name that one-line edit in Writes (the "smallest change" clause is too vague here).

3. `story:host-job-tokens-and-run-job` — note. The tests overlap.
   - Slice 16 has `run_job_of_a_job_of_another_agent_answers_foreign_handle`, and its line 84 says slice 14 "may name" it for HOST-154.
   - This story writes `host_154_a_job_of_another_agent_answers_foreign_handle`, and its count of "6 tests" is exact.
   - Settle it: if slice 16's test is on the base, name it for HOST-154 and drop this one (5 tests). Otherwise write this one. Say which in the report.
   - The slice 16 check of a stale realm is not stated. This story adds `StaleHandle` only if it is absent.

4. `set` (the seam files) — blocking, small. `mod wait` and `mod rmw` have no stated visibility.
   - `story:atomics-wait-notify-and-wait-async` has `host/agent.rs` call `crate::builtins::atomics::wait::trace_roots(agent, mark)` (its line 57). Its `host/job.rs` `time_out_waiter` also calls into `wait.rs`.
   - Order 2 (line 49) only says `pub(crate) mod atomics;`. The seam functions are `pub(super)`.
   - The wait story is told not to write `atomics/mod.rs` (its line 66). With `mod wait;` private to `atomics`, the wait story does not compile without that edit.
   - Settle it: order 2 declares `pub(crate) mod wait;` and `pub(crate) mod rmw;` and gives the seam a `pub(crate) fn trace_roots` stub. Otherwise the wait story's Writes gains the `mod.rs` line.
   - The rest of the seam holds, see "Found right".

5. `story:atomics-read-modify-write` and `story:atomics-wait-notify-and-wait-async` — note. They contradict each other about the two generated fixtures.
   - The sentence in rmw line 37 says "the later merge keeps the lines of both stories". The next clause says "takes either side and runs the task again".
   - `the_partition_of_the_file_agrees_with_an_fnv_computed_apart` holds part sizes that depend on the full set of places. A line-wise union of the two sides gives the wrong sizes.
   - The join has to regenerate both files (7 + 3 places, 11 + 3 `global.Atomics` lines after the close). Say that the join regenerates them, in both stories and in the close.

6. `story:shared-array-buffer` D2 — note. The stated default contradicts HOST-11.
   - `host-interface.md:286` HOST-11 (slice 13) says: `new ArrayBuffer(n)` "with n larger than what is left of the memory budget throws a `RangeError` ... and the agent stays `Alive`".
   - The story (line 43) says "if slice 13 states none: RangeError for a length above `memory_bytes`, the termination otherwise".
   - Slice 13 does state one, and its measure is "what is left", not `memory_bytes`. Settle it: SAB calls the function slice 13 made for `ArrayBuffer`, and the story cites HOST-11 in place of its own default.
   - The `grow` refusal as `Terminated(MemoryBudget)` is not in HOST-11 and stays the story's decision.

Found right.
- Edges: I walked 17 edges, including the epic edges to slices 13 and 15, and found no cycle. The 5 acceptance reads that cross stories each have a `depends_on` edge. The orders 1, 2, 3 and 4 are not a single chain.
- Seam: apart from findings 4 and 5, `rmw.rs` and `wait.rs` hold. The order-3 stories write disjoint files except for the two generated fixtures and the generated `tests/main.rs`. The wait story's `agent.rs` hunks name their insertion points.
- D1 to D5 against the design: see below.

Decisions, which are already decided where.
- D1 (flag or object kind): the design does not decide it, and slice 13's plan has no buffer story yet. Take A.
- D2: decided by HOST-11 for `ArrayBuffer`. Take the measure "what is left", the same function (finding 6).
- D3: not in the design. The clause and `isLockFree/expected-return-value.js` need only that 4 is true and the others are stable booleans. Take A.
- D4: half decided. `host-interface.md:1244` and `engine.md:3777` say the runner runs a timeout job "when the queue is otherwise empty". Order by least `milliseconds`, generic jobs in arrival order and the 4,096 bound are the story's own. Take A.
- D5: the specification words it (EnqueueResolveInAgentJob goes through HostEnqueueGenericJob). Design 11 does not forbid it. Take A.
- D7: take A with the wording of findings 1 and 2.
- D6 is outside my lane.


## The parallel critic

needs-revision

1. `host-job-tokens-and-run-job`, blocking. Context ("Needs of slice 16") and Change (hooks.rs bullet) disagree with slice 16's `finalization-registry-and-cleanup-jobs`.
   - Slice 16 (hooks.rs bullet, line 80 of its story, in `swell-wave-big-3`) gives `Job` the private fields agent key, realm and `work`, an enum whose first variant is `Cleanup(Root)`. It says: "`kind()` is derived from `work` ... and is no field, so that slice 14 adds `Generic` and `Timeout` variants to `work` and rewrites no field".
   - This story assumes the opposite: fields `agent`, `root`, `kind`, `realm`, plus `result`. Its first branch ("adds the field `result` and the arms") does not fit slice 16's record.
   - Its second branch builds the record itself with a `kind` field. Merged with slice 16's story, that is a semantic conflict, not a textual one. One side's `Job` and `run_job` must be rewritten.
   - Colliding surfaces, all cited:
     - `host/hooks.rs`, the `Job` hunk (lines 31 to 52 on base). Both stories rewrite it, and the doc comment line "come with slices 10 and 14".
     - `host/job.rs`. If slice 14's story builds it, both stories create it (add/add). Each also puts a `mod tests` there.
     - `host/mod.rs`, the `mod job;` line. Both add it after `interrupt;`, so the same line twice, trivial.
     - `host/agent.rs`. Slice 16 puts `run_job` there or in `job.rs`, and edits `collect_now`.
     - A HOST-154 test. Slice 16 writes `run_job_of_a_job_of_another_agent_answers_foreign_handle`, this story `host_154_a_job_of_another_agent_answers_foreign_handle`. The story's clause "keeps the earlier name" is the only rule.
   - What would settle it: this story names slice 16's shape in both branches.
     - `work: Work` is private, with variants `Cleanup(Root)`, `Generic { promise: Root, result: WaitResult }` and `Timeout(Root)`. `kind()` is derived and is not a field.
     - `run_job` is in `host/job.rs`.
     - The fallback builds that same shape, so the later merge is "keep both variants and arms".
     - Or add an edge so slice 16's story lands first. That choice is the coordinator's.

2. `host-job-tokens-and-run-job`, note. `outermost_entry` is a private `fn` in `host/agent.rs` (line 685). `host/job.rs` is a sibling module and cannot call it. The story says `agent.rs` is "Not written".
   - Evidence: `grep -n "fn outermost_entry" crates/swell/src/host/agent.rs` gives `fn outermost_entry(`, with no `pub`.
   - It also returns `Outcome<Root>`, while `run_job` returns `Outcome<()>`.
   - Settle: list `agent.rs` in Writes with one `pub(super)` on that function. Slice 16's `run_job` needs the same word, so whichever merges second keeps one line.

3. `atomics-object-and-element-access`, note. The seams are declared `pub(super)` for `install` and `run`, but the story does not say `mod rmw;` and `mod wait;` are `pub(crate)`.
   - `atomics-wait-notify-and-wait-async` needs `crate::builtins::atomics::wait::trace_roots` from `agent.rs`. It needs the waiter type as a field of `Agent`. It needs `wait::` from `host/job.rs`.
   - If the modules are private, the wait unit edits `atomics/mod.rs`, which its Writes forbid. The rmw unit does not touch it, so there is no collision, only a hidden write.
   - Settle: order 2 declares `pub(crate) mod rmw; pub(crate) mod wait;`.

4. `atomics-read-modify-write` and `atomics-wait-notify-and-wait-async`, note. Their merges are mechanical except for one line. The two files they share:
   - `realm_places.txt`: both insert after `global.Atomics.pause`, so git reports a conflict. Regenerating by `task realm-places-expected` settles it, and the order is deterministic because `mod.rs` calls `rmw::install` before `wait::install`.
   - `builtins_symbol_values.rs`: the line `assert_eq!(sizes, vec![184, 169]);` (line 1483) is rewritten by each. The merged value is neither side's.
   - Both stories say "takes either side and runs the task again". The task writes only the `.txt`. The sizes come from running the cover test and reading its print.
   - Settle: both stories add "and runs `the_partition_of_the_file_agrees_with_an_fnv_computed_apart`, then writes the sizes it prints".
   - The same line is rewritten by every unit of slices 13, 15, 16 and 18 that adds a place. At each merge it needs a run, not a text pick.

5. `shared-array-buffer` and `atomics-object-and-element-access`, note. The `run_builtin` parts and the nine-group limit.
   - Both stories pick "the part that holds the fewest groups on its base". Part e holds two on base (`builtin_function.rs` lines 883, 1143).
   - Slice 16's registry story and slice 13's stories choose part e on their own bases too. At the join, part e can pass nine. The repair is a new part f with an arm of its own and a fault line in every other part. That is not "keep both sides".
   - The nine-group bound exists for the 1,360-byte stack (doc comment at line 831).
   - Settle: the stories say the join counts part e and the coordinator's join unit adds part f. Also `WALK_PARTS` may need more parts after all slices add places.

6. `shared-array-buffer`, set, note. Names unseen units, so the claim is weaker.
   - Four of the six stories read slice 13's buffer and typed-array records. `plan/slice-13`, `15` and `18` sit at `ce8b09cb` with no story committed, so I could not check any file collision with them.
   - "Built at once": `host-job-tokens-and-run-job` and `shared-array-buffer` share no file. Job writes `hooks.rs`, `job.rs`, `host/mod.rs` and `compile_fail.rs`. SAB writes none of these, and `main.rs` only through the generated line. The pair is safe.
   - `shared-array-buffer` cannot compile its IsSharedArrayBuffer sites until slice 13 is on its base. No `depends_on` edge exists, and the story says the coordinator adds it later.
   - Until then `aep plan artifact waves` puts it beside the job story as a wave-1 item, and its implementor would build against records that do not exist.
   - Settle: record the edge from `shared-array-buffer` to slice 13's story that closes typed arrays. Until that exists, leave the story out of any concurrent set.

7. Set, note. Shared anchors with slice 16, all mechanical ("keep both"):
   - `builtin_function.rs`, `intrinsics.rs` and `global_object.rs`. SAB anchors after `BigInt`, `BigIntPrototype` and `("BigInt", ...)`, exactly where slice 16's registry story anchors.
   - Both stories add a fault-list line after `BuiltinId::BigInt(_)` in each part.
   - `agent.rs`. The wait story's field after `microtasks` and its line after `super::jobs::trace_roots(agent, mark);` meet slice 16's `kept_alive` field and root site. Slice 16 itself calls the hunks "far apart".
   - `crates/test262/src/host.rs` and `tests/run.rs`. Slice 16's weak-ref story writes `$262.gc` there, while the wait story edits lines 99 and 293 to 299 and `judge_async`. Different hunks.
   - `run.rs`. Slice 17 edits line 79 (`frame_depth`), the wait story line 806. Different hunks.
   - `builtins/mod.rs` and `tests/main.rs`. Single `mod` lines, mechanical.
   - Slice 14's close and slice 16's close (and those of 13, 15, 18) each write `conformance/test262/expected.*` and section 12. The close story already names the missing edge.

8. `host-job-tokens-and-run-job`, note, out of my lane (acceptance). Change and Acceptance have the coordinator write a `conformance/host/surface.txt` line for `run_job` with `task host-surface-snapshot`, and run `host-surface-check`.
   - `AGENTS.md` line 1042 says the snapshot is written after a release. Slice 16's story says the file "is not written".
   - Settle: align the two stories on one rule.

What I checked and found right:
- The order-1 pair shares no file (point 6). The seam files `rmw.rs` and `wait.rs` are each written by one story, and neither order-3 story writes `BuiltinId`, `run_builtin`, `intrinsics.rs` or `global_object.rs`.
- The count sums are right. Counted with `LC_ALL=C`: 218, 45, 106, 109 and 1 sum to 479. The wait part is 2,097 + 4,877 − 1,673 shared + 109 = 5,410. The three realm parts are 577, 404 and 465. `lists.sh` prints `slice 479 lists 479 incoming 0`.

Surfaces: cited 5 of 6 stories (the close lists its files; file-level surfaces are cited, new files inferred). None unplaceable. Reader/producer reads traced: 7 (the slice 13 records, `rmw.rs`/`wait.rs` seams, `Job` and `run_job`, `time_out_waiter`, the SAB flag). `depends_on` edges record 5 of them, and the slice 13 edge is missing.

Open questions I have a view on:
- D7, who owns `Job`: take A, but only with the shape of point 1. Otherwise B, an edge after slice 16's story.
- D1, D2, D3, D5 and D6 are not parallel-safety questions. D4: A touches only `crates/test262/src/host.rs` and `run.rs`, so it is safe.


## The read of the revision

Read by the coordinating session on 2026-11-29, on the revision of the plan branch. Verdict:
the seven stories are taken as revised. The story of the jobs is cut when
`story:finalization-registry-and-cleanup-jobs` of slice 16 is on the wave branch; the four
stories with cases are cut when slice 13 is delivered; the story of the ESS target and the
close follow them.

- The blocking findings are settled in the story text. The story of the jobs is written
  on the record of slice 16 (`Job { agent, realm, work }`): it adds the variants `Generic`
  and `Timeout` to the private work enum with their arms, no field and no second
  definition, names slice 16's test for HOST-154 and writes five tests of its own, named
  one by one. The first line of the close's acceptance carries `112 7`, and the runs of
  the 479 run cases read 954 in both places. Each of the four stories with cases opens
  its acceptance with the condition that no run of slice 13 fails in the base run, and
  the way out for a case that ends outside the story holds only for a failure that names
  no part of slice 13. The story of the object declares the two seam modules visible in
  the crate with the stub the wait story calls.
- Decided by the coordinating session: decisions 1, 3, 4 and 5 of the decomposition on
  option A; `SharedArrayBuffer` calls the function slice 13 builds for `ArrayBuffer` and
  cites HOST-11, the refusal of `grow` stays the story's own; the ESS target is a
  seventh story, cut out of the close along the line three critics named, and the close
  depends on it; the story of the jobs waits for slice 16's story. In
  `atomics-read-modify-write` the old value is made before the write and one test holds
  it.
- The seventh story was not read by a second panel: its text is the part of the close
  the panel read, with the lines of the task file named as the acceptance critic asked.
  The coordinating session read it. One reference in it (the tests "from line 2461 on"
  of the target) is carried from the first draft unchecked; the unit reads the file.
- Checked on the revision: `aep plan artifact validate` prints `valid`; `lists.sh` over
  the base run prints `slice 479 lists 479 incoming 0`.
- Edges the coordinating session records on the wave branch: the story of the jobs on
  `story:finalization-registry-and-cleanup-jobs` with this commit; the four stories with
  cases on the close of slice 13 when the plan of slice 13 is on the branch.
- For the join: the two generated fixtures are regenerated at each merge; the groups of
  each part of `run_builtin` are counted again.
