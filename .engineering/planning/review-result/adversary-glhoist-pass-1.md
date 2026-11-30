---
format: aep.planning-md/3
id: review-result:adversary-glhoist-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit glhoist: no wrong answer; 11 of 14 mutants passed the unit''s tests and its test262 part (the steps of two loops, the two checks, the order, the charge and credit of the set); corrected'
relations:
- reviews: story:annexb-global-code-hoisting
revision: 1
---
Adversary pass 1 on the unit glhoist of wave big-4, on impl/glhoist at c41eca00 (before the correction c4352c53), 2026-11-30.
The adversary's own report follows as it was given.

unit: glhoist (story annexb-global-code-hoisting, B.3.2.2 for script code), commit `c41eca00` on base `95223f46`, plus my uncommitted test file
verdict: NEEDS-CHANGE
cases: executed 2412→2431 in the default mode (`swell --test main`), 2384→2403 with a collection at every safe point; red 0 of mine, 3 known on the whole collect run
origin: introduced 6 / pre-existing 0 / undecided 0
wrote-outside-worktree: the work files under `adversary-1` (part 6), the `.claude` tool-result files, and the build output on the pool node; no other path
needs-coordinator: none

The implementation holds against the draft and I found no behavioural defect. The finding is that the unit's tests are too weak. Of 14 planted mutants, the unit's Rust tests kill 2 (m03, m08) and its test262 part adds 1 (m06). The other 11 survive both and are killed only by my cases.

## 1. Diff
`git --no-pager diff --stat`, taken at the end:
```
 crates/swell/tests/main.rs | 2 ++
```
- `crates/swell/tests/adversary_glhoist.rs` is new and untracked (1,042 lines).
- `git diff c41eca00 -- crates/swell/src` is empty. `script.rs` and `interp/mod.rs` are byte-identical to the saved copies (`cmp`).
- Every mutant was planted in `script.rs` as the brief asks, and put back. The charter prefers no mutation of a file under attack at all; this is the brief's authorised exception.
- For the step baseline I put `95223f46`'s `script.rs` and `interp/mod.rs` over the tree for one run and restored both.
- `git status --short` afterwards shows only ` M crates/swell/tests/main.rs` and `?? crates/swell/tests/adversary_glhoist.rs`.

## 2. Cases added
All 19 are in `crates/swell/tests/adversary_glhoist.rs`, all green now in both modes.

- **Values and stores:**
  - `adversary_attributes_and_values_of_a_hoisted_block_function`
  - `adversary_one_binding_and_each_declaration_stores`
  - `adversary_global_objects_that_cannot_or_can_take_the_var`
- **Lexical cases:** `adversary_lexical_names_of_this_and_of_an_earlier_script`
- **Trap order and throws:**
  - `adversary_the_traps_run_in_the_order_of_the_draft`
  - `adversary_a_trap_that_throws_at_each_call_leaves_what_the_draft_has_bound`
  - `adversary_an_interrupt_from_a_trap_ends_the_script`
- **Nested and re-entrant scripts:**
  - `adversary_a_script_run_from_a_trap_leaves_the_outer_one_alone`
  - `adversary_a_script_run_from_a_function_hoists_its_own`
- **Collector:** `adversary_fifty_names_survive_collections_forced_from_traps`
- **Added after the first mutant round (m05, m07, m12 survived):**
  - `adversary_a_second_block_function_of_a_name_makes_no_second_binding`
  - `adversary_a_global_object_that_cannot_take_the_var_sees_only_the_check`
  - `adversary_a_throw_in_the_block_function_step_leaves_no_lexical_binding`
- **Steps:**
  - `adversary_a_step_for_each_function_and_each_var_name`
  - `adversary_a_step_for_each_entry_of_distinct_names`
  - `adversary_scripts_without_a_block_function_spend_the_steps_of_the_base`: three scripts pinned at 22, 25 and 28 steps, the same on base and head.
