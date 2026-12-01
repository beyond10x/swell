---
format: aep.planning-md/3
id: review-result:adversary-slowroom-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit slowroom: red, 15 cases, none failing, 7 findings, 6 mutants the unit''s tests miss'
relations:
- reviews: story:slow-test262-keeps-room-under-its-bound-on-the-slower-runner
revision: 1
---
Adversary pass 1 on the unit slowroom of wave big-3, on impl/slowroom at c89a51a9 (the unit's first part), 2026-11-29.
The adversary's own report follows as it was given.

```
unit: slowroom
verdict: red
cases: executed 26→41, red 0
origin: introduced 7, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave3/slowroom/adversary-1/ (scripts, logs, file copies)
needs-coordinator: yes
```

I found no input where a new path answers differently from the path before it. Every run compared equal: answer, thrown error, step count, heap reading, high water, live reading, number of collections, the kept stack's room, and the budget's call log. The red verdict comes from the plain loop's cost on code it does not help (more than the 2 % the brief allows), one of the unit's tests running over the CPU cap in the collect mode, and mutants the unit's tests miss.

**Findings**
1. **The plain loop's cost (introduced, `crates/swell/src/interp/dispatch.rs:66`).** I timed head against head with the `run_plain()` call removed, on the build node. The script was calls and property reads in a loop. Head took 7.45 / 7.44 / 7.47 CPU s and the build without the call took 7.02 / 7.16 / 7.14: median ratio **1.043**. Against the `16e5e396` base binary the ratio is 1.070, but that base includes 154 other commits. This matches the unit's own "other slices 500.4 → 513.7 s". It is reached by every instruction the dispatch runs.
2. **The unit's plain test is over the CPU cap in the collect mode (introduced, `plain.rs:306`).** `the_plain_loop_runs_what_the_dispatch_runs` read 2.57 / 2.54 / 3.60 s, then 3.84 / 2.86 / 2.43 s in a second job (load 24 to 36). The lowest, 2.43 s, is over the 1.5 s finding mark and the brief's 2 s cap. The unit reported 0.31 s. In the default mode it reads 0.49 to 0.75 s.
3. **The full-stack test misses the defect it is named for (introduced, `plain.rs:341`).** Mutant P12 (`Number` pushed with no room) passes `a_full_operand_stack_is_grown_by_the_dispatch`: the growth charge is given back when the frame pops, so the heap reading at the end is equal either way. My case `adversary_a_push_on_a_full_operand_stack_at_every_depth` catches it through the high water.
4. **Room ignored for `Dup` or `GetLocal` (P5, P13) passes the unit's tests (introduced, `plain.rs:101` and `plain.rs:135`).** The same push case catches both.
5. **A due collection not read (P3) passes the unit's tests (introduced, `plain.rs:60`).** `adversary_a_collection_due_inside_a_loop_at_every_step` catches it: the number of collections differs at some step budgets.
6. **`SetLocalChecked` writing an uninitialized slot (P6) passes the unit's tests (introduced, `plain.rs:120`).** With this defect a write to a `let` before its declaration silently succeeds. `adversary_uninitialized_slots_at_every_step` catches it (`try { if (i) { x = 5; } let x = 1; ... }`).
7. **`kept_full` ignored (P4) passes every case, mine included (introduced, `plain.rs:64` and `plain.rs:171`).** A throwaway plant that panics at that hand-back showed that 13 swell tests reach it. No reading I tried differs (outcome, steps, heap, high water, live reading, kept room), including a sort whose comparator runs with the kept stack full and sorts again inside. The guard is either never observable or needs a case I did not find.

**Mutants** (each planted alone, its file put back, `git diff` shows additions only; "unit" = the unit's tests)

| Mutant | Unit | With my cases |
|---|---|---|
| P1 step counted before hand-back | caught (both plain tests) | caught |
| P2 dropped roots not released | survives | survives: equivalent (`safe_point` releases them before any collection) |
| P3 due collection not read | survives | caught |
| P4 kept_full ignored | survives | survives |
| P5 room ignored for Dup | survives | caught |
| P6 SetLocalChecked writes uninitialized slot | survives | caught |
| P7 LoopJump does not read interrupt | survives the 3 filters | see below |
| P8 GtEq as Gt | caught (the_plain_loop) | caught |
| P9 StrictNotEq false for two NaN | caught (the_plain_loop) | caught |
| P10 JumpIfFalse jumps on true | caught (both) | caught |
| P11 Decrement adds | caught (the_plain_loop) | caught |
| P12 room ignored for Number | survives | caught |
| P13 room ignored for GetLocal | survives | caught |
| C1 hold_as_reserved not called | caught (concatenation_holds_a_buffer…) | caught |
| C2 hold of u8 | caught (concatenation_holds_a_buffer…) | caught |
| C3 charge kept until the String is made | caught (concatenation_holds_a_buffer…) | caught |
| C4 Latin-1 when only the left is | caught (a_concatenation_is_the_string…) | caught |
| C5 right copied before left | caught (a_concatenation_is_the_string…) | caught |
| M1 Resume pushed after the class is read | caught (a_fused_loop…) | caught |
| M2 property steps not charged | caught (a_fused_loop…) | mine misses it: my classes have one property each, so there is nothing to charge |
| M3 empty-iteration check dropped | survives | survives: equivalent (a Class always moves the position) |
| M4 counter not written | caught | caught |
| M5 lazy loop fused | caught | caught |
| M6 bounded loop fused | caught | caught |

P7 is caught outside the three filters by `interrupt::host_90_interrupt_from_another_thread_ends_the_loop` (only by nextest's 60 s timeout) and `exponentiation::an_interrupt_from_another_thread_ends_a_loop_of_the_operator`. A lib case for it needs a second thread. My first version did that and failed `source_scan::host_1_forbid_unsafe_no_outside_package_no_thread_spawn`, so I removed it.

**The old concatenation planted back.** With the old `concatenate` body put back, my printing case gave the same 46 lines as head. It covers every kind of String pair, a surrogate split across the join, lengths 1, 15, 16, 17 and 40, and the `string_length` limit at 39, 40 and 41. It checks `===`, the property-key atom, the form of the record, and every byte of the memory budget for 6 pairs. After each refusal the bytes are unchanged and the agent concatenates again. The unit's concatenation tests pass on the old body too (14 of 14). `hold_as_reserved` charges what `reserve_vec` charges for 0, 1, 15, 16, 17 and 1,000 units, and when the doubled size is refused but the exact size fits.

**Instruction by instruction (point 1).** Each plain arm matches its dispatch arm for the operands it accepts:
- `SetLocal` keeps the value on top, as `set_local` does.
- `SetLocalChecked` is only compiled for a `let`. A `const` gets `AssignConstLocal`, a function's own name `AssignImmutable`.
- `GetLocalChecked` of any slot that is not a value is handed back; the dispatch throws or faults.
- Increment, Decrement and the comparisons are IEEE arithmetic, the same as the dispatch for 2^53, -0, NaN and the infinities.
- `JumpIf*` handles only a Boolean and pops it, as `jump_if` does.
- `Dup` and `Pop` of an entry that is not a value are handed back.
- The dispatch has no counter, hook, trace or completion value for these arms.

The fused loop asks the budget for the same steps, pushes and counter writes in the same order as `Repeat`/`Class`/`RepeatTail`.

**Collect mode (point 3).** In the default mode the plain arms run Number operands. The dispatch arms only see them on a hand-back, or in lib tests with `plain_loop` off. In the collect mode the dispatch runs everything, and the full collect-mode suite would show a defect in a dispatch arm. The plain arms are only tested in the default mode, which is the mode the release test262 runs use.

**Callers of `concatenate` (point 5).** There is one, `apply_string_or_numeric_binary_operator`, plus two calls in tests. Nothing is kept across the call and it has no safe point inside, so the new path invalidates nothing.

**Cases added** (uncommitted, all pass in both modes):
- `crates/swell/src/interp/plain.rs` — 12 cases. Each `…at_every_step` case runs two agents, plain loop on and off, ends a run at every step budget from 0 to past the end, and runs a second entry on the same agent after each:
  - `adversary_numbers_at_the_edges_at_every_step`
  - `adversary_captured_slots_at_every_step`
  - `adversary_mapped_arguments_at_every_step`
  - `adversary_suspended_loops_at_every_step`
  - `adversary_jumps_at_every_step`
  - `adversary_uninitialized_slots_at_every_step`
  - `adversary_loops_in_script_and_eval_code_at_every_step`
  - `adversary_loops_in_static_blocks_parameters_eval_and_with_at_every_step`
  - `adversary_recursion_to_the_frame_limit_at_every_step`
  - `adversary_a_collection_due_inside_a_loop_at_every_step`
  - `adversary_a_push_on_a_full_operand_stack_at_every_depth`
  - `adversary_the_kept_stack_full_during_a_plain_stretch`
- `crates/swell/src/ops/operators.rs`:
  - `adversary_concatenation_readings_print`
  - `adversary_hold_as_reserved_charges_what_reserve_vec_charges`
- `crates/regexp/tests/budgets.rs`:
  - `adversary_fused_loops_ask_what_their_instructions_ask_at_every_grant_and_byte` (34 rows, every step grant and every memory budget at each charge boundary)

CPU alone, slowest of my cases: default 0.58 s, collect 0.99 s. The kept-stack case read 7.66 s in the collect mode before I trimmed it; it now reads 0.62 to 0.72 s.

**Commands and result lines** (build node, `SLOT_TIMEOUT=30m`/`slot --timeout`, one job at a time; logs in the work directory)
- perf-loop, head against the base binary: `head 7.62 base 7.12 ratio 1.070`. Head against head without `run_plain`: `head 7.45 base 7.14 ratio 1.043`.
- swell filter, default: `28 tests run: 28 passed, 297 skipped`. Same, `--features collect-every-safe-point`: `28 tests run: 28 passed, 293 skipped`.
- swell-regexp budgets filter: `13 tests run: 13 passed, 65 skipped`.
- `cargo nextest run --locked -p swell --lib`: default `325 tests run: 325 passed`; collect `321 tests run: 321 passed`.
- `cargo fmt --all -- --check`: exit 0.
- `git diff --name-only 4d04d8c5..HEAD`: 11 files. Lines adding `unsafe`: 0. Manifest changes: 0. Diff of `expected.txt`: 0 lines.
- CPU, lowest of 3 readings: the_plain_loop 0.49 default / 2.43 collect; a_full_operand_stack 0.00 / 0.08; concatenation_holds 0.01 / 0.01; a_concatenation_is 0.00 / 0.00; a_fused_loop (regexp, no collect mode) 0.07.
- Mutant jobs: 13 + 5 + 6 plants, plus P7 against the integration tests: `2 tests run: 0 passed, 1 failed, 1 timed out`.
- Old concatenation planted back: `the printed lines are the same` (46 lines).
- Reachability plant for P4 over `-p swell`: 13 tests reach the hand-back.

**Not attacked**
- A loop in module code: the lib tests have no module loader.
- The interrupt set in the middle of a plain stretch inside a lib test: the source scan forbids the thread it needs.
- A root dropped by a host function between two plain stretches: argued equivalent, not run.
- Memory-budget sweeps of the plain-loop scripts: I compared high water only.
- The fused loop through the engine's RegExp objects: only through `search_fused`.
- A pair split by `lastIndex` through the engine: only through the search's start index.

```findings
- file: crates/swell/src/interp/dispatch.rs
  line: 66
  category: judgement
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Entering run_plain before every dispatched instruction makes a calls-and-property-reads loop 4.3 % slower in CPU seconds than the same head without the call (median of 3 paired rounds 7.45 against 7.14 s), over the 2 % mark.
- file: crates/swell/src/interp/plain.rs
  line: 306
  category: acceptance
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: the_plain_loop_runs_what_the_dispatch_runs takes at least 2.43 CPU s alone in the collect-every-safe-point mode (six readings 2.43 to 3.84 s), over the 1.5 s mark and the 2 s bound, against the 0.31 s the unit reported.
- file: crates/swell/src/interp/plain.rs
  line: 341
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: a_full_operand_stack_is_grown_by_the_dispatch passes with Number pushed into a full stack uncharged, because the frame credits its growth on return and the end reading is equal; only the high water during the entry shows it.
- file: crates/swell/src/interp/plain.rs
  line: 135
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Dropping the room check of Dup or of GetLocal and GetLocalChecked passes every test of the unit; adversary_a_push_on_a_full_operand_stack_at_every_depth now catches both.
- file: crates/swell/src/interp/plain.rs
  line: 60
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Running the plain loop while a collection is due passes every test of the unit; adversary_a_collection_due_inside_a_loop_at_every_step now catches it through the collection count at some step budgets.
- file: crates/swell/src/interp/plain.rs
  line: 120
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Letting SetLocalChecked write an uninitialized slot, so a write to a let before its declaration silently succeeds, passes every test of the unit; adversary_uninitialized_slots_at_every_step now catches it.
- file: crates/swell/src/interp/plain.rs
  line: 171
  category: mutant
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: Ignoring kept_full passes every case including the adversary ones although 13 swell tests reach that hand-back, so the guard is either unobservable or still lacks a case that shows the kept stack's room.
```
