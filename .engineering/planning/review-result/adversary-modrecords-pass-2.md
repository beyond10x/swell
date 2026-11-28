---
format: aep.planning-md/3
id: review-result:adversary-modrecords-pass-2
kind: review-result
status: active
title: 'Adversary pass 2 on the unit modrecords: red, 8 cases, 1 failing, 6 findings, one a blocker'
relations:
- reviews: story:module-records-loading-and-module-runs
revision: 1
---
Adversary pass 2 on the unit modrecords of wave big-3, on impl/modrecords at 9522c871 (correction 1 and what pass 1 left), 2026-11-28.
The adversary's own report follows as it was given.

Pass 2 of `modrecords` is red: one new blocker. A host that settles its queued load requests from inside a hook gets different hook calls, and a different final graph state, at `reentry_depth` 0 than at 64. All 8 pass-1 findings are closed.

```
unit: modrecords (correction 1, head 9522c871)
verdict: red, 1 blocker (ruling 2, the order at the nesting bound)
cases: 8 added (6 in modules.rs, 1 lib, 1 runner and its fixture tree), 1 red
origin: the blocker and 3 notes introduced; 1 INFEASIBLE (N2)
wrote outside the worktree: .../wave3/modrecords/adversary-2/ (only scripts, logs and copies of files at the head)
needs-coordinator: yes (the blocker's fix is a design choice)
```

## Findings

1. **Blocker: the order at the nesting bound.** Origin: introduced (`crates/swell/src/module/loading.rs:299-312`, `may_nest` and `leave_continuation`).
   - Case: `modules.rs:1837`, `adversary2_a_host_that_drains_its_requests_in_a_hook_sees_one_order_at_every_depth`. The host keeps every request. When it is handed `./b.js` it settles everything it kept, oldest first.
   - At depth 64: hook calls `[a, b, x, y, z]`, graph ends "Fulfilled(Undefined) Unlinked".
   - At depth 0 (and 1): calls `[a, b, x, y]`, graph stays "Pending New", in both build modes.
   - Cause: at the bound, a finish's continuation runs only after the hook returns. HOST-59 says it runs before, and ruling 2 asks for one order for any number of finishes in one hook call. The deferral itself causes this, so the coordinator has to choose the fix.

2. **Note: MR1 survives the unit's parse-negative test.** Origin: introduced (`crates/test262/tests/run.rs:858`).
   - The mutant runs module cases as scripts. `a_module_case_with_a_parse_negative_passes_on_its_parse` still passes, because its fixture (a duplicate export) is a SyntaxError as a script too.
   - `run::a_fixture_is_loaded_and_is_no_case` and my runner case do kill it.

3. **Note: no unit test holds the escape check.** Origin: introduced (`crates/test262/src/host.rs:152`).
   - MR2 drops the check in `resolve`. Only my case `run.rs:919` (`escape.js`, `../outside_FIXTURE.js`) catches it.

4. **Note: `fuzz::host_3_part_7` crossed the 1.5 s bound once.** Origin: introduced.
   - Default build, run alone: 1.644 s in 1 of 3 runs; the other two runs stayed within 0.691–1.439 s. Collect mode: 0.071–0.532 s.

5. **Note: N2 is probably an equivalent mutant (INFEASIBLE).** Origin: introduced (`loading.rs:304`).
   - Dropping `load_left.is_empty()` from `may_nest` turns no test red except the drain case, which is red anyway. A later finish in the same hook stays at the same depth.

6. **Note: `Capability` holds only the promise.** Origin: introduced (`loading.rs`, ruling 1(e)).
   - `story:dynamic-import` must do the promise-resolve steps itself, because a namespace object can export `then`. Calling `fulfill_promise` directly would be wrong there.

## Pass-1 findings