- **Charge:**
  - `adversary_the_charge_of_the_set_is_in_the_least_budget`
  - `adversary_the_set_is_credited_on_a_budget_termination_and_on_return`
  - `adversary_the_set_is_credited_when_the_step_budget_ends_the_function`

How the two charge cases work: a host function takes bytes from the budget while the table of the set is live, and the room left is counted in chunks of 256 bytes. With 111 `var` names and the 113th name, the table regrows by 1,664 bytes and the room is 9 chunks (2,304 bytes) smaller. The test requires at least 1,280 bytes.

On the red-before-green order: my cases were green on the unmutated head, so the red evidence is the mutant kills in part 3. For m05, m07 and m12 the first versions of the cases were green under the mutant, which is why those three cases were added.

## 3. Runs
- **Default mode, my cases:** `SLOT_TIMEOUT=30m cargo nextest run --locked -p swell --test main --no-fail-fast -E 'test(/^adversary_glhoist::/)'` gave 19 passed, 2412 skipped.
- **Collect mode, my cases:** the same filter with `--features collect-every-safe-point --config .cargo/collect-profile.toml --cargo-profile collect --profile default` gave 19 passed, 2384 skipped.
- **Whole `swell --test main` in collect mode, once:** 2400 run, 2397 passed, 3 failed, exit 100. The three red tests are exactly the known three:
  - `builtins_global_this::the_five_new_properties_are_defined_on_a_host_made_global`
  - `proxy_shape_traps::for_in_over_ordinary_shapes_spends_the_steps_it_spent`
  - `source_scan::host_1_forbid_unsafe_no_outside_package_no_thread_spawn`, which names `crates/swell/src/ops/disposal.rs`, not my file.

  No other test is red.
- **CPU, in one pool job, per test alone** (`slot --timeout 30m sh -c`, `times` of the child):
  - My cases, default mode: the largest are 0.89 s (`a_trap_that_throws_at_each_call…`), 0.76 s (`fifty_names…`) and 0.75 s (`the_set_is_credited_on_a_budget…`). `the_charge_of_the_set…` took 0.52 s in the same job; it took 0.92 s as a wall-clock figure in a later nextest run. All are under 1.5 s.
  - My cases, collect mode: `fifty_names…` 1.18 s, `a_script_run_from_a_trap…` 0.78 s, `a_trap_that_throws…` 0.72 s. All are under 2 s. The charge cases return at once in that mode.
  - The unit's two new tests: `many_global_block_functions_are_charged_a_step_each` 0.108 s default and 0.007 s collect; `a_block_function_on_a_global_object_that_cannot_take_a_var_is_not_hoisted` 0.008 s and 0.005 s.
- **Mutants against the unit's Rust tests** (`block_functions::` and `lexical_declarations::`, plus my cases). The test262 column is `run-part.sh story-global.cases.txt guard-statements.cases.txt` checked with `check.sh` against the base run. Its result `passed 153 bound 153 … R 0` means the part still passes.

