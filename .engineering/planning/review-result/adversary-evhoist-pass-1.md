---
format: aep.planning-md/3
id: review-result:adversary-evhoist-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit evhoist: a catch parameter that is a pattern was not passed over by the walk of EvalDeclarationInstantiation; six mutants passed the unit''s four tests and four more showed in nothing observable; corrected'
relations:
- reviews: story:annexb-eval-code-hoisting
revision: 1
---
Adversary pass 1 on the unit evhoist of wave big-4, on impl/evhoist at 0824ec8c (before the correction 1433f388), 2026-11-30.
The adversary's own report follows as it was given.

```
unit:      evhoist (story annexb-eval-code-hoisting, commit 0824ec8c on impl/evhoist, real base 95223f46), pass 1
verdict:   RED: one added case fails (a pattern catch parameter), a deviation the unit already names; the draft's step order, the walk, the global object calls and the accounting otherwise hold
cases: executed 184→198, red 1
origin: introduced 1, pre-existing 0, undecided 0
wrote-outside-worktree: yes, only the scratch directory <scratch>/wave4/evhoist/adversary-1 (logs, copies of sources, scripts)
needs-coordinator: no
```

Diff of the worktree. I planted a mutant switch in `dynamic_code.rs`, and I also swapped in the base copies of `dynamic_code.rs` and `interp/mod.rs` once for the base cost run. Both are put back from `HEAD`; the diff shows no change to either file. My scripts are removed from the tree.

```
$ git status --short
 M crates/swell/tests/block_functions.rs
$ git --no-pager diff --stat
 crates/swell/tests/block_functions.rs | 840 ++++++++++++++++++++++++++++++++++
 1 file changed, 840 insertions(+)
```

The ignored `.out/` of the tree was already there. My runs added files to it and I removed those.

## Cases added

They are uncommitted, in `crates/swell/tests/block_functions.rs`, all named `block_functions::adversary_*`. The red one is marked.
- `adversary_function_code_answers`
- `adversary_an_existing_binding_is_not_made_deletable`
- `adversary_global_code_answers`
- `adversary_pattern_catch_parameters_are_passed_over` (red)
- `adversary_walk_answers`
- `adversary_parameter_answers`
- `adversary_the_declared_names_survive_a_collection_from_a_trap`
- `adversary_the_global_object_is_asked_as_the_draft_orders`
- `adversary_a_throw_and_an_interrupt_from_a_trap_leave_the_accounting_balanced`
- `adversary_an_earlier_script_let_stops_the_var`
- `adversary_the_comparison_steps_are_quadratic_as_charged`
- `adversary_pin_the_steps_of_an_eval_without_block_functions`
- `adversary_a_budget_ending_the_hoisting_leaves_the_accounting_balanced`
- `adversary_a_with_or_catch_inside_the_eval_code_answers`

The throw and interrupt case was red at first. That was my test's fault: the trap fired in the script's own global declarations, before `armTrap()`. I fixed it with an armed flag. It is now green, and the interrupt stops the hoisting after 7 calls.

## Runs

Default mode, `cargo nextest run --locked -p swell --test main --profile default --no-fail-fast -E 'test(/block_functions::/) | test(/eval/)'`:
```
Starting 198 tests across 1 binary (2229 tests skipped)
Summary [   7.593s] 198 tests run: 197 passed, 1 failed, 2229 skipped
FAIL block_functions::adversary_pattern_catch_parameters_are_passed_over
```

Collect mode, same filter, `--features collect-every-safe-point --config .cargo/collect-profile.toml --cargo-profile collect`:
```
Starting 198 tests across 1 binary (2201 tests skipped)
Summary [   2.366s] 198 tests run: 197 passed, 1 failed, 2201 skipped
```

CPU seconds per case, each run alone with `--exact --test-threads 1` and `times` giving user plus system. None is over the bound.
- The unit's four tests take at most 0.24 s (default) and 0.06 s (collect).
- My slowest is the throw and interrupt case, 1.23 s (default, bound 1.5) and 0.94 s (collect, bound 2).
- The budget case takes 0.90 s (default).
- The others take 0.01 to 0.28 s.
- No case I added is over 5 s.

Mutants. One build, 22 switches (0 is no mutant) planted in `dynamic_code.rs` and run over `block_functions::` (30 tests). The baseline, switch 0, passes 29 of 30; the one red is the pattern catch case.
- **Killed by the unit's own tests (M1 to M5, M8, M11, M12, M14, M15, M16):**

