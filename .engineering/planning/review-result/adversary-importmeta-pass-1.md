---
format: aep.planning-md/3
id: review-result:adversary-importmeta-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit importmeta: red, 9 cases, 1 failing, 3 findings, 2 mutants the tests miss'
relations:
- reviews: story:import-meta
revision: 1
---
Adversary pass 1 on the unit importmeta of wave big-3, on impl/importmeta at fc2da164 (the unit's work), 2026-11-29.
The adversary's own report follows as it was given.

unit: importmeta (story:import-meta), tree `fc2da164` plus 3 uncommitted test files
verdict: red
cases: executed 124→132, red 1
origin: introduced 3, pre-existing 0, undecided 0
wrote-outside-worktree: 18 files in <scratch>/wave3/importmeta/adversary-1/ (listed in part 6)
needs-coordinator: yes

The counts are for the swell filters `import_meta|hooks|modules|misuse`; the 124 is the unit's own count. The compiler suite went from 36 to 37 with 0 red.

### 1. `git --no-pager diff --stat`
```
 crates/compiler/tests/compile.rs  |  36 ++++
 crates/swell/tests/hooks.rs       |  31 +++
 crates/swell/tests/import_meta.rs | 418 ++++++++++++++++++++++++++++++++++++++
 3 files changed, 485 insertions(+)
```
Only test files changed, and only lines were added. I planted two mutants in `crates/swell/src/module/import_meta.rs`, ran them, and restored the file from my saved copy each time. `git status --short` shows only these 3 test files.

### 2. Cases added (each run alone first, in both collection modes)
In `crates/swell/tests/import_meta.rs`, all `adversary_*`, with their own `Scripted` state `AdvMeta` and hooks table `ADV_HOOKS`:
- **`adversary_an_interrupt_set_in_host_finalize_import_meta_ends_the_run` (:625): red in both modes.** Captured output:
  ```
  left:  ("Interrupted", ["properties", "finalize"], false, "normal undefined", "normal 42", [])
  right: ("Interrupted", ["properties", "finalize"], false, "normal undefined", "normal 42", ["properties", "finalize"])
  ```
  The run ends and the next statement does not run, but the object is kept: the next read calls no hook.
- **`adversary_an_interrupt_set_in_a_throwing_properties_hook_reaches_no_catch` (:666): green.** `Interrupted`, the `catch` does not run, the flag is clear after.
- **`adversary_an_interrupt_set_in_the_properties_hook_keeps_no_object` (:695): green.**
- **`adversary_a_termination_inside_either_hook_keeps_no_object` (:733): green now, red under mutant 2.** The hook's own `charge_host_bytes` goes over the budget and the hook ignores the error.
- **`adversary_a_stale_or_foreign_symbol_key_faults_the_agent` (:797): green now, red under mutant 1.** The bad key is the middle one of three.
- **`adversary_properties_are_defined_in_order_on_an_ordinary_object` (:852): green.** Covers a key given twice, the key `"0"`, `__proto__`, a Symbol key, and a script that adds, deletes and freezes.
- **`adversary_a_step_budget_between_the_hooks_keeps_no_object` (:887): green.** `StepBudget` ends the run after the first hook; the next entry calls both hooks again.

Also:
- `crates/swell/tests/hooks.rs:307`, `adversary_host_158_default_import_meta_is_one_object_per_module`: green.
- `crates/compiler/tests/compile.rs:2079`, `adversary_import_meta_is_one_operandless_instruction_at_every_site`: green. It checks that `Instruction` is 12 bytes, that `target()` is `None`, that 7 sites give 7 `ImportMeta`, and that eval code is refused at the parse.

Every new test takes 0.16 s or less in the default mode and 0.09 s or less in the collect mode (nextest wall times; no CPU measurement).

Mutants:
- **Mutant 1** removes the key check at `import_meta.rs:130`. `mutant-key.log`: the unit's `host_224_…` test still PASSES; my Symbol case FAILS with `left: ("Normal", ["properties", "finalize"])` against `("EngineFault", ["properties"])`.
- **Mutant 2** replaces `self.running()` at `:154` with `Ok(())`. `mutant-running.log`: all 5 unit tests and `host_158` PASS; my termination case FAILS with `left: ("finalize", "Fulfilled", 2, "normal boolean", "normal 42,true", [])`.

### 3. Suite runs (after the cases existed)
| Command | Result |
|---|---|
| `SLOT_TIMEOUT=30m cargo nextest run --locked -p swell --test main --no-fail-fast -E 'test(/^import_meta::/) \| test(/^hooks::/) \| test(/^modules::/) \| test(/^misuse::/)'` | `132 tests run: 131 passed, 1 failed`, exit 100 |
| same with `--features collect-every-safe-point` | `132 tests run: 131 passed, 1 failed`, exit 100 |
| `cargo nextest run --locked -p swell-compiler --test main` | `37 tests run: 37 passed`, exit 0 |
| `slot --timeout 30m task test-stack-profiles` | release `7 passed, 0 failed`; stack-debug `7 passed, 0 failed`; exit 0 |
| `slot --timeout 30m task -d . -t taskfiles/host-requirements.yml host-requirements-check` | `224 requirement(s), 224 line(s): 201 test, 23 pending, 0 omitted`, exit 0 |
| `slot task host-surface-check` | `54 change(s) since 0.12.0, each named`, exit 0 |
| `slot --timeout 30m task clippy` | exit 0 |
| `cargo fmt --all -- --check` | exit 0 |
| `sh taskfiles/test-main.sh check` | `9 crate(s) … as generated`, exit 0 |

Acceptance greps:
- `"import.meta"` in `parser/mod.rs`: 0.
- `HOST-(68|158|224) test` lines: 3.
- `pending slice 11` lines: 6 (9 on the base, less the 3 moved).
- Files in `ls crates/compiler/tests/sources`: 288.

### 4. Findings
1. **A test that misses the key check (warning, CONFIRMED, introduced).** At `crates/swell/src/module/import_meta.rs:130`, `host_224_…` stays green with the key check removed. Its stale String key faults later in `key_of` anyway, but a Symbol key is not read there, so a stale or foreign Symbol key gets defined and the finalize hook runs. Any host that answers a `SymbolRef` key reaches it, for example a `well_known_symbol` of another agent. My Symbol case closes the gap.
2. **No test covers a termination inside the finalize hook (warning, CONFIRMED, introduced).** None of the unit's tests reaches `import_meta.rs:154`. Without that check, a `MemoryBudget` reached inside `host_finalize_import_meta` is ignored: the module's promise is `Fulfilled`, the next statement runs and the object is kept. Any host whose finalize hook charges host bytes or makes Strings reaches it. My termination case closes the gap.
3. **An interrupt in the finalize hook still keeps the object (note, CONFIRMED, introduced).** At `import_meta.rs:100`, an interrupt set during the finalize hook ends the run before the next statement, but the object is stored first. A `MemoryBudget` at the same place keeps nothing, so the two terminations leave different states. The brief expects "nothing stored"; decisions 10 and 12 do not settle it.
   - What reaches it: a finalize hook that calls `interrupt()`, or a watchdog thread that fires during the hook.
   - The possible fix is `self.check_interrupt()` after `:154`, as at `object/private_names.rs:431`.
   - This is the `needs-coordinator` item: should an interrupt in the finalize hook keep the object? If the coordinator rules that keeping it is right, my red case is wrong in its last element and should go.

### 5. Attacked, not broken
- **Re-entry:** I read every `HookCx` method. None runs code. `finish_loading_imported_module` only continues the load walk and settles a promise with no code run. Re-entry cannot happen; no case written.
- **A Throw from the properties hook with the interrupt set:** no `catch` runs.
- **Step budget between the hooks:** nothing is kept and the next entry calls the hook again.
- **The object itself:** null prototype, extensible, properties defined in order (a key given twice keeps its first place, `"0"` and `__proto__` are own data properties); the script's changes stay on the same object.
- **HOST-158 defaults:** one empty object, the same after a collection.
- **Instruction:** 12 bytes, no operand, compiled at all 7 sites.
- **Syntax diff:** only the hold and its line in `HOLDS`, the doc sentences, and the 5 expectations plus `HELD_META` changed. `let span = self.start();` stays.
- **Library lines:** I read 160 added lines under `crates/swell/src` and 17 under `crates/compiler/src`: no `unsafe`, `unwrap`, `expect`, `panic`, raw index or raw arithmetic, and no manifest change.
- **test262 part:** the unit's line `passed 6 bound 6 B 1 F 5 R 0` matches the start facts. `B 1` is the direct-eval case.
- **Not attacked:** the memory charge of 10,000 pairs, foreign and stale keys at the first and last positions, a `--lib` size test (it would need an edit under `src`), CPU seconds per test, and mutants for the unit's other tests.

### 6. Paths written outside the worktree
All in `<scratch>/wave3/importmeta/adversary-1/`:
- Saved copies: `compile.rs.orig`, `hooks.rs.orig`, `import_meta.rs.orig`, `import_meta_src.rs.orig`.
- Logs: `red-default.log`, `red-collect.log`, `mutant-key.log`, `term-default.log`, `mutant-running.log`, `compiler-alone.log`, `suite-default.log`, `suite-collect.log`, `compiler-suite.log`, `stack.log`, `hostreq.log`, `surface.log`, `clippy.log`, `fmt.log`.

### 7. Findings block
```findings
- file: crates/swell/src/module/import_meta.rs
  line: 130
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: The HOST-224 test stays green with the key check removed, because a stale or foreign Symbol key is never read before it is defined; adversary_a_stale_or_foreign_symbol_key_faults_the_agent catches it.
- file: crates/swell/src/module/import_meta.rs
  line: 154
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: No unit test reaches the termination check after host_finalize_import_meta, and without it a MemoryBudget inside that hook is ignored and the module fulfils; adversary_a_termination_inside_either_hook_keeps_no_object catches it.
- file: crates/swell/src/module/import_meta.rs
  line: 100
  category: acceptance
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: An interrupt set inside host_finalize_import_meta ends the run but the object is stored first, unlike a MemoryBudget at the same place, so later reads call no hook.
```