| Mutant | Unit's Rust tests | test262 part | Killed by |
|---|---|---|---|
| m01 `step` removed, function loop | survives | survives | `a_step_for_each_function_and_each_var_name` |
| m02 `step` removed, var loop | survives | survives | `a_step_for_each_function_and_each_var_name`, `the_set_is_credited_when_the_step_budget_ends_the_function` |
| m03 `step` removed, entry loop | `many_global_block_functions_are_charged_a_step_each` | survives | that test, and `a_step_for_each_entry_of_distinct_names` |
| m04 `has_lexical_declaration` not asked | survives | survives | `lexical_names_of_this_and_of_an_earlier_script` |
| m05 `can_declare_global_var` not asked | survives | survives | `a_global_object_that_cannot_take_the_var_sees_only_the_check`, `a_second_block_function…`, `the_charge_of_the_set…` |
| m06 binding made deletable | survives | killed (10 lines, e.g. `block-decl-global-init.js`: "f descriptor should not be configurable") | `attributes_and_values_of_a_hoisted_block_function`, `lexical_names…`, `one_binding_and_each_declaration_stores` |
| m07 binding made although the name is in the set | survives | survives | `a_second_block_function_of_a_name_makes_no_second_binding` |
| m08 `enable_annex_b` only when bound here | `a_block_function_is_not_visible_after_the_block` | killed (25 lines, e.g. `block-decl-global-existing-fn-update.js`) | those two, and `one_binding_and_each_declaration_stores` |
| m09 `enable_annex_b` before the two checks | survives | survives | `lexical_names_of_this_and_of_an_earlier_script` |
| m10 set not seeded from functions | survives | survives | `a_step_for_each_function_and_each_var_name` |
| m11 set not seeded from `var` names | survives | survives | `a_step_for_each_function_and_each_var_name`, `the_charge_of_the_set…`, `the_set_is_credited_when_the_step_budget_ends_the_function` |
| m12 call placed after step 15 | survives | survives | `a_throw_in_the_block_function_step_leaves_no_lexical_binding` |
| m13 charge of the set removed | survives | survives | `the_charge_of_the_set_is_in_the_least_budget` |
| m14 set never credited | survives | survives | `the_set_is_credited_on_a_budget_termination_and_on_return`, `the_set_is_credited_when_the_step_budget_ends_the_function` |

Two answers to the brief's questions:
- **m07:** a second `CreateGlobalVarBinding` is observable only through a Proxy global, as an extra descriptor read and `isExtensible`.
- **m12:** the script's own `let` cannot block its block function. The parser drops that entry, and the same-script cases in `lexical_names_of_this_and_of_an_earlier_script` pass under the mutant. The difference shows only when a trap throws during the Annex B step: the script's `let` is then already bound, and the next script gets a TDZ error instead of `"undefined"`.

Killed only by test262 (a test of the unit is needed): m06. Killed by neither the unit's tests nor test262: m01, m02, m04, m05, m07, m09, m10, m11, m12, m13, m14.

## 4. Findings
Origin is `introduced` for all of them: they are gaps in the unit's tests, on the unit's code at `c41eca00`. What reaches each one is a script that carries a block function.

- **F1, `crates/swell/src/script.rs:899` and `:904`.**
  - The unit pins only the entry loop's step (`many_global_block_functions_are_charged_a_step_each`).
  - Removing the step from the function loop (m01) or the var loop (m02), or not seeding the set from either (m10, m11), leaves every test of the unit and of test262 green.
  - The 100,000-name step-budget termination the story names is not pinned by the unit.
- **F2, `crates/swell/src/script.rs:912` and `:913`.**
  - Skipping `has_lexical_declaration` (m04) or `can_declare_global_var` (m05) is invisible to the unit's tests and to test262.
  - The no-binding case on a non-extensible global is observable only through a Proxy global trap log, or through an earlier script's `let`.
- **F3, `crates/swell/src/script.rs:917` and `:920`.**
  - A second binding of a name already in the set (m07) is invisible to everything of the unit's.
  - `enable_annex_b` before the checks (m09) is also invisible; a store where the checks fail shows only in the lexical case.
- **F4, `crates/swell/src/script.rs:846`.**
  - The call before step 15 (m12) has no test of the unit.
  - The observable is a trap that throws in the Annex B step, after which the script's own `let` must not be bound.
- **F5, `crates/swell/src/script.rs:925`.**
  - The unit has no test of the memory charge of the set (m13) or of its credit on termination and on return (m14).
  - A budget fit sees the table only if the instantiation is the peak. The charge shows only when host bytes are taken at a trap while the table is live. My two charge cases do this and kill both mutants.
  - A dropped host charge goes back to the budget at the next charge of host bytes, so a case that releases ballast follows it with a charge of 0 bytes.
- **F6, `crates/swell/src/script.rs:918`.**
  - The unit's Rust tests do not pin the attributes (not deletable) of the hoisted binding (m06); only test262 does.
  - `adversary_attributes_and_values_of_a_hoisted_block_function` does.

Proposal: move the cases that kill m01 to m14 into the unit's test file, or keep my file as part of the unit. Neither needs a change to the implementation.

