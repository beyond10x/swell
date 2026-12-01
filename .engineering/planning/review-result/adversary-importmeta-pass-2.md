---
format: aep.planning-md/3
id: review-result:adversary-importmeta-pass-2
kind: review-result
status: active
title: 'Adversary pass 2 on the unit importmeta: red by 1 finding, 2 cases, none failing, 1 mutant the tests miss'
relations:
- reviews: story:import-meta
revision: 1
---
Adversary pass 2 on the unit importmeta of wave big-3, on impl/importmeta at f18fbea4 (correction 1 and what pass 1 left), 2026-11-29.
The adversary's own report follows as it was given.

unit: importmeta (story:import-meta), pass 2, tree `f18fbea4` plus 1 uncommitted test file
verdict: red
cases: executed 133→135, red 0
origin: introduced 1, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave3/importmeta/adversary-2/ (listed in part 6)
needs-coordinator: no

The verdict is red because of one new finding: a mutant that the unit's 32 tests no longer catch. The code on the head is correct, and every test passes. All three findings from pass 1 are closed.

### Pass 1 findings
- Finding 1, key check at `import_meta.rs:130`: **closed.** Mutant m1 fails `a_stale_or_foreign_symbol_key_faults_the_agent` with `left: ("Normal", ["properties", "finalize"])`.
- Finding 2, `running()` after the finalize hook: **closed.** Mutant m2 fails `a_termination_inside_either_hook_keeps_no_object` with `left: ("finalize", "One", "Fulfilled", 2, "normal boolean", …)`. My new interrupt case fails under it too.
- Finding 3, an interrupt in the finalize hook kept the object: **closed.** `check_interrupt()` now runs after both hooks, and `an_interrupt_set_in_host_finalize_import_meta_ends_the_run` passes unchanged.

### 1. `git --no-pager diff --stat`
```
 crates/swell/tests/import_meta.rs | 152 ++++++++++++++++++++++++++++++++++++++
 1 file changed, 152 insertions(+)
```
Only a test file changed, and only lines were added. I planted the mutants from saved copies and restored the files after. For one compiler run I added a temporary probe test to `compile.rs` and restored the file; it is not in the diff. `git status --short` shows only `crates/swell/tests/import_meta.rs`.

### 2. Cases added (both green on the head, run alone first)
- **`adversary2_a_budget_at_the_step_before_the_finalize_hook_ends_before_it` (:973).** With answer `Nothing` and the budget at `at_instruction + 1`, the run ends in `("StepBudget", ["properties"])`. Under mutant m4 it fails: `left: ("StepBudget", ["properties", "finalize"])` against `right: ("StepBudget", ["properties"])`.
- **`adversary2_an_interrupt_an_agent_call_in_a_hook_consumed_ends_the_run` (:1049).** A hook sets the interrupt and then calls `parse_module`, which reads and clears the flag; this is done for each hook. The run ends `Interrupted`, the statement after does not run, the flag is clear, the next entry calls both hooks, and a third read calls none. Under m2 it fails: `left: ("finalize", "Fulfilled", …, "normal boolean", …)`.

### 3. Your 9 cases as the unit took them over
None of them was weakened. I compared each with my copies in `adversary-1`:
- The two the unit changed hold what mine held and more: the throw case gained a `Nothing` row and a check that both rows spend the same steps, and the termination case gained a row.
- The `hooks.rs` and `compile.rs` cases are unchanged apart from the dropped prefix.

