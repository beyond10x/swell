---
format: aep.planning-md/3
id: review-result:adversary-millions-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit millions: the flat list holds in every attack; a nested list of the same length ends in the memory budget, as on the base; one mutant passed the tests; corrected'
relations:
- reviews: story:a-script-of-millions-of-statements-fits-the-memory-budget
revision: 1
---
Adversary pass 1 on the unit millions of wave big-4, on impl/millions at f2f797a7 (before the correction 04e5f0f3), 2026-11-30.
The adversary's own report follows as it was given.

unit: millions
verdict: red
cases: executed 366→384, red 6
origin: introduced 0, pre-existing 6, undecided 0
wrote-outside-worktree: `<scratch>/wave4/millions/adversary-1/` (scripts, logs, base outputs)
needs-coordinator: yes

The coordinator has to decide whether lists nested in a block, function body, arrow body, `case` clause, static block or `try` block are inside the story's claim. The story's flat-script claim held in every attack. The six red cases are all nested lists, and they fail the same way at base `715be40c`, so none is introduced by the unit.

Two deviations from the brief:
- The bytes measurement ran locally under `nice`, not inside one pool job. The org rule says scripts that measure start without `slot`.
- I ran the suites in separate pool jobs, one at a time.

## Diff stat

`git --no-pager diff --stat` shows only the three generated registrations:
```
 crates/compiler/tests/main.rs | 1 +
 crates/swell/tests/main.rs    | 2 ++
 crates/syntax/tests/main.rs   | 1 +
 3 files changed, 4 insertions(+)
```
`git status --short` shows only those three files, plus my untracked cases:
- `crates/syntax/tests/adversary_order.rs` and `adversary_order.expected`
- `crates/compiler/tests/adversary_order.rs` and the `adversary_order/` directory (23 base `.disasm` files)
- `crates/swell/tests/adversary_millions.rs` and `adversary_steps/` (11 `.js` files)

No implementation file is modified. Every mutant was restored, and a `git status --short` after the mutant runs showed the same list.

## Cases added

All 19 are `adversary_*`. 18 run by default and 1 is `#[ignore]`d. The captured outputs are in `$W/final-1.txt`, `$W/refuse-1.txt` and `$W/refuse-2.txt`, where `$W` is the scratch directory listed above.

**Red at head (6), each run alone first.** The file is `crates/swell/tests/adversary_millions.rs`, and the panic is at line 33, where the outcome is compared with `Outcome::Normal("undefined")`. Each is 65,535 empty blocks inside one context, in the unit's room of `ROOM = 5_243_904` beyond the realm.
- `adversary_a_list_in_a_block_is_charged_like_the_flat_list`
- `adversary_a_list_in_a_function_body_is_charged_like_the_flat_list`
- `adversary_a_list_in_an_arrow_body_is_charged_like_the_flat_list`
- `adversary_a_list_in_a_case_clause_is_charged_like_the_flat_list`
- `adversary_a_list_in_a_static_block_is_charged_like_the_flat_list`
- `adversary_a_list_in_a_try_block_is_charged_like_the_flat_list`

The failure is `Terminated(MemoryBudget)` where `Normal("undefined")` is expected, in 0.09 to 0.14 s each. The sites that push one entry per statement of a nested list, by reading:
- `crates/syntax/src/early.rs:982`, `:1086`, `:1449` and `:412`
- `crates/syntax/src/scope.rs:366` and `:434`, through `push_body` at `:305-312` (2 entries per statement)

I did not isolate which of these alone ends the run.

**Green at head (13).**
- Syntax (7):
  - `adversary_early_errors_of_a_list_come_in_the_bases_order`: 119 sources, each also run padded, compared with answers from the base.
  - `adversary_the_table_of_sources_has_second_errors`
  - `adversary_the_statement_node_is_56_bytes`
  - `adversary_every_refusal_ends_in_a_stop_and_credits_everything`
  - `adversary_every_interrupt_in_a_long_list_ends_in_a_stop`
  - `adversary_charged_bytes_of_the_boxed_statements_are_the_trees`
  - `adversary_a_refusal_in_a_boxed_statement_credits_everything`
