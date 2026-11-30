---
format: aep.planning-md/3
id: review-result:adversary-fnhoist-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit fnhoist: a with body between the block and the var skipped the store; a block function named arguments was dropped where the draft stores it; the charge of the frame bits and the hop count held by no test of the unit; the field cost every frame 24 bytes; corrected'
relations:
- reviews: story:annexb-function-code-hoisting
revision: 1
---
Adversary pass 1 on the unit fnhoist of wave big-4, on impl/fnhoist at 95223f46 (before the correction 7ae7bf6d), 2026-11-30.
The adversary's own report follows as it was given.

unit: fnhoist (story annexb-function-code-hoisting), branch impl/fnhoist, head 95223f46, base 6b4c1cbd
verdict: NEEDS-CHANGE
cases: executed 2407→2413 (swell `--test main`), red 4 of my 6 new cases (plus the 3 other-unit reds below)
origin: introduced 5 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 directory, `<scratch>/wave4/fnhoist/adversary-1/` (logs, scripts, saved originals; no other path)
needs-coordinator: no

## 1. Diff proof
`git --no-pager diff --stat` of the worktree is `crates/swell/tests/main.rs | 2 ++`. My file `crates/swell/tests/adversary_fnhoist.rs` is untracked. `git status --short` after the last mutant:
```
 M crates/swell/tests/main.rs
?? crates/swell/tests/adversary_fnhoist.rs
```
The mutated files (`statement.rs`, `early.rs`, `interp/mod.rs`, `frame.rs`) were copied back from saved originals after each run. Each is identical to HEAD. No non-test path is changed.

## 2. Cases added
They are in `crates/swell/tests/adversary_fnhoist.rs`, registered in `main.rs` as `mod adversary_fnhoist;`. Each test runs a table of scripts and lists every script whose answer is not the draft's. The first run of all of them (before the suite) is `adversary-1/run1.log`; the final run is `run3.log`.

Red in the final run (`run3.log`: 6 tests, 2 passed, 4 failed, exit 100):
- `adversary_with_between_block_and_function_still_stores_the_var`, 4 of 6 rows wrong:
  - `with ({}) { { function g(){} } } return typeof g` gives `"undefined"`, draft `"function"`.
  - Same with `o = {g:0}` and `typeof g + "," + o.g`: `"undefined,0"`, draft `"function,0"`.
  - Two nested `with` bodies: `"undefined"`.
  - `with` object whose `g` is a setter: `"0,undefined"`, draft `"0,function"`.
  - The setter never ran, and a `with` body inside the block (not between) works.
