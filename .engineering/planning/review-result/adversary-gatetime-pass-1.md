---
format: aep.planning-md/3
id: review-result:adversary-gatetime-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit gatetime: the readings hold; the rule''s 289 tests failed for 6 of 10 planted collector defects, nothing held the rule''s count, the cut Proxy test lost a case; corrected'
relations:
- reviews: story:the-gate-test-steps-end-within-their-budget-on-a-loaded-node
revision: 1
---
Adversary pass 1 on the unit gatetime of wave big-4, on impl/gatetime at f954f64b (before the correction 79b10750 and the head 52363f38), 2026-11-30.
The adversary's own report follows as it was given.

```
unit: gatetime
verdict: red
cases: executed 158→162 planted scripts (+12 mutant builds), red 1
origin: introduced 9, pre-existing 1, undecided 0
wrote-outside-worktree: <scratch>/wave4/gatetime/adversary-1/
needs-coordinator: yes
```

The coordinator is needed because the gate also counts untracked files under `tests/gate/` in its selftest digest, so my four `tests/gate/adversary-*.sh` files break `gate-selftest-check` until they are removed. The tree holds only untracked `adversary*` files. Every planted engine file was put back and matched its saved copy (`cmp ok`), and `git status -- crates` is clean.

**Point 1: the rule's 289 tests catch 6 of my 10 planted root defects.** Each mutant was built once in the collect mode. "Gate" is the failures among the 289 tests the rule keeps; "lane only" is the failures among the other 2,495.

| Mutant (file:line) | Gate | Lane only |
|---|---|---|
| `map` drops its keep of A (`builtins/array/mod.rs:471`) | 9 | 69 |
| `JSON.stringify` drops its keep of the open object (`json/mod.rs:617`) | 0 | 0 |
| Promise job values not kept (`host/jobs.rs:429`) | 16 | 132 |
| Suspended generator frame not traced (`object/generator.rs:45`) | 7 | 38 |
| **Async activation frame not traced** (`object/async_function.rs:75`) | **0** | **41** |
| Map iterator's map not traced (`object/collection.rs:136`) | 1 | 2 |
| **Value of a binding eval added not traced** (`env/mod.rs:329`) | **0** | **10** |
| Value in the host's root table not traced (`heap/roots.rs:233`) | 139 | 1252 |
| **Template objects of a script not traced** (`script.rs:170`) | **0** | **5** |
| Proxy handler not traced (`object/proxy.rs:77`) | 31 | 111 |

- Iterator helpers have no state on this base (only a test probe), so I used the Map iterator. FinalizationRegistry is not on the base.
- For each mutant the rule misses, one lane test that shows it:
  - async frame: `async_methods::an_async_method_returns_a_promise_and_awaits`;
  - eval binding: `class_field_eval::an_evals_var_stays_in_that_eval`;
  - templates: `tagged_templates::a_site_gives_the_same_template_object_on_each_evaluation`.
- The terms `await`, `eval` and `freed`, plus the module `tagged_templates`, would keep all three: 247 more tests, 7.6 CPU s.

**Findings**

1. **The rule misses 3 of the 10 root defects** (`taskfiles/collect-mode.yml:5`). These are the async frame, eval-binding and template rows above. Each reaches the wave branch, and only the lane finds it. Origin: introduced.
2. **No test in either mode catches the JSON mutant** (0 of 2,784). It is a gap in the test suite, not in the rule. Origin: pre-existing.
3. **The cut Proxy test no longer catches a walk that keeps only a fixed number of levels** (`builtins_object.rs:1255`).
   - "Keeps the first 10 hops" (every level but the last of `make(10)`): green in all 2,784 tests.
   - "Keeps the first 5": red only in `a_lookup_through_fresh_proxies_survives_collections`.
   - With 50 levels, any keep of 11 to 49 levels was caught; with 10 it is not. Origin: introduced.
4. **Nothing holds how many tests the rule keeps.** `test-collect` passes with 1 test passed (`MIN_PASSED: '1'`, `collect-mode.yml:93`). The unit's `test-collect-runs-the-tests-of-its-rule.sh` exits 0 for:
   - a filter that keeps 7 real tests;
   - the rule without its `heap::` term (drops 14 library tests);
   - `tracing` plus the word `collect` only (140 tests);
   - a `binary_id` term that names no binary (the stub accepts it).

   It goes red only for a typo in `tracing`, an empty value, or a trailing space. Origin: introduced.
5. **Matching by words in the name drops tests that prove a root, and keeps tests a collection cannot change.**
   - 115 tests whose doc comment names a collection, a safe point or survival are dropped; 89 are kept.
   - Dropped examples: `builtins_map_and_set::a_live_iterator_keeps_its_cursor_and_its_map`, `builtins_data_view::keeps_its_buffer_alive`, `generators::a_suspended_frame_is_charged_until_its_generator_is_freed`.
   - The word `keeps` is not in the list; 70 dropped test names hold it.
   - About 20 kept tests cannot change under a collection. Five: `host_types::an_impl_of_the_path_from_the_crate_root_is_refused`, `language::the_language_directory_holds_only_scripts_the_parts_run`, `html_comments::the_step_sweep_reaches_both_ends`, `heap::map::tests::a_keyed_map_maps`, `heap::string::tests::atom_of_makes_nothing`.
   - On `wave/big-3`: `finalization_registry` 57 of 57 kept, `builtins_iterator_lazy` 2 of 4, `using_scope_exits` 1 of 21. Of the 20 dropped `using_scope_exits` tests, 4 name a collection in their doc comment. Origin: introduced.