- Compiler (3):
  - `adversary_compiled_code_of_a_list_is_the_bases`: 23 disassemblies.
  - `adversary_a_long_flat_list_compiles_to_the_bases_shape`
  - `adversary_the_compile_step_of_a_flat_list_holds_a_bounded_number_of_bytes`: a peak bound of 4,096 bytes. Head holds 539. Mutant M1 holds 1,048,923 (16 per block) and the case goes red (`adversary_order.rs:231`).
- Swell (3):
  - `adversary_step_counts_of_lists_are_the_bases`: 11 scripts, pinned to the base's step counts.
  - `adversary_a_refused_compile_leaves_the_agent_at_its_base`: 40 statements, every 128 bytes of room, 2.9 s wall.
  - `adversary_a_refused_compile_of_200_statements_at_every_64_bytes`: `#[ignore]`d. It is the brief's 200-statement measurement and passes in 22.8 s wall, over the 5 s mark, so run it alone.

In the refused-compile step sweep, the heap after a step-ended run is not the base's. A count of 0 steps leaves 399,950 bytes against 398,158 for a fresh realm. The figure is the same at base and at head (`refuse-1.txt`), so it is not the unit's. It is the globals of the part of the script that ran. The step phase therefore asserts only that the agent stays Alive.

## Suite runs, verbatim

Default mode, from `suite-1.txt`:
```
cargo nextest run --locked -p swell-syntax -p swell-compiler
     Summary [  17.207s] 228 tests run: 228 passed, 0 skipped
cargo nextest run --locked -p swell  (budgets:: | proxy_shape_traps:: | language:: | early_errors | using | adversary_)
     Summary [  11.808s] 156 tests run: 150 passed, 6 failed, 2405 skipped
cargo nextest run --locked -p swell-test262
     Summary [   9.365s] 98 tests run: 98 passed, 0 skipped
```
Collect mode, from `suite-2.txt`. This is the unit's filter without `adversary_`, so my 65,535-block cases do not run under a collect at every safe point.
```
cargo nextest run --locked -p swell --no-fail-fast --features collect-every-safe-point --config .cargo/collect-profile.toml --cargo-profile collect --profile default -E <filter>
     Summary [   4.096s] 145 tests run: 145 passed, 2362 skipped
```

## Findings

**1. A statement list nested in a block, function body, arrow body, case clause, static block or try block holds one entry per statement.**
- Measured: the six cases above. At `ROOM`, which is the unit's flat-list room, the run ends `Terminated(MemoryBudget)`.
- Reaches it: any script or module source, `new Function` body or eval with a very long list inside one of those contexts.
- Origin: pre-existing. The unit changed only the top-list walks. The base pushes the same entries per statement, and its figures are worse.
- The tree covered is flat-list code that is the unit's claim. Nested lists are outside the story text, so the coordinator decides whether they belong to this story or to a follow-up.
- Verdict: CONFIRMED, severity warning.

**2. Nothing in the unit's own suites detects the in-place walk of the resolver (mutant M1).**
- The mutant is `resolve.rs:1183`, pushing the whole list again (`for s in list.iter().rev() { self.work.push(Walk::Stmt(*s)); }`, with the `lists.push` line deleted).
- The unit's swell flat test did not catch it in `mutants-1`. My peak case now does: 1,048,923 bytes against the bound of 4,096.
- Verdict: CONFIRMED, severity note, pre-existing untested path. My case covers it.

**3. `scratch_bytes` omitting the cursors (M9, `resolve.rs:1159`) is not detected.** `settle()` in `crates/compiler/src/lib.rs` re-credits the ledger to the code's capacity on success, so the omission is invisible after a compile. It would show only as an undercharge in the peak. Verdict: INFEASIBLE to detect by a black-box case. Severity note.

