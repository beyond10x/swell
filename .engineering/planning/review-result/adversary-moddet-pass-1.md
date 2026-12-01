---
format: aep.planning-md/3
id: review-result:adversary-moddet-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit moddet: red, 11 cases, 4 failing, 11 findings, 4 mutants the corpus misses'
relations:
- reviews: story:module-determinism-and-emulated-loading
revision: 1
---
Adversary pass 1 on the unit moddet of wave big-3, on impl/moddet at 08d4e871 (the unit's work), 2026-11-29.
The adversary's own report follows as it was given.

```
unit: moddet
verdict: red
cases: executed 12→23, red 4
origin: introduced 9, pre-existing 2, undecided 0
wrote-outside-worktree: <scratch>/wave3/moddet/adversary-1/
needs-coordinator: yes
```

Head `08d4e871`, base `11b6b0bc`. The unit's tests pass in both modes and everything the acceptance asks for holds. HOST-159 is true as written. But the emulated host cannot load a cycle, and three mutants that make two agents differ leave HOST-159 green, because the corpus never reaches the parts they change.

## Findings

1. **The emulated host cannot load a cycle or a module that imports itself** (`crates/swell/tests/emulated_host.rs:91`). The hook parses a fresh module for every request, so a↔b keeps making new modules until the memory budget runs out. The hook then panics with `./a.mjs: MemoryBudget` (or `./main.mjs: MemoryBudget` for the self-import). Red in both modes: `adversary_a_cycle_in_the_map_loads_links_and_evaluates` and `adversary_a_module_that_imports_itself_loads`. Any graph with a cycle reaches it; the HOST-159 corpus has one and only passes because its own host keeps its modules. Introduced.
2. **Two importers of one specifier get two module records** (`emulated_host.rs:91`). `left` and `right` both import `./lib.mjs`, and lib's body runs twice: `left: [7.0, 7.0] right: [7.0]` in `adversary_a_module_two_importers_name_is_evaluated_once`, red in both modes. The spec allows this per importer; a map keyed by specifier should not do it. Same cause as finding 1. Introduced.
3. **The cycle's evaluation order and grouping are invisible.** Mutant H1 skips `lower_ancestor` (`module/evaluate.rs:365`) in the second agent only, and `host_159_...` stays green (`1 test run: 1 passed`). No module of the five-module cycle prints anything or has a side effect, so the transcript shows neither the order a, b, c, e ran in nor which module ends up as the cycle's root. Introduced.
4. **GatherAvailableAncestors' sort is not reached.** Mutant E2 reverses the sorted list (`module/async_eval.rs:313`) in the second agent and HOST-159 stays green. In the top-level-await graph, `tla.mjs` has only one waiting ancestor, so the sort has nothing to order. Introduced.
5. **Reusing a module a referrer already loaded is never exercised.** Mutant E7 ignores the module a referrer already holds for a request (`module/loading.rs:719`, all agents) and HOST-159 stays green. No root is loaded twice and no two graphs share a module. My case `adversary_a_missing_module_deep_...` catches E7 (`FinishError { error: ModuleMismatch }`). Introduced.
6. **The order of `import.meta`'s keys is invisible.** Mutant E4 (properties reversed in the second agent, `module/import_meta.rs`) survives. The story itself says the hook answers one fixed property, so nothing can change order. Introduced, limited by the story.
7. **JSON departure: attributes are always `[]`.** As a result the HOST-64 check and a load-hook call that carries attributes are never reached.
   - The unit's reason is only half right. The guard (`host_types.rs:19-24`) refuses only a second host type whose list has the same text as JsonLoader's `["type"]`; its own planted case at lines 742-744 shows `["type", "mode"]` passes.
   - The real bar is the wave rule "do not write `impl Host for` in a test" and the cost of compiling the engine once more for another host type. It cannot be met within the rules.
   - Introduced.
8. **A design document still says module loading is not delivered.** `docs/design/host-interface.md:103` says "Module loading from memory … is slice 11 and not delivered", and line 98 lists the emulated host's parts as clock, seeds and jobs only. `for-coordinator.md` names only `engine.md:282`. Coordinator's file. Introduced.
9. **The HOST-2 scan reads only this one file.** A call of a test-crate helper that reads the file system (`crate::source_scan::scan::rust_files(...)`) names no `std` path and passes. `adversary_the_scan_sees_a_file_read_through_a_helper_of_the_test_crate` is red. Calls written through `use std::fs::…`, `use std as host` or `::std::fs` are all seen (that case is green). Pre-existing.
10. **The job hooks record little of their arguments** (`determinism.rs:98-180`):
    - `host_enqueue_promise_job` writes only whether it got a realm.
    - `host_make_job_callback` writes nothing.
    - `host_call_job_callback` writes only the argument count.
    - `host_clean_up_after_job` writes only whether the job succeeded.
    - `host_promise_rejection_tracker` writes only the operation.

    The changelog text "hook calls with their arguments" claims more than that. Pre-existing (these hooks come from HOST-133).
11. **Gaps in the transcript that do no harm today.**
    - The status of `e.mjs` and `data.json` is written only when their load finishes, never after `link` or `evaluate`.
    - The `{other:?}` branches (`determinism.rs:1377`, `1411`, `1451`) would print a `Root`, whose Debug output includes the agent's key. That key is a process-wide counter (`host/agent.rs:70`), so the two agents would differ with no engine defect if a graph ever answered there.

    Introduced.

## Claims checked
- **Interleaving:** the two in-process agents are interleaved phase by phase (all of A's parses, then all of B's).
- **Comparison:** byte for byte over the whole transcript, A against B and each child against A. The child's text is trimmed at its end (`determinism.rs:975`).
- **Children:** each runs only the test named after `--exact`, so the HOST-133 and HOST-159 tests cannot start each other's children through the shared variable. Exit status not 0, a killed child, no transcript, or a partial transcript each fail the parent; my four cases show this. A hung child is ended only by nextest's 60 s limit.
- **Reach:** I planted a step probe in the second agent instead of six separate `panic!` builds. All six parts (`namespace.rs`, `async_eval.rs`, `import_meta.rs`, `json.rs`, the link error path, the cycle path) show in the transcript's steps (A against B: link main 52→254, evaluate main 149→1462, checkpoint tla 29→231, evaluate meta 49→352, load json-root 78→482, link broken 9→514).
- **Top-level await:** `EvaluatingAsync` after `evaluate_module`, `Evaluated` after the checkpoint.
- **JSON:** `broken-data.json` is parsed outside the hook (`steps 17`), `data.json` inside it.
- **Story counts:** the base has 6 `emulated_host::` tests, not 5, so 8 after; `determinism::` goes 3→4. Confirmed.

## Mutants (each put back; `git status --short` showed only my two files after each)

| Mutant | Result |
|---|---|
| E1: namespace key order reversed, second agent | caught (`readA,c,b`) |
| E2: ancestor sort reversed, second agent | survived (finding 4) |
| E4: `import.meta` keys reversed, second agent | survived (finding 6) |
| E7: already-loaded module ignored, all agents | survived (finding 5) |
| H1: cycle ancestor index not lowered, second agent | survived (finding 3) |
| E6: JSON parsed twice, second agent | caught (steps 78→151) |
| E8: module record off by one byte, second agent | caught, but only at the first collection that frees module records (410502/410497) |
| M3 again | caught at `print meta true host 159 null` |
| M2 (process id in the transcript) | caught: `child process 0 and this one` |
| `std::fs::read_to_string` planted in `emulated_host.rs` | caught: `["std::fs", "line 105: std::fs::read_to_string"]` |

E2, E4 and E7 ran in one build. The process-wide static counter in place of the agent's counter (`link.rs:269`) I argued by reading, not by running: any counter that only goes up keeps the order within each agent, so that mutant changes nothing anyone can see.

## Cases added (uncommitted)
- `crates/swell/tests/emulated_host.rs`:
  - red: `adversary_a_cycle_in_the_map_loads_links_and_evaluates`, `adversary_a_module_that_imports_itself_loads`, `adversary_a_module_two_importers_name_is_evaluated_once`, `adversary_the_scan_sees_a_file_read_through_a_helper_of_the_test_crate`
  - green: `adversary_a_module_whose_source_does_not_parse_rejects_the_graph_with_its_syntax_error`, `adversary_a_missing_module_deep_in_the_graph_rejects_after_its_sibling_loaded`, `adversary_the_scan_sees_a_file_read_through_a_use`
- `crates/swell/tests/determinism.rs`, all green: `adversary_a_killed_child_fails_the_parent`, `adversary_a_child_that_runs_no_test_fails_the_parent`, `adversary_a_child_that_panics_after_a_partial_transcript_fails_the_parent`, `adversary_a_child_that_prints_a_partial_transcript_fails_the_parent`

## Commands and results
- Both filters, default mode: `23 tests run: 19 passed, 4 failed`. With `collect-every-safe-point`: `23 tests run: 19 passed, 4 failed`. The red ones are my four.
- `grep -c '^HOST-159 pending slice 11$'` prints 0; `grep -c '^HOST-159 test swell::determinism::'` prints 1; `grep -c 'pending slice 11$'` prints 3.
- The `git log … -- crates/swell/src` command prints nothing. `git diff --name-only 11b6b0bc..HEAD` lists the 3 files of the story. Only the HOST-159 line of `requirements.txt` changed, and the test it names exists. No `unsafe`, no `static`, no file read at run time in the diff.
- `host-requirements-check`: `225 requirement(s), 225 line(s): 205 test, 20 pending`, exit 0.
- `cargo fmt --all -- --check`: exit 0. `slot --timeout 30m task clippy`: exit 0 (both run with my cases in the tree). `sh taskfiles/test-main.sh check`: exit 0.
- Time, alone on the build node, three readings, CPU (children included) / wall:

| Test | Default | Collect |
|---|---|---|
| `host_159_...` with both children | 0.078/0.036, 0.080/0.041, 0.065/0.032 | 0.597/0.331, 0.524/0.249, 0.567/0.269 |
| the two new emulated-host tests | ≤ 0.012 CPU each | ≤ 0.019 CPU each |
| my cycle and self-import cases | ≤ 0.230 | ≤ 0.233 |
| every other case of mine | ≤ 0.027 | ≤ 0.027 |

  Nothing is over 1 s.

For the timing job, `adversary-measure.sh` sat untracked in the worktree root and was deleted after it.

## Not attacked
The stack lane, the runner crate, the whole `swell --test main`, the hang of a child under plain `cargo test`, and a rerun of M1 (I ran M2 instead).

```findings
- file: crates/swell/tests/emulated_host.rs
  line: 91
  category: boundary
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'The emulated host parses a fresh module for every request, so a cycle or a self-import in its map never finishes loading and the hook panics with MemoryBudget (two adversary cases red in both modes).'
- file: crates/swell/tests/emulated_host.rs
  line: 91
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'Two importers of one specifier get two module records, so the shared module body runs twice (reports [7.0, 7.0]).'
- file: crates/swell/src/module/evaluate.rs
  line: 365
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'Skipping the DFSAncestorIndex lowering in the second agent leaves HOST-159 green, because no module of the corpus cycle has a side effect, so evaluation order and cycle root are not in the transcript.'
- file: crates/swell/src/module/async_eval.rs
  line: 313
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'Reversing the GatherAvailableAncestors sort in the second agent leaves HOST-159 green, because the top-level await graph has one waiting ancestor.'
- file: crates/swell/src/module/loading.rs
  line: 719
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'Ignoring the module a referrer already loaded leaves HOST-159 green, because no corpus graph is loaded twice or shares a module with another graph.'
- file: crates/swell/tests/determinism.rs
  line: 286
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'Reversing the import.meta properties in the second agent survives, because the hook answers the one fixed property the story asks for.'
- file: crates/swell/tests/host_types.rs
  line: 19
  category: judgement
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: 'The corpus never reaches the HOST-64 check or a load hook call with attributes; the guard refuses only the same list text as the JSON test host, and the real bar is the rule against impl Host for in tests.'
- file: docs/design/host-interface.md
  line: 103
  category: contract-drift
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The design still says module loading from memory is not delivered and lists only clock, seeds and jobs for the emulated host, and for-coordinator.md names only engine.md line 282.'
- file: crates/swell/tests/emulated_host.rs
  line: 185
  category: boundary
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: 'The HOST-2 scan reads only this file, so calling a test-crate helper that reads the file system (source_scan rust_files) passes it.'
- file: crates/swell/tests/determinism.rs
  line: 124
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: 'The transcript job hooks and the rejection tracker record only a flag, a count or the operation, not their arguments, so the changelog phrase hook calls with their arguments claims more than the test checks.'
- file: crates/swell/tests/determinism.rs
  line: 1377
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'Statuses of hook-parsed modules are written only at their finish, and the Debug branches would print a Root holding the process-wide agent key, which would make two agents differ without an engine defect.'
```