## 5. Attacked and not broken
- **Draft steps against the pinned draft (lines 27765 and following):**
  - Attributes, values and the one binding per name hold.
  - Order is f, h, g, v.
  - The Proxy trap sequence matches the draft: one descriptor trap for a name already in the set; descriptor, `isExtensible`, define, has, set, descriptor, define for a new one.
  - A throw at every trap call leaves exactly the bindings the draft has made.
  - An interrupt from a trap ends the script.
  - A script run from a trap or from a function leaves the outer script alone.
- **Collector:** 50 names survive collections forced from traps; in collect mode the same case checks every name once after a collection at every safe point.
- **Charge on every exit:** the heap reads the same after the second and third run, for refused and returned ballast, with the table regrown or not yet regrown, and for a step-budget end inside the seeding loop.
- **Older tests the unit changed:** all expectations are the draft's.
  - `a_block_function_is_not_visible_after_the_block`: the sloppy answers `object`, `undefined`, `"function"`, `"inner"`, `true` follow B.3.2.2. Strict answers are unchanged. No entry was dropped, and two entries were added.
  - `the_function_of_an_if_clause_and_of_a_label_runs_as_a_function_of_its_level`: `typeof f` after the `if` clause is `"function"` (B.3.2.2 and B.3.4).
- **Steps without a block function:** unchanged against base on three scripts (22, 25, 28).
- **Collect-mode cut to 40 blocks:** the unit's test still asserts at least one step per entry there (`all_steps >= none_steps + 40`) and the bounded-run termination. I did not run mutants in collect mode.

## 6. Written outside the worktree
- Work directory `<scratch>/wave4/glhoist/adversary-1/`:
  - `script.rs.orig`, `interp-mod.rs.orig`
  - `mutants.sh`, `mutate-fn.sh`, `t262.sh`
  - `mutants.log`, `mutants-round1.log`, `mutants-round2.log`, `t262.log`, `t262.out`, `mutants.out`
  - `mut-m*.log`, `t262-m*.log`, `t262-m*.check`
  - `run1.log` to `run20.log`, `whole-collect.log`
  - `cpu*.log`, `cpu.sh`, `names.txt`, `steps-head.txt`, `steps-base.txt`, `edit.txt`
  - `charge-*.rs`, `new*.rs`, `adversary_glhoist.rs.before-*`
  - `test262-result.unit`, a copy of the unit's `.out/test262-result`. The tree's `.out/test262-result` is restored from it, byte for byte.
- Two tool-result files of the harness of the session, outside the repository.
- The pool node `the build node` holds a mirror of the worktree with the build output (`target`) and the release build of the test262 runner.

```findings
- file: crates/swell/src/script.rs
  line: 899
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: Removing the step from the function loop or the var loop (m01, m02) or not seeding the set from either (m10, m11) leaves every test of the unit and its test262 part green; only the adversary cases kill them.
- file: crates/swell/src/script.rs
  line: 912
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: Not asking has_lexical_declaration or can_declare_global_var (m04, m05) survives the unit's tests and its test262 part; it shows only through a Proxy global trap log or an earlier script's let.
- file: crates/swell/src/script.rs
  line: 917
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: A second CreateGlobalVarBinding for a name already in the set (m07) and enable_annex_b before the two checks (m09) survive everything of the unit's; the first is observable only as extra Proxy traps.
- file: crates/swell/src/script.rs
  line: 846
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: Calling global_block_functions after step 15 (m12) survives the unit's tests and test262; it differs only when a trap throws in the Annex B step, where the script's own let must stay unbound.
- file: crates/swell/src/script.rs
  line: 925
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: The memory charge of the set and its credit on every exit (m13, m14) have no test in the unit; a budget fit sees the table only when host bytes are taken at a trap while the table is live.
- file: crates/swell/src/script.rs
  line: 918
  category: mutant
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: A deletable hoisted binding (m06) is killed only by test262, not by the unit's Rust tests.
```