1. Order test at depths: closed (the unit's order test covers depths 0, 1, 2 and 64).
2. Step-budget end state: closed (the case is green).
3. Ended graph's finish: closed (the case is green).
4. Realm / host-defined lifetime: closed (the case is green).
5. M1 (walk step): closed. It fails `a_step_budget_ends_a_graph_before_its_end_or_after_it` and `the_walk_spends_three_steps_per_module_of_a_chain`.
6. M2 / M3 (visit step / Unlinked steps): closed. They fail those two tests and `a_step_budget_that_ends_loading_leaves_every_module_new`.
7. M4 / M8 (graph bytes / loaded-modules bytes): closed. They fail the lib tests `a_graph_is_charged_its_record_and_its_visited_list` and `a_module_record_is_charged_its_loaded_modules`.
8. M5 / M6 / M7 (marks / terminated check): closed.
   - M5 (collect build) fails `a_cycle_of_modules_loads_each_once` and the order test.
   - M6 fails `a_module_keeps_its_realm_and_drops_its_host_defined_with_it`.
   - M7 fails `a_finish_of_an_ended_graph_leaves_loaded_modules_as_they_were`.

Point 1: all 11 pass-1 cases were taken over with `adversary_` dropped. The assertions are as I wrote them; the step counts are unchanged, which is right because each module still costs 3 steps.

## Rulings 1 and 3: what holds

- **(a)** The graph's promise has the module realm's `Promise.prototype`. `instanceof Promise` is true there and false in the first realm. `then` works before and after the end. The rejection tracker sees Reject once, then Handle.
- **(b)** A graph cannot settle twice (INFEASIBLE). Every settle is behind an `is_loading` check that clears the flag first; there are no resolving functions and no host API that settles.
- **(c)** Both sweeps assert "one of two states". Plant P1 fails 2 sweep tests; plant P2 fails 3.
- **(d)** The memory sweep moves in 16-byte steps.
- **Mutants of the correction's code:**
  - N1 (`take_left` order reversed) fails 5 order tests.
  - N3 (`ObjectPrototype` instead of `PromisePrototype`) fails my realm case and both sweeps.
  - Every planted mutant was put back.

## Cases added (uncommitted)

**`crates/swell/tests/modules.rs`:**
- 1837 the drain case (red);
- 1871 `adversary2_graphs_the_order_test_does_not_hold_keep_one_order_at_every_depth` (two graphs in one hook, a deeper request with its own request last, a throw between two finishes);
- 1972 `adversary2_the_graph_promise_is_a_promise_of_the_module_realm`;
- 2036 `adversary2_an_unsupported_attribute_below_the_first_module_rejects_after_the_requests_before_it` (calls `[a, x]`, Rejected(SyntaxError), New);
- 2059 `adversary2_a_request_outlives_its_agent` (no panic; `ForeignHandle` on another agent);
- 2113 `adversary2_finishes_inside_another_hook_and_inside_a_job_load_their_graphs` (finish from the rejection tracker and from a microtask; both graphs fulfilled; agent stays Alive).

**`crates/swell/src/module/mod.rs:478`:** `adversary2_the_changed_types_have_the_sizes_the_unit_reports`. It confirms `[224, 96, 32, 168, 208, 160, 12, 12, 112, 12, 16, 168, 168]`, for `Frame`, `EcmascriptFunction`, `SlotNames`, `EnvironmentRecord`, `ObjectRecord`, `jobs::Entry<NoHooks>`, `ScriptOrModule`, `Option<ScriptOrModule>`, `ModuleRecord`, `Handle`, `Option<Handle>`, `FinishError`, `Result<Outcome<()>, FinishError>`.

**`crates/test262/tests/run.rs:919`:** `adversary2_the_module_cases_of_the_runner`, with the 15 cases of `crates/test262/tests/fixtures/adversary2-modules/`. It kills MR1 and MR2.

## Commands

| Command | Result |
|---|---|
| Acceptance filters (modules, misuse, `fuzz::host_3_`, collect, scripts, budgets), 1 thread, default build | `97 tests run: 96 passed, 1 failed` (the drain case) |
| Same, collect build | `97 tests run: 96 passed, 1 failed` (the drain case) |
| `cargo nextest run -p swell --lib`, default / collect | 295 passed / 291 passed |
| `cargo nextest run -p swell-test262 --test main` | `67 tests run: 67 passed` (my runner case 0.242 s) |
| `slot --timeout 30m task clippy` | exit 0, 0 warnings |
| `cargo fmt --all --check` | exit 0 |
| `host-requirements-check` | exit 0, `224 requirement(s), 224 line(s): 187 test, 37 pending, 0 omitted`; 20 lines pending slice 11 |
| `sh taskfiles/test-main.sh check` | exit 0 |
| Doc test `host_62` | 1 passed |
| MH | fails `misuse::host_153` |
| MF | fails both `faults::` tests |
| ML | fails `both_kinds_of_script_or_module_are_traced` |
| MR1 | fails `run::a_fixture_is_loaded_and_is_no_case` and my runner case; the unit's parse-negative test survives |
| MR2 | fails only my runner case |
| N2 | fails only the drain case |

**Test times** (wall time of one-thread nextest runs on the node, not CPU seconds):
- `modules::` sums to about 2.35 s default and 3.86 s collect.
- The slowest is the memory sweep: 0.342 s default, 0.857 s collect.
- No test comes near 60 s.

## Not attacked

- The 10 test262 cases checked by hand (point 6).
- A build of the base for the sizes and the fuzz times. That frame size did not change rests on reasoning: `Handle` and `ScriptOrModule` are both 12 bytes.
- A fresh hunk-by-hunk review of the base diff (pass 1's review only).
- Re-planting the correction's own mutants R5a, R5b, M9–M14 (the unit's reports taken as they are).
- A part run and `test-stack-profiles`.
- The unit's own finding about the uncharged room of `scoped_scripts` / `scoped_modules` is left to the coordinator.

```findings
- file: crates/swell/src/module/loading.rs
  line: 312
  category: contract-drift
  severity: blocker
  verdict: CONFIRMED
  origin: introduced
  message: 'A host that settles its kept requests inside a hook sees calls [a, b, x, y] and a graph left Pending New at reentry_depth 0 and 1, but [a, b, x, y, z] and Fulfilled Unlinked at 64; the continuation deferred at the bound runs after the hook returns (HOST-59, ruling 2). Case modules.rs adversary2_a_host_that_drains_its_requests_in_a_hook_sees_one_order_at_every_depth.'
- file: crates/test262/tests/run.rs
  line: 858
  category: mutant
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: MR1 (module cases run as scripts) survives a_module_case_with_a_parse_negative_passes_on_its_parse because its fixture is a SyntaxError as a script too; use an error of the module grammar only, such as var await.
- file: crates/test262/src/host.rs
  line: 152
  category: mutant
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: MR2 (the escape check of resolve dropped) is killed by no unit test, only by the adversary case run.rs adversary2_the_module_cases_of_the_runner.
- file: crates/swell/tests/fuzz.rs
  line: 1
  category: boundary
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: fuzz host_3_part_7 ran 1.644 s alone in the default build in 1 of 3 runs, over the 1.5 s bound; the other runs stayed within 0.691 to 1.439 s.
- file: crates/swell/src/module/loading.rs
  line: 304
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: N2 (the load_left.is_empty check of may_nest dropped) turns only the already red drain case red; a later finish in the same hook stays at the same depth, so the mutant is probably equivalent.
- file: crates/swell/src/module/loading.rs
  line: 177
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Capability holds only the promise; story dynamic-import must do the promise-resolve-function steps itself, since a namespace object may export then, and must not call fulfill_promise directly.
```