**4. Mutants M3 (`early.rs:1260`), M10 (`push_lexical_list` reserving 2) and M12 (`early.rs` `grow` dropped) are equivalent.** I found no observable difference in any case. Verdict: INFEASIBLE, severity note.

**5. The 56-byte `StmtNode` layout is pinned by the flat test only indirectly, through the charge.** My `adversary_the_statement_node_is_56_bytes` pins it directly. Severity note.

## Mutants run

Killed:
- M2: `early.rs:1264`, release of the early stack dropped.
- M4: `resolve.rs:1196`, list entry pushed after the last statement.
- M5: `resolve.rs:1195`, cursor advanced twice.
- M8: `resolve.rs:1197`, wrong cursor popped.
- M11: `lib.rs:1125`, compile-step charge dropped.
- M6a to M6e: each box's `heap_bytes` arm in `crates/syntax/src/ast.rs`.
- M7a and M7b: the for-in conversion credit removed or doubled at `parser/statement.rs:1145`.
- M6 and M7 also went red in the unit's own `ledger::tests::the_charge_covers_the_tree`, and M6b, M7a and M7b also in `using_places::second_peeked_token_is_credited`. My `adversary_charged_bytes_of_the_boxed_statements_are_the_trees` went red on every one of M6a to M7b.

## Attacked and could not break

- The order of early errors, for 119 sources in script, strict, module, eval and `new Function` modes, each also padded. The answers are identical to the base's.
- Compiled code, for 23 disassemblies, including completion values, labels, `try`/`finally`, `switch`, hoisting and classes. All match the base.
- Step counts, for 11 scripts, down to the exact bisected count. All match the base.
- Every memory refusal and every interrupt point of a long list ends in a stop and credits the ledger back to its start.
- A refused compile after each 128-byte room (and each 64-byte room for 200 statements) leaves the agent Alive at the base's heap. The BigInt literals are charged in steps, and the step sweep ends in `StepBudget` with no panic.
- The charge of the boxed `ForStmt`, `ForInStmt`, `TryStmt` and the labels equals the tree. M6 and M7 prove it.

## Not attacked

- Modules with a very long nested list, because they share the sites of finding 1.
- Any run of the whole workspace, `task check`, `task test262`, `task slow` or `task test-realm-sizes`, as the brief forbids.

```findings
- file: crates/syntax/src/early.rs
  line: 982
  category: boundary
  severity: warning
  verdict: CONFIRMED
  origin: pre-existing
  message: 'A statement list nested in a block, function body, arrow body, case clause, static block or try block still puts one entry per statement on the walk stacks (early.rs 982, 1086, 1449, 412; scope.rs 366, 434), so 65,535 empty blocks in such a list end Terminated(MemoryBudget) in the room where the flat list answers (six red adversary_millions cases).'
- file: crates/syntax/src/scope.rs
  line: 305
  category: boundary
  severity: warning
  verdict: CONFIRMED
  origin: pre-existing
  message: 'push_body pushes 2 entries per statement of every body it walks, including nested function bodies, and is one candidate for the red nested-list cases.'
- file: crates/compiler/src/resolve.rs
  line: 1183
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: 'The unit tests did not detect a resolver that pushes the whole list again (mutant M1); the adversary peak case adversary_the_compile_step_of_a_flat_list_holds_a_bounded_number_of_bytes now fails on it with 1,048,923 bytes against 4,096.'
- file: crates/compiler/src/resolve.rs
  line: 1159
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: pre-existing
  message: 'Omitting the cursors from scratch_bytes (M9) is invisible after a compile because settle() re-credits the ledger to the capacity of the code, so no black-box case can detect it.'
- file: crates/syntax/src/early.rs
  line: 1260
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: pre-existing
  message: 'Mutants M3 (stopped test dropped), M10 (push_lexical_list reserving 2) and M12 (early walk grow dropped) change no observable answer in any case.'
```