- `adversary_arguments_named_block_function`, 2 of 8 rows wrong:
  - `{ function arguments(){return 1;} } function arguments(){return 2;} return arguments()` gives 2, draft 1.
  - In an arrow, `{ function arguments(){} } return typeof arguments` gives `"object"` (the outer function's arguments), draft `"function"`.
- `adversary_time_of_the_store`, 1 of 12 rows wrong: `var r=typeof g; with({g:1}){ r+=typeof g; { function g(){} } r+=typeof g; } return r+typeof g` gives `…undefined` at the end, draft `…function`. It is the same cause as the `with` rows.
- `adversary_script_eval_and_function_code`, 1 of 11 rows wrong: `Function("with ({}) { { function g() {} } } return typeof g")()` gives `"undefined"`, draft `"function"`. Again the same cause.

Green: `adversary_candidate_rule`; `adversary_step_cost_of_the_copy_in_a_loop`, which pins the function-code copy at 2,998 steps over 1,000 entries, 3 instructions each.

`adversary_candidate_rule` has about 45 rows in function code and 6 with parameters, plus 11 early-error and 5 no-error source rows (the last two groups are in `adversary_time_of_the_store`). The unit answers all of them as the draft does:
- the `let`, `const`, `class` and pattern-`catch` blockers;
- simple `catch` and sibling blocks;
- parameters, pattern parameters and rest parameters;
- a `var` or a top-level `function` of the same name;
- `switch`, `if`, `try`, `catch` and `finally`;
- generator, async and class in a block (never candidates);
- arrow, method, getter, generator, async and nested function hosts;
- a directive-strict function, which gets no candidate and keeps the duplicate error.

Two expectations of mine were wrong at first (`for (var g…)` ends as a number, the class constructor is strict); I fixed them before the final run.

## 3. Suite and commands
All ran as `SLOT_TIMEOUT=30m cargo nextest run --locked …`.

| Run | Filter | Result |
|---|---|---|
| point 6, the whole main binary | `-p swell --test main`, `not test(adversary_)` | 2407 run, 2404 passed, 3 failed |
| unmutated baseline | `-p swell -p swell-compiler -p swell-syntax`, filter `block_function \| annex_b \| adversary_ \| package(swell-compiler) \| early` | 100 run, 92 passed, 8 failed: the 2 known swell-syntax `sources::` reds plus my 6 |

- The 3 reds in the whole run are exactly the wave's `source_scan::host_1…`, `builtins_global_this::the_five_new_properties…` and `proxy_shape_traps::for_in_over_ordinary_shapes…`. No other red, and none from the unit's tests.
- Point 7, each new test alone on the node, nextest wall time: 0.09 to 0.16 s in the default mode, 0.02 to 0.04 s with a collection at every safe point (`.cargo/collect-profile.toml`). `adversary_candidate_rule` takes 0.29 s and 0.065 s. The frame and scope tests take 0.017 s and 0.046 s. Nothing is near 1.5 s or 2 s. This is wall time of a single-thread test, because no CPU timing runs on the workstation.
- Point 6, `CALLEE_RISE`: it is the measured quantity, not a hidden bound. The assertion is `assert_eq!(second - first, CALLEE_RISE)` for one callee frame. It rose 16 for the 208→224 frame growth and now 24 for 224→248. No second change is hidden.
- Point 5, `enable_annex_b(u32::MAX)`: I planted a temporary test in `frame.rs` and put it back. It returns Err, with `annex_b` length 0, capacity 0, `charged` 0 and the heap bytes unchanged before and after, so no allocation of the index's size is made.
- Point 5, frame cost: recursion `function r(){d++;r();}` under a memory budget reached depth 21,187 at 8 MiB and 43,497 at 16 MiB. That is 376 bytes per recursion frame.
  - By arithmetic from those two readings, with a base of 422,296 bytes (not measured on the base), 24 fewer bytes would give 46,466 at 16 MiB. The cost is 6.4% of depth.
  - An `Option<Box<Vec<u64>>>` field of 8 bytes would give about 45,445.
  - I did not plant it: it touches 7 constructor and reader sites in 6 files and moves the three pinned sizes (248, 2,072 and 2,480,000) anyway.
- Point 5, `pop_frame` credit and loop steps: `pop_frame` is also covered by the mutants below. The step constant of the loop is pinned by my case and by the golden `block-function-function-code.disasm`.

## 4. Findings
1. **`with` skips the store** (`crates/compiler/src/resolve.rs:2951`, `statement.rs:706`; introduced; reached by any sloppy function or `Function()` body whose block function sits inside a `with` body). The draft steps are `funcEnv.SetMutableBinding(funcName, funcObj, false)` on the function's VariableEnvironment, so no `with` object takes it. The resolver turns a `with` between the block and the `var` into a name lookup (`by_name`, `Binding::Dynamic`), and `annex_b_copy` then emits nothing. The `with` already counts as an environment hop there, so a static `SetLocal` or `SetEnv { hops, slot }` is computable. The fix is to not set `by_name` for `Kind::With` on `Site::AnnexB` sites.
2. **`arguments` is dropped, not only not created** (`resolve.rs:2567`; introduced; reached by an arrow function or a function that declares a top-level `function arguments`).
   - The draft says only creation of the binding is skipped for `arguments`; the store at evaluation still happens. Both rows above show the unit skipping it.
   - The pinned draft and the pinned test262 `block-decl-func-skip-arguments.js` disagree on the case where an arguments object is bound. The draft's `paramNames` excludes `arguments`; the test's info clause appends it. The unit follows test262 there (`"object"`, a row of mine passes). That choice is fine; the other two cases are wrong under either text.
3. **Mutant that survives: `enable_annex_b` charging nothing** (`interp/mod.rs:272`, removing `charge_bytes(bytes)`; introduced). The frame test asserts `top.charged == 16`, which the frame's own counter still gives. No unit test reads the heap accounting around the call. The suite stays green: 92 passed, with the 8 red being the known swell-syntax pair and my 6. Nothing else calls the function. A test needs to check `heap_bytes()` before and after `enable_annex_b(70)`, or a memory budget just under 16 bytes.
4. **The hop count is pinned by one incidental test** (`statement.rs:705`; introduced). With `SetEnv` one hop short, only `block_functions::a_block_function_is_callable_before_its_declaration_in_the_block` and my `adversary_time_of_the_store` / `adversary_candidate_rule` rows fail. The goldens have no captured `var` in function code, and the unit's own captured-`var` case does not kill it. A golden or test with three scopes between (my `peek` rows) would pin it.
5. **Frame size** (`interp/frame.rs:237`; judgement note). The `Vec<u64>` field costs every recursion frame 24 bytes (6.4% of recursion depth) for a field only script and eval frames will use, and nothing sets it yet.

## 5. Mutants (planted, run against the unit's tests, put back)
Test262 is not run (forbidden).

| # | Mutant | Killed by |
|---|---|---|
| 1 | ignore an enclosing `let` | `scope::tests::annex_b_candidates…`, `block_functions::a_block_function_does_not_hoist…` |
| 2 | ignore a pattern `catch` parameter | the same two tests |
| 3 | simple `catch` parameter blocks | `scope::tests::annex_b_candidates…`, `block_functions::a_non_strict_block_function_is_assigned…` |
| 4 | copy at block entry | `compile::disassembly_matches_for_each_source`, `a_non_strict_block_function_is_assigned…` |
| 5 | swapped read and write | `compile::disassembly…`, `frame::tests::annex_b_store…`, 13 `block_functions` tests |
| 6 | `Pop` dropped | `compile::disassembly…`, `a_block_function_is_callable_before…` (`Terminated(EngineFault)` in a `try`/`finally`; no stack-growth test) |
| 7 | `SetEnv` one hop less | `a_block_function_is_callable_before…` only (finding 4) |
| 8 | duplicate with `let` accepted | `a_block_may_declare_a_function_twice…`, `using_places::early_errors` |
| 9 | duplicate in strict code accepted | `a_block_may_declare_a_function_twice…`; my row for a directive-strict function also fails |
| 10 | `enable_annex_b` charges nothing | none: survives (finding 3) |
| 11 | `pop_frame` does not credit | killed by dozens of accounting tests when run against all of `-p swell` (`generators::a_suspended_frame_is_charged…`, `interp::loop_tests::an_operand_stack_that_grows…`, …); the narrow filter alone does not see it |
| 12 | `AnnexBStore` always writes the global object | `frame::tests::annex_b_store_writes_the_variable_environment…` |

None is killed only by test262.

## 6. Attacked and not broken
- Candidate rule: every row of the item 2 list that I ran matches the draft (sections 2 and 4).
- Time of the store: an assignment before the place, loops, an unreached `break`, three-scope captured `var`, duplicates (2, 2, 2, 2) and a three-way duplicate.
- Script, eval and `Function`: the answers match the base's tests, with and without a global `var`, `let` or non-configurable `g`.
- The `Function` constructor hoists as function code.
- Direct `eval` in a function, a self-named function expression, and parameters with default expressions or `eval`.

Not attacked: labelled functions inside blocks, module code, class static blocks, and async results read through a promise (I read them only through a synchronous side effect). Also untouched: the test262 part run, the realm-sizes lane, and the 8-byte field (analysed, not planted).

## 7. Paths written outside the worktree
Only the `adversary-1/` directory above: `run1.log`, `run2.log`, `run3.log`, `mutant-*.log/.summary/.exp`, `wide-m11.*`, `full-main.log`, `probe-u32max.log`, `cpu.log`, `cpu.sh`, `mutant.sh`, `mutant-wide.sh`, and `orig/` (saved originals).

```findings
- file: crates/compiler/src/resolve.rs
  line: 2951
  category: acceptance
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'a with body between a block function and its var turns the site into a name lookup so the copy is skipped, where the draft stores into the function VariableEnvironment (with ({}) { { function g(){} } } then typeof g gives undefined, draft function); the hop count already exists so a static SetLocal or SetEnv fits'
- file: crates/compiler/src/resolve.rs
  line: 2567
  category: acceptance
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'a candidate named arguments is dropped whole, but the draft skips only the creation and still stores at evaluation, so in an arrow or a function with a top-level function arguments the store is lost (typeof arguments gives object, draft function; arguments() gives 2, draft 1)'
- file: crates/swell/src/interp/mod.rs
  line: 272
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'the mutant that removes the charge in enable_annex_b survives every test (the frame test reads the frame counter, not the heap accounting), so it needs a test of heap_bytes or a budget around the call'
- file: crates/compiler/src/statement.rs
  line: 705
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'SetEnv with one hop less is killed by one incidental test only, because no golden or unit test holds a captured var of function code with scopes between'
- file: crates/swell/src/interp/frame.rs
  line: 237
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'the 24-byte Vec field costs every recursion frame 376 to 352 bytes (6.4 percent of depth under a memory budget, from the arithmetic) for a field no code sets yet, where an 8-byte Option of a Box would cost a third of that'
```
