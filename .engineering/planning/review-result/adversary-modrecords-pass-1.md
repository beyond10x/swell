---
format: aep.planning-md/3
id: review-result:adversary-modrecords-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit modrecords: red, 11 cases, 4 failing, 8 findings, 5 mutants the tests miss'
relations:
- reviews: story:module-records-loading-and-module-runs
revision: 1
---
Adversary pass 1 on the unit modrecords of wave big-3, on impl/modrecords at 2e22036d (the unit's work and the counts of the fixture tree), 2026-11-28.
The adversary's own report follows as it was given.

I tried to break `modrecords` and it does not hold: four of my cases fail on the unit's head in both collection modes, and five of the eight mutants I planted get past the unit's own tests.

```
unit: modrecords
verdict: red
cases: executed 13→24, red 4
origin: introduced 8, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave3/modrecords/adversary-1 (logs, saved copies, mutant scripts)
needs-coordinator: yes
```

Head `2e22036d`, base `2833261f`. I read `module/loading.rs` and `module/mod.rs` in full, plus the library diffs of agent, hooks, jobs, `host/mod.rs`, heap, script, interp, object, env and `dynamic_code`: about 1,490 added non-comment lines. Outside `#[cfg(test)]` I found no `unwrap`, `expect`, panic, unchecked index or `unsafe`.

## Findings

1. **A step budget can leave modules `Unlinked` with the promise still `Pending`.** `module_loaded` (`loading.rs:397-403`) changes the statuses before `settle` (`loading.rs:405`). The resolve call charges its own step (`builtin_function.rs:731`), so the budget can run out after the statuses have changed. Measured at `modules.rs:723`: "load, 4 steps", left `Unlinked`, right `New`. Any load or finish whose budget ends on that call reaches it. This breaks the module doc's "Termination" claim and HOST-76's intent. Introduced.
2. **A finish made inside a host function at the re-entry bound faults the agent.** The resolve call throws `RangeError` at the `reentry_depth` bound (`builtin_function.rs:733`), and `settle` (`loading.rs:416`) turns that throw into a fault. Measured at `modules.rs:829`: "reentry_depth 1: call Ok(Err(Terminated(EngineFault)))", state `Faulted`. Any host function that calls `cx.finish_loading_imported_module` at the innermost allowed level reaches it. Introduced.
3. **HOST-39 breaks with `reentry_depth` 0.** `load_requested_modules` answers `Throw` because `new_intrinsic_promise_capability()?` (`loading.rs:133`) passes the executor's `RangeError` through. Measured at `modules.rs:852`: `"import './a.js';" answered Throw(Root {…})`. The limit 0 is allowed (HOST-15 runs it). Introduced.
4. **At the nesting bound the hook calls come in a different order.** When `may_nest` is false (`loading.rs:233-234`), a finish leaves its visit on the stack, and a second finish in the same hook goes above it, so it is walked first. Measured at `modules.rs:918`: `[a, b, y, x]` against `[a, b, x, y]`. This breaks the doc's "no hook call moves". It is reached when walks nest to `reentry_depth`, or when a hook at the bound finishes more than one request. Introduced.
5. **Mutants M1, M2 and M3 survive all 13 unit tests.** They drop, in turn, the step for reading a request (`loading.rs:464`), the step for a visit (`:285`) and the steps for the change to `Unlinked` (`:391`). The unit's 300/100,000 test (`modules.rs:639`) cannot tell 3 steps per module from 2. My slope case `modules.rs:1070` kills all three. Introduced.
6. **Mutants M4 and M8 survive all 24 cases.** They drop the charge for the graph's record (`loading.rs:135`) and for the [[LoadedModules]] list (`mod.rs:307`). No test goes red for either charge, which the rules require. Introduced.
7. **Mutant M7 survives the unit's tests.** It drops the early return for a graph a termination ended (`loading.rs:202`). Without it, a later finish writes the module into the referrer's [[LoadedModules]], and `host_76` stays green. My case `modules.rs:1116` kills it (left `./c.js`, right `./b.js`). Introduced.
8. **Mutant M6 survives the unit's tests.** It drops the record's mark of its realm (`mod.rs:186`). My case `modules.rs:1000` kills it. Introduced.

For the record: M5 (drop the mark of [[LoadedModules]]) is caught only in collect mode, by `a_cycle_of_modules_loads_each_once`, and the gate runs that mode. The `LoadRequest`'s root of its referrer cannot be told apart by any test, because the graph's root module keeps every referrer alive through [[LoadedModules]]. `scoped_modules.push` has no charge, the same as `scoped_scripts`.

## Cases added
All are uncommitted in `crates/swell/tests/modules.rs`; `git status --short` shows only that file.
- Red: `adversary_a_step_budget_that_ends_loading_leaves_every_module_new` (704), `adversary_a_finish_in_a_host_function_at_the_reentry_bound_does_not_fault` (806), `adversary_load_requested_modules_with_reentry_depth_0_never_throws` (844), `adversary_finishes_at_the_nesting_bound_keep_the_order_of_the_hook_calls` (890).
- Green: `adversary_a_second_load_after_a_rejected_one_asks_again_and_loads`, `adversary_a_diamond_with_a_cycle_and_a_self_import_loads_each_module_once`, `adversary_a_module_keeps_its_realm_and_drops_its_host_defined_with_it`, `adversary_the_walk_spends_three_steps_per_module_of_a_chain`, `adversary_ten_thousand_requests_under_a_small_budget_end_in_memory_budget`, `adversary_a_finish_of_an_ended_graph_leaves_loaded_modules_as_they_were`, `adversary_a_chain_of_a_thousand_modules_loads_on_the_promised_stack`. The stack case is on `stack_with_room`, and 1,000 modules load within the promised stack.
- Times: none over 1 s. The longest is `the_walk_spends_three_steps…` at 0.315 s default and 0.354 s collect. My 11 cases sum to 1.02 s default and 1.21 s collect.

## Commands
- `SLOT_TIMEOUT=30m cargo nextest run --locked -p swell --test main --no-fail-fast -E 'test(/^modules::/)'`: `24 tests run: 20 passed, 4 failed, 1808 skipped`.
- The same with `--features collect-every-safe-point`: `24 tests run: 20 passed, 4 failed, 1780 skipped`.
- Mutants, one pool job each with `adversary-1/mutant.sh`, restored after each run:

| Mutant | What it drops | Result |
|---|---|---|
| M1 | step per request read | `18 passed, 5 failed`, extra red only my slope case |
| M2 | step per visit | `18 passed, 5 failed`, extra red only my slope case |
| M3 | steps of the change to `Unlinked` | `18 passed, 5 failed`, extra red only my slope case |
| M4 | charge of the graph's record | `19 passed, 4 failed` (no new red) |
| M5 | mark of [[LoadedModules]] | default `20 passed, 4 failed` (none); collect `19 passed, 5 failed` (`a_cycle…` red) |
| M6 | mark of the realm | `19 passed, 5 failed`, extra red my realm case |
| M7 | early return for an ended graph | `19 passed, 4 failed` at 23 cases; `19 passed, 5 failed` once my case was added |
| M8 | charge of [[LoadedModules]] | `20 passed, 4 failed` (no new red) |

- `cargo fmt --all --check`: exit 0, after `rustfmt` of my cases only.

## Not attacked
- **Point 5:** no `--lib` build, so I have no size assertions of my own and the unit's numbers stay unchecked. I did not walk the hunks of the ScriptOrModule change one by one.
- **Point 7:** no runner cases, no fixture tree of my own, and no hand check of 10 test262 cases. I only read `resolve` and `run_module` and found no false-pass path.
- **Point 8:**
  - No mutants of `misuse::`, `faults::`, the library test or the 2 runner tests.
  - None of the acceptance commands: clippy, `host-requirements-check`, `host-surface-check`, `test-main.sh check`, the doc test.
  - No timing of the `fuzz::host_3_` parts.
- **Inside points 1, 2, 4 and 6, also not done:**
  - the memory-budget form of finding 1 (the 16-byte argument charge in the resolve call);
  - mutants of the mark of [[HostDefined]] and of `scoped_modules`;
  - the case of a request whose agent was dropped (read only);
  - a `parse_module` or finish from inside a job or another hook;
  - HOST-58 for a request of a deeper module.

```findings
- file: crates/swell/src/module/loading.rs
  line: 405
  category: boundary
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: The resolve call of a finished graph charges a step after the visited modules became Unlinked, so a step budget ending there leaves Unlinked modules with a Pending promise (modules.rs 704, 4 steps).
- file: crates/swell/src/module/loading.rs
  line: 416
  category: contract-drift
  severity: blocker
  verdict: CONFIRMED
  origin: introduced
  message: A finish made in a host function at the reentry_depth bound gets the RangeError of the resolve call, which settle turns into Terminated(EngineFault) and a Faulted agent (modules.rs 806).
- file: crates/swell/src/module/loading.rs
  line: 133
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: With reentry_depth 0 load_requested_modules answers Throw from the promise capability's executor call, against HOST-39 (modules.rs 844).
- file: crates/swell/src/module/loading.rs
  line: 234
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: At the nesting bound two finishes in one hook leave their visits in LIFO order, so the hook calls come as a b y x instead of the draft's a b x y (modules.rs 890).
- file: crates/swell/tests/modules.rs
  line: 639
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: Dropping any one of the three step charges of the walk (loading.rs 285, 391, 464) leaves all 13 unit tests green; only the adversary slope case at modules.rs 1070 fails.
- file: crates/swell/src/module/loading.rs
  line: 135
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: Removing the charge of the graph record (loading.rs 135) or of the LoadedModules list (mod.rs 307) leaves every test green, against the rule that each promised charge has a red test.
- file: crates/swell/src/module/loading.rs
  line: 202
  category: mutant
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: Without the early return for a terminated graph a later finish records its module in LoadedModules and host_76 stays green; the adversary case at modules.rs 1116 catches it.
- file: crates/swell/src/module/mod.rs
  line: 186
  category: mutant
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: Dropping the module record's mark of its realm leaves all 13 unit tests green; the adversary case at modules.rs 1000 catches it.
```
