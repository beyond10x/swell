---
format: aep.planning-md/3
id: review-result:adversary-dynimport-pass-2
kind: review-result
status: active
title: 'Adversary pass 2 on the unit dynimport: no failing case among 9, 4 findings, 2 mutants the unit''s tests miss'
relations:
- reviews: story:dynamic-import
revision: 1
---
Adversary pass 2 on the unit dynimport of wave big-3, on impl/dynimport at d3fea74b (correction 1 and what pass 1 left), 2026-11-29.
The adversary's own report follows as it was given.

unit: dynimport (story dynamic-import), pass 2, head d3fea74b
verdict: NEEDS-CHANGE (the code is correct; two of the unit's own changes survive every one of the unit's tests, my new cases kill them, and the unit's report says something about ScriptRecord that is not true)
cases: executed 2038→2047 default, 2010→2019 collect (dynamic_import 29→38); red 0
origin: introduced 3 / pre-existing 1 / undecided 0
wrote-outside-worktree: work files only, in `.../wave3/dynimport/adversary-2`
needs-coordinator: whether the unit takes over the 9 `adversary2_` cases (N2 and N3 depend on them)

```
 crates/swell/tests/dynamic_import.rs | 373 +++++++++++++++++++++++++++++++++++
 1 file changed, 373 insertions(+)
```

## Findings

- **N1, ScriptRecord grew (note, introduced)**, `crates/swell/src/script.rs:147`.
  - Measured with a probe test, then reverted: `size_of::<ScriptRecord>()` is 80 bytes. The old fields add up to 16+8+24+24 = 72 bytes, so the new `loaded: Option<Box<LoadedList>>` (8 bytes) found no padding to sit in.
  - report-c1 says "ScriptRecord keeps its size". That is false; the record grew from 72 to 80 bytes. Only `ModuleRecord` is back at 296 (the boxed-slice change).
  - What reaches it: every script slot is charged 8 more bytes. HOST-189/190 still pass: `termination.rs` is unchanged since 11b6b0bc (empty diff) and its 3 KiB room has margin. `test-realm-sizes` is 0 red.
- **N2, a module's dynamic list is never shown to be traced (warning, introduced)**, `crates/swell/src/module/mod.rs:191`.
  - Mutant: `trace_loaded_list(self.dynamic_loaded…)` reports nothing. All 38 dynamic_import tests pass in both modes, the unit's 29 included.
  - `adversary2_an_entry_is_kept_while_its_script_or_module_lives` kills it: a module's second `import()` after a collection throws.
- **N3, a host microtask that keeps the outer job is never caught (warning, introduced)**, `crates/swell/src/host/jobs.rs:363`.
  - Mutant: `enter_job(None)` replaced by keeping the current `running_job`. `the_active_script_of_a_job_is_the_one_active_at_its_enqueue` passes, because its microtask runs at a top-level checkpoint where nothing tells the two apart.
  - `adversary2_a_job_queued_by_a_host_microtask_has_no_script` kills it with the `drain()` variant: the walk reads the frames of the script below the checkpoint.
- **N4, a queued job's component untraced is caught only in collect mode (note, pre-existing code)**, `crates/swell/src/host/jobs.rs:148`.
  - The trace line already existed at 11b6b0bc; this unit is the first to read it.
  - Collect mode: 3 of the unit's tests fail under this mutant. Default mode: 0 of theirs fail; `adversary2_a_script_held_only_by_its_queued_job_outlives_a_collection` fails.

## Item 1: my pass-1 cases as the unit took them over

- No assertion was weakened. The only change of shape is the third import in `imports_of_a_module_from_itself_and_of_one_that_threw`, which now comes from `again()` of the first script.
- That change is right by the pinned draft, `#sec-HostLoadImportedModule`: the same result is required only for "the first referrer is the same as the second referrer". The assertion still holds for one referrer.
- My six mutants, run once each on d3fea74b:

| Mutant | What I planted | Mode | Fails |
|---|---|---|---|
| M9 | script entries go to the realm list | default | `a_module_that_holds_a_function…`, `one_specifier_from_scripts…` |
| M13 | options read before ToString | default | `proxies_as_options…` |
| M15 | `trace_loaded` reports nothing | collect | 4 tests: `a_collection_between…`, `a_step_budget_ended…`, `the_memory_budget…`, `imports_of_a_module_from_itself…` |
| M16 | the `Slots::DynamicImport` module is not traced | collect | `an_import_finished_under_a_walk…`, `a_referrer_held_only…` |
| M17 | `Compiled::active` is not traced | collect | `the_script_eval_code_keeps_as_active…` |
| M18 | no step per frame passed | default | `the_active_walk_spends_a_step…` |

Each matches what the unit says.

## Items 3 and 4: rulings 1 and 2

**Ruling 1 (job component):** all green. Covered:
- jobs queued by a module, by eval code in a script and in a module, by an async function after `await` (gives the function's own script), by a thenable and by `finally`;
- a job queued by a host microtask, in its own checkpoint and under `drain()` (gives the realm);
- a checkpoint ended by the step budget: the job left over keeps the script that queued it, and a script run in between gets itself as referrer;
- traced while running: the mutant that drops the running job's trace fails 2 of the unit's tests in collect mode.

Not reachable on this head: `host_call_job_callback` by a host other than the default one; FinalizationRegistry and generic jobs (`Job` cannot be run before slice 16).

**Ruling 2 (lists per record):** all green.
- A script and a module held only by their pending request survive a collection, and finish from inside a later hook and from a `Cx`.
- An entry is kept while its script or module lives.
- Cycles are freed: a module that imports itself, and two scripts each holding the module that holds the other's function. 8 rounds end on the bytes of round 2.
- A realm that is dropped gives its bytes back.
- A script's search reads only its own list: same steps with or without 40 entries made by another script.
- Mutant "entry charge forgotten": fails 2 of the unit's tests and 2 of mine.
- What a collection spends per entry: one report of the entry's module. No safe point lies inside `place_in` while a list is taken out of its record.
- The static `loaded` boxed slice is made from `exact(n)` with the same `vec_bytes` charge as before.
- Slot reuse is already covered by `one_specifier_from_scripts_is_kept_per_script`.

## Item 5: runner clock

- `RunnerHost::default()` is made per run, so `clock` starts at 0 for each run. The hook ignores the global, so `$262.createRealm()` realms and fixture modules read the same count.
- The test is `run::the_clock_moves_a_millisecond_at_every_read`.
- The 2 runs the unit names, `dynamic-import/await-import-evaluation.js` non-strict and strict: Failed in base, Passed in the result.

## Cases added (all in `crates/swell/tests/dynamic_import.rs`)

| Line | Case |
|---|---|
| 1978 | `adversary2_jobs_of_modules_eval_code_async_functions_thenables_and_finally` |
| 2023 | `adversary2_a_job_queued_by_a_host_microtask_has_no_script` |
| 2062 | `adversary2_a_script_held_only_by_its_queued_job_outlives_a_collection` |
| 2095 | `adversary2_a_checkpoint_ended_by_the_step_budget_keeps_the_component_of_the_jobs_left` |
| 2143 | `adversary2_a_referrer_collected_while_pending_is_finished_from_a_hook_and_a_cx` |
| 2185 | `adversary2_an_entry_is_kept_while_its_script_or_module_lives` |
| 2239 | `adversary2_cycles_through_loaded_modules_are_freed` |
| 2284 | `adversary2_the_search_of_a_script_reads_its_own_list_only` |
| 2304 | `adversary2_a_realm_dropped_gives_back_its_entries` |

- CPU seconds, lowest of 3 readings: default at most 0.05, collect at most 0.04.
- The unit's two sweeps read 0.53 (step) and 0.09 (memory) in default mode, 0.04 and 0.00 in collect mode.

## Commands and results (head plus my cases)

| Command | Result |
|---|---|
| swell `--test main` | 2047 passed, exit 0 |
| swell `--test main --features collect-every-safe-point` | 2019 passed, 43.7 s, exit 0 |
| swell `--lib`, default / collect | 307 / 303 passed, exit 0 |
| swell-syntax `--test main` | 133 passed |
| swell-compiler `--test main` | 38 passed |
| swell-test262 `--test main` | 77 passed |
| `slot --timeout 30m task test-realm-sizes` | `realm-sizes: 0 run(s) red`, exit 0 |
| `task clippy` | exit 0 |
| `cargo fmt --all -- --check` | exit 0 |
| `sh taskfiles/test-main.sh check` | `9 crate(s) … as generated`, exit 0 |
| `host-requirements-check` | `225 requirement(s) … 207 test, 18 pending`, exit 0 |
| story part run (one pool job) | `test262-slice 11 496 906 0 0 496 496 0 0`, `test262-time 11 906 1121`, exit 0 |
| `check.sh` | `passed 794 bound 794 B 311 F 483 R 0`, exit 0 |

- `grep -c adversary` at HEAD: 0 and 0. With my cases: 17 and 0.
- `git diff --name-only 11b6b0bc..HEAD`: 51 files, all under `crates/` except `conformance/host/requirements.txt`.
- `termination.rs` diff since 11b6b0bc: empty.
- No `unsafe` and no new `static` in the diff; no Cargo manifest or lock change.
- The unit's `.out/test262-result`, `test262-part` and `part.cases.txt` were backed up before the part run and put back after.
- Every planted mutant and probe was reversed; sha256 of the 7 library files matches the originals. `git status --short` shows only `M crates/swell/tests/dynamic_import.rs`.

## Not attacked

- JSON or `type` mismatch through the runner host.
- Sorting several attributes: the test host supports only `type`.
- A finish from another agent.
- Runner cases in nested directories.
- Credits when the agent is dropped: nothing to observe after the drop.
- I did not run the R1 mutant against the unit's tests, only against mine (3 of mine fail).

## Pass-1 findings

- F1, job referrer (`dynamic.rs:210`): closed.
- F2, dead entries pile up (`dynamic.rs:535`): closed.
- F3, M9: closed.
- F4, M13: closed.
- F5, M15: closed.
- F6, M17: closed.
- F7, M16: closed.
- F8, M18: closed.
- F9, runner clock: closed (runner test, the part run, and the 2 runs that now pass).

```findings
- file: crates/swell/src/script.rs
  line: 147
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'ScriptRecord grew from 72 to 80 bytes with the new loaded field (measured size_of 80; old fields sum to 72), so the claim in report-c1 that it keeps its size is false, though HOST-189/190 and test-realm-sizes stay green.'
- file: crates/swell/src/module/mod.rs
  line: 191
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: The mutant that stops tracing a module's dynamic_loaded list survives all 29 of the unit's dynamic_import tests in both modes and is killed only by adversary2_an_entry_is_kept_while_its_script_or_module_lives.
- file: crates/swell/src/host/jobs.rs
  line: 363
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: A host microtask that keeps the outer running_job instead of entering a job with no script survives the unit's tests and is killed only by the drain() variant in adversary2_a_job_queued_by_a_host_microtask_has_no_script.
- file: crates/swell/src/host/jobs.rs
  line: 148
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: Not tracing a queued job's component is caught only in collect mode by the unit's tests (3 fail); in default mode only adversary2_a_script_held_only_by_its_queued_job_outlives_a_collection fails.
```
