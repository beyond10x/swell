---
format: aep.planning-md/3
id: review-result:adversary-moddet-pass-2
kind: review-result
status: active
title: 'Adversary pass 2 on the unit moddet: red, 3 cases, 1 failing, 4 findings, 1 mutant the corpus misses'
relations:
- reviews: story:module-determinism-and-emulated-loading
revision: 1
---
Adversary pass 2 on the unit moddet of wave big-3, on impl/moddet at f2b7b6b9 (correction 1 and what pass 1 left), 2026-11-29.
The adversary's own report follows as it was given.

```
unit: moddet
verdict: red
cases: executed 53→56, red 1
origin: introduced 4, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave3/moddet/adversary-2/
needs-coordinator: yes
```

Pass 2 on head `f2b7b6b9`. The acceptance holds and every mutant of pass 1 now turns a test red. Two things are still open: the emulated host forgets the modules its hook parsed once a load ends (one case red), and a mutant that drops the sort stays green on HOST-159's corpus, which I show with a graph the unit said it could not find.

## Pass-1 findings, one line each
1. Cycle and self-import: closed. Both cases are green in both modes.
2. Two importers of one specifier: closed within one load, open across two loads (new finding N1).
3. Order of the cycle: closed. H1 is red at transcript line 24 (`./b.mjs Evaluated` instead of `Evaluating`).
4. Sort of GatherAvailableAncestors: E2 (sort reversed) is closed. Dropping the sort still passes on the corpus (new finding N2).
5. A module the referrer already holds: closed. Under E7 the reload line reads `reload ./retry.mjs: promise pending; hook calls 2`, so the `reload … hook calls 1` line the test asserts is missing.
6. `import.meta`: closed. E4 is red at transcript line 87 (`url,host`).
7. Stands by ruling 6.
8. Coordinator's, by ruling 10.
9. Stands by ruling 9; the case is removed.
10. Job hooks: closed. The new lines carry state, kind, message and the completion's kind, with no handle. HOST-133 is green in both modes. I confirmed only that it passes; I did not compare its lines with the base.
11. Closed. A planted `{:?}` fails the test with the guard's message `("Ok(")`, and `e.mjs` and `data.json` now have their status written after each call. The new graph `retry` brings the same gap back (new finding N3).

## New findings
- **N1, one module per specifier holds only within one load** (`crates/swell/tests/emulated_host.rs:375`). `load()` empties `parsed` at the start of every load. A second root that imports `./lib.mjs`, which an earlier load parsed, gets a second module record, and lib's body runs twice: `left: [7.0, 7.0] right: [7.0]` in `adversary2_a_second_root_gets_the_module_an_earlier_load_parsed`, red in both modes, with a collection between the two loads. Ruling 1 says the module is kept "for the run".
  - No handle of an ended load is used today: the list is emptied before each load, and this host only finishes requests inside the hook.
  - That changes with `import()`, which is not on this branch (`module/dynamic.rs` ends the run with a fault). Once it is, the hook would be called during `evaluate_module`, while `parsed` still holds the handles of the load that ended.
  - Introduced.
- **N2, dropping the sort leaves HOST-159 green** (`crates/swell/src/module/async_eval.rs:313`). With the sort call removed, `host_159_...` passed every corpus line it asserts; it failed only on the Debug line I planted in the same build.
  - My graph: root imports a, b, c; a and b import `tla.mjs` (which runs `await 0`); c imports a.
  - The ancestors are gathered as a, c, b, root, while their async-evaluation order is a, b, c, root. The reason: c is added to a's parents and is gathered right after a, before b.
  - `adversary2_the_waiting_modules_run_in_async_evaluation_order_not_in_gathered_order` is green on the engine and red under the mutant (`left: [0.0, 1.0, 3.0, 2.0, 4.0]`). The graph belongs in the corpus.
  - Introduced (the corpus; the engine sorts correctly).
- **N3, two modules of `retry` have no status after link or evaluate.** `held.mjs` and `flaky.json` are parsed in the hook, so their status is written only at their finish (transcript lines 125 and 133). After `link` and `evaluate` only `./retry.mjs` is listed. This is the same gap ruling 7 closed for `e.mjs` and `data.json`. Introduced.
- **N4, the guard's words are also plain text** (`crates/swell/tests/determinism.rs:1838`). `Ok(`, `Err(` and `key: ` could appear in a string a later corpus prints or in an error message, and the guard would refuse that line. None of the 140 lines of today's transcript holds one. Introduced.

## Other points the order asked about
- **Your cases as the unit took them:**
  - Every assertion of mine is kept. The cases now compare a `PromiseState` instead of the text `Fulfilled`.
  - `the_filter_sees_a_file_read_through_a_use` holds the same three planted texts as my case.
  - The only assertion dropped is the old hook's `assert!(matches!(finished, Ok(Ok(()))))`, which ruling 1 replaced.