### 4. Mutants (filters `import_meta|hooks`, default mode; 34 tests)
| # | Mutant | Fails | Line |
|---|---|---|---|
| m1 | key half of the HOST-224 check removed | `a_stale_or_foreign_symbol_key_faults_the_agent` | `("Normal", ["properties", "finalize"])` |
| m2 | `running()` after the finalize hook removed | termination case, my interrupt case | `"Fulfilled" … "normal boolean"` |
| m3 | row 10, `check_interrupt` after the properties hook removed | `an_interrupt_set_in_a_throwing_properties_hook_reaches_no_catch` | `[9, 4]`, test line 713 (matches the unit's row 10) |
| m4 | step before the finalize hook charged after the call | only my `adversary2_a_budget…` | `("StepBudget", ["properties", "finalize"])` |
| m5 | only the first pair checked | `host_224_…`, symbol case | `("stale value", 1, "Normal", …, Alive)` |
| m6 | for `host_68`: the kept object never answered | 9 tests, among them `host_68` | line 333, `left: ["properties", "finalize", …×5]` |
| m7 | for `host_158`: the default hook answers one pair | both `host_158` tests | `Ok(1)` vs `Ok(0)`; `"…,1"` vs `"…,0"` |

### 5. Ruling 1: where the flag is read on the throw path, and whether script code can run
- **The line the unit could not find.** With m3 planted, a `Throw` reaches the `catch` block. The block runs `SetLocal`, `Pop`, `GetGlobal`, `GetLocal` and then `PutNamed "caught"`. Inside `PutNamed`, `set_walk` charges one step for the hop to the prototype (`crates/swell/src/object/ordinary.rs:485`). `charge_steps` reads the flag (`crates/swell/src/host/agent.rs:1430`) and ends the run before the store. Those 5 instructions are the 9-against-4 steps; `caught` stays undefined only because the store comes last.
- **On the head, no script code runs after a hook that set the interrupt**, on any path I listed. Each path has a passing case: `Ok` with pairs, `Ok(vec![])`, a `Throw`, the finalize hook, and a hook whose own agent call consumed the flag (that one through `running()`).
- **The flag is cleared where it is read** (`check_interrupt`, `interp/budget.rs:38`), and every case asserts that it is clear after.
- **The next entry calls both hooks and keeps the object.** The three interrupt cases and my new one show it.

### 6. Item 4: the three new tests
- **HOST-224 at each position.** The 12-shape loop reaches every value shape at every position (m5 is caught at position 1). Its String key shapes fault in `key_of` whether or not the key check exists, so the key check is held only by the Symbol case. The other agent is asserted `Alive`; whether it is still usable is not tested.
- **Memory budget.** The `MemoryBudget` it reads comes from the properties. The calls are `["properties"]`, so the run ended between the hooks, where only the property definitions charge memory. The agent with room for everything (`room`) reads `Fulfilled`. The two `heap_bytes()` readings, after a collection before and after the evaluation, prove the credit. I did not plant a mutant that drops the charge, because that charge is older code in `create_data_property`.
- **Sizes.** `ImportMetaState` 16 and `ModuleRecord` 208 are asserted in `module::sizes`, which passes.

### 7. Runs on the head with my cases
- Filters `import_meta|hooks|modules|misuse`, default mode: `135 tests run: 135 passed, 1783 skipped`.
- Same, with `collect-every-safe-point`: `135 tests run: 135 passed, 1755 skipped`.
- `swell --lib`: `298 tests run: 298 passed` in the default mode, `294 tests run: 294 passed` in collect mode.
- `swell-compiler --test main`: `37 tests run: 37 passed`.
- `cargo fmt --all -- --check`, `slot --timeout 30m task clippy`: exit 0.
- `sh taskfiles/test-main.sh check`: `9 crate(s) … as generated`.
- `host-requirements-check`: `224 requirement(s), 224 line(s): 201 test, 23 pending, 0 omitted`.
- `host-surface-check`: `54 change(s) since 0.12.0, each named`.
- `test-stack-profiles`: release `7 passed, 0 failed`; stack-debug `7 passed, 0 failed`.
- CPU seconds, each of the 17 new tests alone, read on the build node: sum 0.30 in the default mode and 0.86 in collect mode. The largest in both is the memory test, 0.18 and 0.30.
- `git diff --name-only 1c35ca30..HEAD` lists only the story's writes, the files of the rulings and `compile.rs`.
- The library lines of `git diff fc2da164..HEAD -- crates/swell/src` (15 added): no `unsafe`, `unwrap`, `expect`, `panic`, raw index or raw arithmetic, and no manifest change.

### 8. Finding
1. **The step before the finalize hook is no longer tested (warning, CONFIRMED, introduced by `f18fbea4`).** The fold took `budget(at_instruction + 1)` with answer `Nothing` out of `import_meta_charges_a_step_for_each_hook_call` (`crates/swell/tests/import_meta.rs:905`). Its replacement in `a_step_budget_between_the_hooks…` uses answer `One`, so it ends at the step of a property instead. Charging that step after the call (m4) now passes all 32 of the unit's tests, while HOST-211 says the call is not made when that step ends the entry. My `adversary2_` case puts the check back.

### Not attacked
- A mutant that drops the property charge (older code).
- Whether the other agent is still usable after HOST-224, beyond `Alive`.
- The test262 part run.
- My two new cases were run alone in the default mode only; in collect mode they ran in the suite.

### Paths written outside the worktree
All under `<scratch>/wave3/importmeta/adversary-2/`:
- Scripts and copies: `mutants.sh`, `final.sh`, `timing.sh`, `compile.rs.head`, `hooks_src.rs.head`, `import_meta.rs.head`, `import_meta_src.rs.head`, `mutants/m1.rs` to `mutants/m7.rs`.
- Logs: `alone-default.log`, `probe-disasm.log`, `mutant-m1.log` to `mutant-m7.log`, `mutants-status.txt`, `mutants-done.txt`.
- In `final/`: `clippy.log`, `compiler.log`, `filters-collect.log`, `filters-default.log`, `fmt.log`, `hostreq.log`, `lib-collect.log`, `lib-default.log`, `stack.log`, `status.txt`, `summary.txt`, `surface.log`, `test-main.log`, `timing.log`.

```findings
- file: crates/swell/tests/import_meta.rs
  line: 905
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: The fold dropped the step-budget check at the step before host_finalize_import_meta with no property, so charging that step after the hook call passes every unit test; adversary2_a_budget_at_the_step_before_the_finalize_hook_ends_before_it catches it.
```