6. **The clock script only sees the form `cargo nextest list --`** (`check-takes-no-nextest-list-inside-the-clock.sh:36`).
   - Planted in the step `test`, after the clock starts, these four each pass it: `cargo nextest list -p …`, `$c nextest list …`, `cargo test --no-run`, `cargo build`.
   - At run time the gate's check that no file under `target/*/deps` changed catches a build. Nothing catches a list call that compiles nothing. Origin: introduced.
7. **The step `test` judges a stale list by mtime alone** (`Taskfile.yml:2042`). Two cases run all tests with exit 0: a list touched after its binary, and a binary and list with the same mtime. A real rebuild inside the step still fails on the Compiling line in its log. With no lists at all, `task test` refuses before it runs anything, with "test: no .out/test-list-all.json … run build-tests". Origin: introduced.
8. **A collect-mode test that only the lane runs has no bound below 60 s** (nextest) and 600 s per lane part (`Taskfile.yml:805`). Before, the gate's 120 s step budget bounded these tests. The three slowest of `slow-test-collect` in the base readings: `builtins_string::results_at_the_string_limit` 0.88 s, `substr_matches_the_model_on_digits_part_1` 0.83 s, `…part_0` 0.75 s. By the unit's report, the lane already read 882.6 s and 1,142.0 s against its 900 s on the forge. Origin: introduced.
9. **A trailing space on the rule's line makes `test-collect` refuse every run.** go-task strips it and `sed` keeps it, so the guard fails closed with a misleading message. Origin: introduced.
10. **The readings match the report** (27.6, 40.4 and 31.0 s; `gate-time`, `gate-cpu` and the ten slowest per step are all printed). The "load over 32" (34.64) is the one-minute load printed when run 2 ended; that run started at 26.62. Origin: introduced.

**Checks that held**
- The lane's partition: 370 library + 1,297 + 1,117 = 2,784 tests, with the same grep in both parts.
- `gate-selftest`: 158 passed, and `gate-selftest-check` digest `cbc26666…` equals the committed one.
- The two new scripts each go red on the defect they name (3 plants).
- A caller's `COLLECT_GATE_FILTER` through the environment is not taken: the rule's 3 tests ran.

**My cases** (untracked):
- In the tree root: `adversary-mutants.sh`, `adversary-mutants.tsv`, `adversary-d2.sh`.
- In `tests/gate/`: `adversary-clock-sees-every-list-form.sh` (exits 1), `adversary-rule-script-holds-the-rule.sh`, `adversary-new-scripts-refuse-their-defects.sh`, `adversary-stale-list-forms.sh`.

**Commands**
- `slot --timeout 30m --fetch .out/adversary sh adversary-mutants.sh …`, three jobs of 4 mutants each, all exit 0. The first also listed the tests: `adversary list: kept 289 of 2784`.
- `slot --timeout 20m sh -c 'task gate-selftest-check; task gate-selftest'`: exit 0 and `gate-selftest: 158 passed, 0 failed`.
- `slot --timeout 10m sh adversary-d2.sh`: exit 0, with the lines quoted in the findings above.

**Not attacked**
- The accessor-getter mutant (the 12-build limit).
- A form that calls `test-split` through `{{.TASK_EXE}}` (my plant broke the YAML).
- Moving a file between the two lane parts in a probe; I read the code instead.
- The lane on the forge's 4-core runner.
- Real nextest's answer to a `binary_id` that names no binary.

```findings
- file: taskfiles/collect-mode.yml
  line: 5
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The 289 tests hold 6 of 10 planted root defects: an untraced async activation frame (41 lane-only failures), an untraced eval-added binding value (10) and untraced script template objects (5) fail no gate test.'
- file: crates/swell/src/builtins/json/mod.rs
  line: 617
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: Dropping JSON.stringify's keep of the open object fails none of the 2,784 collect-mode tests, in the gate or the lane.
- file: crates/swell/tests/builtins_object.rs
  line: 1255
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: With chains of 10 Proxy levels, a walk that keeps only its first ten hops passes every test, where the 50-level chain would have failed it.
- file: taskfiles/collect-mode.yml
  line: 93
  category: boundary
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: Nothing holds the number of tests the rule keeps (MIN_PASSED 1), and the unit's planted script passes filters that keep 7 tests, drop the heap term or keep only the word collect.
- file: taskfiles/collect-mode.yml
  line: 5
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The name-word rule drops 115 tests whose doc comment names a collection or survival (the word keeps is missing) and keeps about 20 tests a collection cannot change.
- file: tests/gate/check-takes-no-nextest-list-inside-the-clock.sh
  line: 36
  category: boundary
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The clock check matches only "cargo nextest list --", so a list called with -p first, through a variable, or a cargo test --no-run or cargo build inside the step test passes it.'
- file: Taskfile.yml
  line: 2042
  category: boundary
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: test-split-check judges a stale list by mtime alone, so a list touched after its binary or one with the same mtime passes, though a rebuild inside the step still fails on its Compiling line.
- file: Taskfile.yml
  line: 805
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: A collect-mode test that only the lane runs has no bound below 60 s per test and 600 s per part, where the gate's 120 s step bounded it before, in a lane already at its 900 s bound on the forge.
- file: taskfiles/collect-mode.yml
  line: 81
  category: boundary
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: A trailing space on the rule's line makes test-collect refuse every run, because go-task strips the space and the sed read keeps it.
- file: <scratch>/wave4/gatetime/readings-head3/summary.txt
  line: 1
  category: acceptance
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The run counted as over load 32 shows 34.64 as the one-minute load at its end and started at 26.62, while every other printed line matches the report.
```