| Mutant | What it does |
|---|---|
| M1 | no per-candidate step |
| M2 | no per-record step |
| M3 | catch exemption removed |
| M4 | `has_lexical_declaration` skipped |
| M5 | `enable_annex_b` never |
| M8 | `create_global_var_binding(..., false)` |
| M11 | `enable_annex_b` only if the binding was made here |
| M12 | `enable_annex_b` before the checks |
| M14 | `with` records looked into |
| M15 | VariableEnvironment included in the walk |
| M16 | walk stops one record early |

- **Killed only by my cases:**

| Mutant | What it does | Killed by |
|---|---|---|
| M7 | the call placed after step 17 | `adversary_the_global_object_is_asked_as_the_draft_orders` |
| M10 | create even if declared | same |
| M13 | `can_declare_global_var` not asked | same |
| M18 | functions not seeded into `declared` | same |
| M19 | var names not seeded | same |
| M20 | comparison charge removed | `adversary_the_comparison_steps_are_quadratic_as_charged` |

- **Survived the unit's tests and mine:** M6 (strict guard removed), M9 (`add_binding` even if the record has the name), M17 (catch exemption for any `Slots` table), M21 (vector charge removed).

test262 over the story's eval lists (468 cases, the unit's own part), one runner run per switch with `ADV_MUTANT=<k>`. The test262 runner honoured the switch (M5 and M15 failed cases), so the runs mean something.

| Switch | Result line | Runs not passed |
|---|---|---|
| 0 | `test262-slice 18 468 469 0 0 468 468 0 0` | 0 |
| 4 | `test262-slice 18 468 469 0 0 468 468 0 0` | 0 |
| 6 | `test262-slice 18 468 469 0 0 468 468 0 0` | 0 |
| 7 | `test262-slice 18 468 469 0 0 468 468 0 0` | 0 |
| 9 | `test262-slice 18 468 469 0 0 468 468 0 0` | 0 |
| 17 | `test262-slice 18 468 469 0 0 468 468 0 0` | 0 |
| 21 | `test262-slice 18 468 469 0 0 468 468 0 0` | 0 |
| 5 | `test262-slice 18 468 469 0 0 468 268 200 0` | 200 |
| 15 | `test262-slice 18 468 469 0 0 468 452 16 0` | 16 |

So test262 kills neither M6, M7, M9, M17 nor M21. M4 is killed by the unit tests, not by test262.

## Findings

1. **Pattern catch parameter is not passed over (red).** `crates/swell/src/dynamic_code.rs:996`. Origin: introduced.
   - `try { throw { f: 1 } } catch ({ f }) { eval("{ function f(){} }") } typeof f` answers `"undefined"`.
   - The draft answers `"function"`: its walk passes any record that is the Environment Record for a Catch clause.
   - The same happens for `catch ([f])`, in script and in function code (4 of 4 forms).
   - Reached by: eval code run inside a catch with a pattern parameter that binds a name a Block function also uses.
   - The unit names this gap in `report.md` and `as-delivered.md`. The pinned test262 lists do not reach it (468 of 468 pass).
   - The walk tells the catch record by its name table. A pattern parameter lives in a `PushLexicalEnv` record with `let` names, so it counts as a binding.

2. **Unit tests leave six mutants alive.** `crates/swell/tests/block_functions.rs:936`. Origin: introduced.
   - Mutants M7, M10, M13, M18, M19 and M20 pass all four of the unit's tests.
   - `many_eval_block_functions_are_charged_a_step_each` uses one name, so the comparison charge (n + (n-8)(n-9)/2 extra steps) is never exercised.
   - The global-object tests do not count the `[[IsExtensible]]` calls that fix the draft's order.
   - Reached by: any change of step order or of `declared`. My two cases kill all six and are in the tree.

3. **The vector charge cannot be seen from outside.** `crates/swell/src/dynamic_code.rs:929`. Origin: introduced.
   - With the `ChargedVec` replaced by a plain `Vec` (M21), the least memory budget at which 150 Block functions complete is the same to the byte: plain from 842314, hoisted from 861338, difference 19024, with and without the charge.
   - The peak lies in a later phase, so no budget test can tell. Only a read of the code can.
   - Reached by: nothing observable, so verdict INFEASIBLE. The memory is bounded by about 8 bytes per candidate, against the much larger compiled code already charged.

