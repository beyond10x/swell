---
format: aep.planning-md/3
id: review-result:adversary-dynimport-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit dynimport: red, 14 cases, 2 failing, 9 findings, 6 mutants the unit''s tests miss'
relations:
- reviews: story:dynamic-import
revision: 1
---
Adversary pass 1 on the unit dynimport of wave big-3, on impl/dynimport at 6aa74c17 (the unit's work), 2026-11-29.
The adversary's own report follows as it was given.

unit: dynimport (story:dynamic-import), branch impl/dynimport, findings cover commit 6aa74c17 plus my uncommitted cases
verdict: NEEDS-CHANGE
cases: executed 2022→2035 (swell --test main, default mode; collect mode 2007), red 2; swell-syntax --test main 132→133, red 0
origin: introduced 7 / pre-existing 1 / undecided 0
wrote-outside-worktree: 1 directory (the work directory, listed in part 6)
needs-coordinator: yes. Two decisions are the coordinator's: whether to keep the 11 green adversary cases that kill mutants the unit's suite misses, and option B for the runner clock (no regression measured, see F9)

**Result:** two of my cases are red on the unit's code: an `import()` run by a promise job gets the wrong referrer (F1), and entries of collected scripts stay in the realm's list forever (F2). Five more changes to the code leave all 13 of the unit's tests green; only my cases catch them (F3 to F8). The one failing test262 case is caused by the runner's clock, as the unit said. A clock that moves 1 ms per read makes it pass, with no regression (F9).

**Departure from my charter:** the adversary procedure says never to mutate a file under attack. The launching brief told me to plant mutants and a probe in the worktree and put them back, so I did. I planted 18 mutants and 1 probe and reversed each one by hand-editing my own change back out. `sha256sum -c` of the five touched source files reads OK after every revert. I also ran `cargo fmt --all` once; its diff shows only lines I added.

### 1. `git --no-pager diff --stat`
```
 crates/swell/tests/dynamic_import.rs | 897 +++++++++++++++++++++++++++++++++++
 crates/syntax/tests/import_call.rs   |  65 +++
 2 files changed, 962 insertions(+)
```
Both paths are test files, and both changes are insertions only. `git status --short` shows nothing else.

### 2. Cases added (all uncommitted)
In `crates/swell/tests/dynamic_import.rs`. Each was run alone first, in the default mode:
- `adversary_a_promise_job_makes_the_script_that_queued_it_active`: **red** in both modes. Red output at first run:
  `left: [("./j.js", Realm(RealmRef {..})), ("./k.js", Realm(..))]` / `right: [("./j.js", Script(ScriptRef {..})), ("./k.js", Script(..))]` (dynamic_import.rs:1102)
- `adversary_scripts_collected_leave_no_loaded_modules_behind`: **red** in both modes. Red output at first run:
  `steps [15, 16, … 36] bytes [398731, 398743, …, 400647]` / `left: (20, 1904)` / `right: (0, 0)` (dynamic_import.rs:1129)
- Green cases (the unit's code holds):
  - `adversary_one_specifier_from_scripts_is_kept_per_script`
  - `adversary_a_then_export_is_called_once_in_a_job_with_two_functions`
  - `adversary_proxies_as_options_and_with_object_see_the_draft_order`
  - `adversary_imports_of_a_module_from_itself_and_of_one_that_threw`
  - `adversary_a_collection_between_the_hook_and_the_finish_keeps_what_the_import_needs`
  - `adversary_a_step_budget_ended_at_each_point_of_an_import_leaves_it_usable`: stride 1, and 13 in the collect mode
  - `adversary_the_memory_budget_at_each_room_of_an_import_ends_it_cleanly`: stride 127 bytes, and 1,021 in the collect mode
  - `adversary_the_referrer_follows_the_running_code_between_a_script_and_a_module`
  - `adversary_the_script_eval_code_keeps_as_active_outlives_a_collection`
  - `adversary_the_closure_keeps_its_module_when_the_referrer_is_gone`
  - `adversary_the_active_walk_spends_a_step_per_frame_passed`

In `crates/syntax/tests/import_call.rs`: `adversary_import_call_forms_after_the_hold` (green).

Two failures of my own were test bugs, fixed before counting:
- The memory sweep parsed before the dropped `HostBytes` were credited; I added a collection.
- The collect-mode count of the step sweep was too strict.

CPU seconds per test alone, three readings, on the build node:
- The highest is my step sweep: 0.57, 0.80 and 0.66 s in the default mode (lowest 0.57 against 1.125, which is three quarters of 1.5), and 0.03 to 0.04 s in the collect mode.
- Every other test reads 0.00 to 0.13 s.
- The unit's `host_65_…`, `an_import_finished_under_a_walk_…` and `the_search_of_loaded_modules_…` read 0.00 to 0.02 s in both modes.

### 3. Suite runs (after my cases existed)
| Command | Result line |
|---|---|
| `SLOT_TIMEOUT=30m cargo nextest run --locked -p swell --test main` | `2035 tests run: 2033 passed, 2 failed, 3 skipped`, exit 100 (the 2 red cases above) |
| same with `--features collect-every-safe-point` | `2007 tests run: 2005 passed, 2 failed, 3 skipped`, exit 100 (the same 2) |
| `cargo nextest run --locked -p swell-syntax --test main` | `133 tests run: 133 passed`, exit 0. The unit's "148" also counted the lib's tests: its own log lists `parser::…::tests` |
| `slot --timeout 30m task test-realm-sizes` | `realm-sizes: 14 run(s) red`, exit 201. All 14 are my red `adversary_scripts_collected_…`; every unit test is green at sizes 4, 11, 17, 38, 64, 128 and 200 in both modes |
| `slot --timeout 30m task -d . -t taskfiles/host-requirements.yml host-requirements-check` | `225 requirement(s), 225 line(s): 207 test, 18 pending`; `pending by slice: 11:1 …`, exit 0 |
| `slot --timeout 30m task clippy` | exit 0 |
| `cargo fmt --all -- --check` | first exit 1 on my added lines only; after `cargo fmt --all`, exit 0 |
| `slot --timeout 30m task test-stack-profiles` | release and stack-debug: `7 passed, 0 failed` each, exit 0 |
| `sh taskfiles/test-main.sh check` | `9 crate(s) …`, exit 0 |
| clock probe run-part (story, guard-async and 740 clock-reading cases) | `test262-slice 11 496 906 0 0 496 496 0 0`; `test262-time 11 906 1388` (unit's run: 66692) |
| `check.sh` story list over the probe result | `passed 1409 bound 1409 B 926 F 483 R 0`, exit 0 |

Mutants: each one planted alone, the `dynamic_import::` filter run in the default mode, trace mutants in the collect mode.

| Mutant | Unit test that fails | Survives the unit's suite? |
|---|---|---|
| M1 active walk skips the dynamic check | `host_65`, `host_66` | no |
| M2 `finish_mismatch` always false | `two_imports…`, `import_inside_a_module…`, `host_66` | no |
| M3 `load_requested_left` always nests | `an_import_finished_under_a_walk…` | no |
| M4 no check of unsupported keys | `an_unsupported_attribute…` | no |
| M5 plain fulfil in place of `resolve_promise` | `a_namespace_that_exports_then…` | no |
| M6 link throw does not reject | `import_of_a_module_that_throws…` | no |
| M7 no step charge in `place_in` | `the_search_of_loaded_modules…` | no |
| M8 eval referrer from the caller's frame only | `host_65` | no |
| M9 list entry found without its referrer | none | **yes** (my 3 cases fail: EngineFault) |
| M10 fulfilled before the evaluation settled | `import_of_a_module_with_top_level_await…` and 6 more | no |
| M11 evaluation error fulfils | `import_of_a_module_that_throws…`, `…walk…` | no |
| M12 hook called for a request already loaded | none in `dynamic_import`; `modules::` 3 | no (pre-existing tests) |
| M13 options read before ToString | none | **yes** (my proxy case) |
| M14 a rejection thrown | `an_options_object_that_throws…` | no |
| M15 `trace_loaded` reports nothing (collect mode) | none | **yes** (4 of my cases) |
| M16 `Slots::DynamicImport` module not traced (collect mode) | none | **yes** (my closure case) |
| M17 `Compiled::active` not traced (collect mode) | none | **yes** (my eval case: EngineFault) |
| M18 no step per frame passed in the walk | none (the unit names this gap) | **yes** (my walk case: `[30, 250, 21, 241]`, left 0, right 20) |

### 4. Findings (tree: 6aa74c17 plus my uncommitted cases)
- **F1** `crates/swell/src/module/dynamic.rs:210`: when the frame walk ends, `active_script_or_module` answers `None` and never reads the job's ScriptOrModule.
  - Measured: `import()` in `eval` or a `Function` body that a job calls directly gets `Referrer::Realm`. HostEnqueuePromiseJob, the story ("or of the job when no frame runs") and `engine.md` ("the job makes [it] active again") all require the script that queued the job. Assertion at dynamic_import.rs:1102, exit 100.
  - Reached by: plain script code, `Promise.resolve("import('./j.js')").then(eval)`. `host/jobs.rs:28` says import() reads that component; nothing does.
  - Origin: introduced.
  - NEEDS-CHANGE. Fix: at the bottom of the walk, read the running job entry's component.
- **F2** `dynamic.rs:535` and `:563`: entries in the realm's list are never removed.
  - Measured: after 20 scripts that each ran one `import()` and were collected, the next `import()` spends 20 steps more and the heap keeps 1,904 bytes more. A spec script's [[LoadedModules]] goes away with the script. Assertion at dynamic_import.rs:1129.
  - Reached by: any host that evaluates many scripts in one realm (REPL, `evalScript`, event handlers). Each `import()` then costs steps in proportion to all dead entries, so the total grows quadratically.
  - The unit named that modules live as long as the realm. It did not name that the dead entries' bytes and the per-entry search steps keep growing.
  - Origin: introduced. CONFIRMED.
- **F3** `dynamic.rs:537`: M9 survives all 13 unit tests. No unit test runs one specifier from two referrers in one realm. `adversary_one_specifier_from_scripts_is_kept_per_script` kills it. Origin: introduced.
- **F4** `dynamic.rs:229`: M13 survives the unit's suite. Its order test passes options `1`, so `Get(options, "with")` is never ordered against ToString. My proxy case kills it. Origin: introduced.
- **F5** `dynamic.rs:108` (`trace_loaded`): M15 survives the unit's suite in the collect mode; no unit test reads this trace. Origin: introduced.
- **F6** `crates/swell/src/script.rs:170` (trace of `Compiled::active`): M17 survives the unit's suite; with it, `later()` ends in `Terminated(EngineFault)`. Origin: introduced.
- **F7** `crates/swell/src/object/builtin_function.rs:318`: M16 survives the unit's suite. Only my case with the referrer module dropped between the two jobs reaches it. Origin: introduced.
- **F8** `dynamic.rs:188`: M18. This charge is a story promise that no unit test reads; the unit says so itself. My walk case reads it. Origin: introduced.
- **F9** `crates/test262/src/host.rs:306`: the story's `check.sh` exits 1 (`R 1`). The cause is as the unit gave it: the fixture loops until `Date.now()` moves 100 ms, and the runner's clock answers 0 every time.
  - Measured, with a clock that answers 1 ms more at every read, from 0 per run: the case passes in both modes and `test262-time 11` drops from 66692 to 1388.
  - Against the base: 0 regressed and 2 newly passed out of 1,238 clock-reading runs (`built-ins/Date` and the other 19 case files that call `Date.now()`, `new Date()` or `Date()`), all 2,719 runs of the part. The 6 failing `annexB/…/Date/prototype/*/not-a-constructor.js` runs fail on the base too.
  - Origin: pre-existing. NEEDS-CHANGE (coordinator's choice of A or B).

### 5. Attacked, not broken
- EvaluateImportCall order: ToString, `get with`, `ownKeys`, `gopd` and `get` per String key, no trap for Symbol keys, no `get` for non-enumerable keys, a throwing getter rejects. TypeError for unsupported keys confirmed in the pinned draft.
- A namespace `then` export is called once, in a job, with two functions; a throwing `then` rejects.
- Self-import with and without `await` does not fault; repeated imports of a module whose evaluation threw give the same error object; a link failure twice gives SyntaxError both times; a missing dependency rejects.
- Slot reuse after collection; a ModuleMismatch request handed back and refinished; a module from another realm.
- Step sweep (script entry and checkpoint) and memory sweep: never an EngineFault.
- Referrers between script and module frames: generators, async after `await`, `map`, `toJSON`, direct and indirect eval.
- Parser forms of item 6.
- Library lines added: 1,012, read for `unwrap`/`expect`/panic/index/overflow; none found.
- Runner diff: no behaviour change for runs without `import()`.
- HOST-55, 65 and 66: each test holds its sentence.

Not reached:
- Item 6: the compiler disasm and registers; the `sources/refused` files and the `test262-refused` count.
- Item 7: runner cases in nested directories and fixture `import()`s (I read the diff only).
- Item 5: interrupt sweeps; the `async_eval.rs` fault arm (read only).
- Item 4: finishes from another agent; the JSON/`type` mismatch both ways (the swell test hosts support no attribute key).
- Item 3: sorting of several attributes.
- Item 1: species and `Promise.resolve` replacement.

### 6. Paths written outside the worktree
`<scratch>/wave3/dynimport/adversary-1/` (logs, scripts, mutant logs, clock-probe result `clock-result/`, backups).

Inside the worktree, in ignored paths:
- `.out/test262-result` and `.out/part.cases.txt` were overwritten by the probe run and then restored from my copy.
- `.out/test262-part` now holds the probe's part (Date cases included). I did not back it up; `run-part.sh` makes it again.

```findings
- file: crates/swell/src/module/dynamic.rs
  line: 210
  category: contract-drift
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: GetActiveScriptOrModule never reads the job's ScriptOrModule, so import() in eval or Function code a promise job calls directly gets Referrer::Realm instead of the script that queued the job.
- file: crates/swell/src/module/dynamic.rs
  line: 535
  category: property
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Entries of collected scripts stay in the realm list forever, so every later import() spends a step per dead entry and their bytes are never given back (+20 steps, +1904 bytes after 20 scripts).
- file: crates/swell/src/module/dynamic.rs
  line: 537
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Finding a list entry by specifier without its referrer survives all 13 unit tests and faults the engine; only the adversary cases kill it.
- file: crates/swell/src/module/dynamic.rs
  line: 229
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Reading the options' with before the specifier's ToString survives the unit's suite; only the adversary Proxy case kills it.
- file: crates/swell/src/module/dynamic.rs
  line: 108
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: trace_loaded reporting nothing survives every unit test in the collect mode.
- file: crates/swell/src/script.rs
  line: 170
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Dropping the trace of Compiled::active survives the unit's suite and ends a later import() in EngineFault.
- file: crates/swell/src/object/builtin_function.rs
  line: 318
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Dropping the module from the trace of Slots::DynamicImport survives the unit's suite and faults once the referrer module is collected between the two jobs.
- file: crates/swell/src/module/dynamic.rs
  line: 188
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The step per frame passed in the active walk is a promised charge no unit test reads; removing it leaves the unit's suite green.
- file: crates/test262/src/host.rs
  line: 306
  category: acceptance
  severity: warning
  verdict: NEEDS-CHANGE
  origin: pre-existing
  message: The story's check exits 1 because the runner clock always answers 0; a clock that moves 1 ms per read passes await-import-evaluation.js in both modes with 0 regressions over 1238 clock-reading runs.
```