- **`retry`:**
  - At the first request the host finishes with a `TypeError` it makes; the hook throws nothing.
  - Between the two loads, `retry.mjs` is `New`. `held.mjs` was `New` at its finish and is not written again.
  - The reload's `hook calls 1` is the single call for `flaky.json` (transcript line 131).
  - A host that never refuses fails at the asserted line `refuse ./flaky.json` (`determinism.rs:1879`). A host that refuses twice would fail at the asserted line `reload … promise fulfilled … hook calls 1`; that one I read, not ran.
  - Lines no assertion names (for example the statuses after `link`) are held only by the comparison between agents and with the children.
- **The `failures` path:** under a memory budget too small for the parse, `load()` answers exactly `./big.mjs: parse_module answered MemoryBudget` (my case `adversary2_a_parse_over_the_memory_budget_…`, green).
- **`extern crate alloc;`:** the file uses only `alloc::rc::Rc`. The scan matches the word `std`, so `alloc` paths pass and `extern crate std as x` is still caught; `alloc` holds no system API.
- **`statuses()`:** a host function of both agents and of the children. It reads `module_status` of each kept module at the moment of the call.
- **Transcript size:** 140 lines for agent A.

## Cases added (uncommitted, `crates/swell/tests/emulated_host.rs`)
- `adversary2_a_second_root_gets_the_module_an_earlier_load_parsed` (red)
- `adversary2_the_waiting_modules_run_in_async_evaluation_order_not_in_gathered_order` (green; red under the mutant that drops the sort)
- `adversary2_a_parse_over_the_memory_budget_ends_the_load_with_the_specifier_named` (green)

## Mutants (each put back by copying my saved files; `git diff --stat -- crates/swell/src` empty after each)

| Run | Result |
|---|---|
| Sort dropped + Debug text planted | HOST-159 passes all its asserted lines, then fails at the guard; my graph red |
| H1 + E4 + E7 in one build | Transcript diff at line 24 (H1) and line 87 (E4); reload `pending; hook calls 2` (E7) |
| Host never refuses | Fails at the asserted line `refuse ./flaky.json` |

## Commands and results
- Filter `determinism::` / `emulated_host::` / `host_types::`, default mode: `56 tests run: 55 passed, 1 failed`. With `collect-every-safe-point`: `56 tests run: 55 passed, 1 failed`. The red test is N1's case; without my cases that is the unit's 53.
- `cargo fmt --all -- --check`: exit 0 (after `cargo fmt -p swell`, which only changed the layout of my cases).
- `slot --timeout 30m task clippy`: exit 0, 0 warnings.
- `sh taskfiles/test-main.sh check`: exit 0.
- `host-requirements-check`: `225 requirement(s), 225 line(s): 205 test, 20 pending`, exit 0.
- `grep -c` of HOST-159: 0 and 1.
- `git diff --name-only 11b6b0bc..HEAD`: the three files of the story. `git diff --stat -- crates/swell/src`: empty.
- `adversary_` in the two files at the head: 0 and 0. No `unsafe`, no `static`, no file read at run time, no network in the diff.
- Time, alone on the build node, three readings of CPU with children / wall seconds:

| Test | Default | Collect |
|---|---|---|
| `host_159_...` | 0.074/0.036, 0.076/0.040, 0.068/0.035 | 0.746/0.432, 0.803/0.428, 0.665/0.341 |
| each of my three cases | ≤ 0.014 | ≤ 0.042 |

  The node's load average was about 20 to 22. The unit read 0.560 to 0.577 in collect mode; my lowest is 0.665, still under the bound of 1.5. Nothing is over 1 s.

For the timing job, `adversary-measure.sh` sat in the worktree root during that one job and was removed after it.

## Not attacked
The host that refuses twice was read, not run. Not run either: the stack lane, the runner crate, the whole `swell --test main`, and a line-by-line comparison of HOST-133's transcript with the base.

```findings
- file: crates/swell/tests/emulated_host.rs
  line: 375
  category: boundary
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'load() empties the modules the hook parsed, so a second root importing a specifier an earlier load parsed gets a second record and its body runs twice ([7.0, 7.0] in both modes), against the ruling of one module per specifier for the run; with import() the list would also hold handles of an ended load.'
- file: crates/swell/src/module/async_eval.rs
  line: 313
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'Dropping the sort of GatherAvailableAncestors leaves HOST-159 green; the graph root imports a, b, c with a and b waiting on tla and c importing a gathers a, c, b against the order a, b, c, and the adversary2 case catches it.'
- file: crates/swell/tests/determinism.rs
  line: 1426
  category: judgement
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'held.mjs and flaky.json of the retry graph are parsed in the hook, so their status is written only at their finish and never after link or evaluate, the gap ruling 7 closed for e.mjs and data.json.'
- file: crates/swell/tests/determinism.rs
  line: 1838
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The DEBUG_TEXT words Ok(, Err( and key: are plain text that a later corpus string or error message could hold, which the guard would refuse; no line of the current 140 holds one.'
```