4. **Three mutants survive and are unobservable.** `crates/swell/src/dynamic_code.rs:791`. Origin: introduced.
   - M6, the strict guard, is redundant: the compiler makes no `annex_b` entries in strict code.
   - M9, `add_binding` over an existing name, left no effect I could see through `delete` and `typeof` (my two extra cases).
   - M17 only differs for the parameter record, which the walk reaches only from a parameter initializer, where the var lives outside it.
   - Reached by: no source I found.

5. **The file header is stale.** `crates/swell/tests/block_functions.rs:11`. Origin: introduced.
   - It says eval code answers "are the strict ones until its part is built", and the first lines say no `var` of the eval code.
   - The unit built that part.

## Attacked and could not break

- **B.3.2.3 steps and walk:** I tested function code, global code, a `let` of an earlier script, eval in eval, indirect eval, `new Function`, generators, async, SelfName, class bodies and `if`/`switch` functions. I also tested `with` and `catch` both outside and inside the eval, strict eval and strict caller, and parameters (number,1 is right: the calleeEnv lies outside the parameter record). All match the draft except finding 1.
- **Global object calls:** the order of `[[IsExtensible]]` calls is as the draft orders for one, two and repeated candidates, and for a name the code declares.
- **Collector:** a collection after every trap call keeps all 50 declared names bound.
- **Throw and interrupt from the trap:** the bytes after a collection are equal across 4 repeats in both modes, and the agent stays alive.
- **Budget ends mid-hoisting:** memory budgets and step budgets (7 points) leave the bytes equal to the completed run.
- **Steps:** the comparison charge is exact (200 − 2·100 and 100 − 2·50 relations hold).
- **Unchanged cost at the base:** an eval with no Block function costs the same at base and at head, bytes included: 20, 57, 43 and 35 steps; bytes 419239, 421511, 422212 and 419239.
- **CPU:** every case is within bounds.

Paths written outside the worktree: only `<scratch>/wave4/evhoist/adversary-1/` (logs `run1.log`, `mut1.log`, `mut2.log`, `show1.log`, `show2.log`, `base1.log`, `t262-1.log`, `t262-2.log`, `cpu-default.log`, `cpu-collect.log`, `final-default.log`, `final-collect.log`; copies of `dynamic_code.rs` and `interp/mod.rs`; scripts). No pool job of mine is running.

```findings
- file: crates/swell/src/dynamic_code.rs
  line: 996
  category: acceptance
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'A pattern catch parameter (catch ({ f }) or catch ([f])) counts as a binding in the B.3.2.3 walk, so eval("{ function f(){} }") inside it does not hoist and typeof f answers "undefined"; the draft passes any Catch clause record and answers "function". The unit names this gap; no pinned test262 case reaches it (468 of 468 pass). Red case: block_functions::adversary_pattern_catch_parameters_are_passed_over.'
- file: crates/swell/tests/block_functions.rs
  line: 936
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The unit tests kill none of six mutants: call placed after step 17 (M7), create even if declared (M10), CanDeclareGlobalVar not asked (M13), functions not seeded into declared (M18), var names not seeded (M19), comparison charge removed (M20). The step test uses one name, so the comparison is never charged. adversary_the_global_object_is_asked_as_the_draft_orders and adversary_the_comparison_steps_are_quadratic_as_charged kill all six and are in the worktree.'
- file: crates/swell/src/dynamic_code.rs
  line: 929
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: 'Replacing the ChargedVec of declared names by a plain Vec (M21) changes nothing a memory budget can show: the least completing budget at 150 Block functions is the same to the byte with and without it (difference to the plain run 19024 both ways), because the peak lies in a later phase. Only a code read checks the charge; test262 also does not kill it.'
- file: crates/swell/src/dynamic_code.rs
  line: 791
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: 'Three mutants survive the unit tests, my 14 cases and the 468 eval cases of test262, and look unobservable: the strict guard removed (M6, the compiler makes no annex_b entries in strict code), add_binding over a name the record already has (M9, no effect through delete or typeof), catch exemption for any Slots table (M17, differs only for the parameter record, reached only from a parameter initializer).'
- file: crates/swell/tests/block_functions.rs
  line: 11
  category: contract-drift
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The module header says eval code answers "are the strict ones until its part is built" and that no var is made for the eval code; the unit built that part, so the header describes the code before this commit.'
```
