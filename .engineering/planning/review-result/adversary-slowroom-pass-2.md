---
format: aep.planning-md/3
id: review-result:adversary-slowroom-pass-2
kind: review-result
status: active
title: 'Adversary pass 2 on the unit slowroom: red, 8 cases, none failing, 5 findings, 1 mutant the unit''s tests miss'
relations:
- reviews: story:slow-test262-keeps-room-under-its-bound-on-the-slower-runner
revision: 1
---
Adversary pass 2 on the unit slowroom of wave big-3, on impl/slowroom at 69f24f02 (both parts and correction 1), 2026-11-29.
The adversary's own report follows as it was given.

```
unit: slowroom (pass 2, head 69f24f02 on impl/slowroom)
verdict: red
cases: executed 60→68, red 0
origin: introduced 5, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave3/slowroom/adversary-2/ (scripts, logs, file copies)
needs-coordinator: yes
```

The plain `PutIndex`, the entry rule and the paired regexp entries hold. I found no input where any of them answers differently from the dispatch or from the fused loop switched off. The verdict is red for two reasons:
- **P3 is not equivalent.** The unit called it equivalent, and none of the unit's tests catch it.
- **The yardstick misreads.** It reads a slowdown of the engine as a speed-up. Near the bound, the load decides the answer.

## Findings

1. **P3 (the safe point moved behind the plain loop) is not equivalent.** Introduced.
   - The plain loop allocates nothing, but a stretch can drop the last reference to an object: a `SetLocal` written over it, or a `PutIndex` stored over it in place. A collection after the stretch then frees what a collection before it keeps.
   - Planted on the head, P3 passes all 23 of the unit's plain-loop tests.
   - It fails `adversary2_a_collection_due_before_a_stretch_that_drops_an_object` at a trigger of 2321 bytes: live 301787 against 302747, heap 414646 against 415158 (`m-P3-safe-point-behind-the-loop-default.log`).
   - It also fails two other new cases: the frozen-arrays one and the entry-by-kind one.
2. **The yardstick cannot see a slowdown of the engine; the line moves the wrong way.** Introduced.
   - I planted a spin of 48 rounds per dispatched instruction and ran two whole counts.
   - Count CPU went from 612.8 to 738.0 s (+20.4 %), wall from 172.6 to 210.5 s.
   - A run of the script went from 0.4451 to 0.7435 s (+67 %), because the script runs the same engine.
   - So the ratio fell from 1376.8 to 992.6.
   - Fixed work that would see it is work the code under test does not run: the same script run by a release CLI built once from a pinned commit (for example 286cc708), or a fixed workload of a system tool.
3. **Near the bound, the load decides.** Introduced.
   - By the readings' own numbers, code the forge would read at 590 s reads 1990.7 × 590 / 624 = 1882.2 at low load, which passes.
   - At high load it reads 2146.4 × 590 / 624 = 2029.4 against the bound 1914.1, which is refused.
   - At high load the line refuses everything the forge reads above 556.5 s.
   - The head's own readings now span 1253.2 to 1485.9, an 18.6 % spread; my unplanted count read 1376.8.
4. **The planted script misses three mutants of `slow-yardstick-check`.** Introduced.
   - Caught: the comparison turned, "not read" printed for a whole reading, and the missing file passed (each "gate-selftest: 0 passed, 1 failed").
   - Survived (each "gate-selftest: 1 passed, 0 failed"):
     - the rounding dropped;
     - a 5-field reading accepted;
     - the check of the bound removed, so a bound of `abc` is accepted.
5. **A failing run of the yardstick script passes the check.** Introduced.
   - `slow-yardstick.sh` writes "not read: a run of … exited 1", and `slow-yardstick-check` prints "no bound decides" and exits 0.
   - A run that throws is an engine defect, not something the machine cannot read (probe with `/bin/false` as the CLI).

## Pass-1 findings
1. Entry cost (`dispatch.rs:66`): closed by the ruling's two readings. Idle calls are 300 of 921 against 13,977 of 17,636, and the paired median is 0.997, inside the copy's 0.864 to 1.225. I read `pair-aa-2.log` and did not run it again.
2. The collect-mode CPU of `the_plain_loop_runs_what_the_dispatch_runs`: closed. The module is compiled out in that mode, and the collect test asserts that the loop ran nothing.
3. P12 (the high water of a push): closed. On the head it fails `a_push_on_a_full_operand_stack_at_every_depth` and 8 others.
4. P5 and P13: closed. Both fail the push test on the head.
5. P3: **open in a new form** (finding 1 above).
6. P6: closed. It fails `uninitialized_slots_at_every_step` on the head.
7. P4: closed. It fails `the_kept_stack_full_during_a_plain_stretch`. The guard of the put (P4b) fails `a_put_with_no_room_on_the_kept_stack_is_handed_to_the_dispatch`.

## The points of the order

**1. The taken-over cases.**
- No assertion was weakened, no count cut, no shape dropped. `operators.rs` and `budgets.rs` differ only by format and renames; `budgets.rs` gained one row.
- In `plain.rs`, all 11 scripts gained stores into Arrays. `every_path` (plain steps, stores and lone instructions each over 0) replaced `plain_steps > 0`. The kept-stack test gained a sweep at every step and a sort.
- The only cut is the collect-mode run: the plain cases are compiled out in that mode. No mutant of the plain loop can act there, because it runs nothing. X1 to X9 all pass in collect mode ("7 tests run: 7 passed").
- Never entering the plain loop (`plain.rs:100`, `if true {`) fails 23 of 23 plain-loop tests.

**2.** Covered in the two sections above.

**3. The plain `PutIndex`.**
- I found no difference. It and `array_set_index` share the kind check, the walk and the length read.
- The step bound `limit - steps - 1` matches `step()` followed by the per-hop `charge_steps(1)`.
- The dispatch's `keep` uses room, so the kept stack's room is unchanged.
- Mutants, each failing my cases and the unit's put tests:
  - X1, the walk's steps not charged;
  - X2, the bound without its `- 1`;
  - X4, the length not raised;
  - X5, the room check off by one;
  - X8, the walk bound plus one.
- X6, a non-extensible receiver taken: fails `a_put_into_the_room…` and my frozen-arrays case.
- X3 does not apply: the storage keeps no count of elements.

**4. The entry rule.** No difference with the loop on and off, at every step. X7 (entering with no plain instruction after it) changes no behaviour: only the idle-count test fails, through its counter.

**5. The paired regexp entries.**
- No difference from the fused loop switched off over 16 rows, at every grant and at every charge (one byte short and at it).
- R1 (pair counted once), R2 (`count()` answers 1), R4 (pair popped half) and R5 (Resume at another position) each fail 4 budgets tests.
- R3 (the `current.start == pos` check dropped) passes everything. By reading it is equivalent: `Repeat` is only reached after `RepeatInit` or `RepeatTail`, which set start to pos.
- No host can read a count of entries. Only the test field `FusedSearch.paired` holds one.

**6. The interrupt test.**
- With the plain store ignoring the interrupt (X9), it fails in the default mode: "3,0" against "2,undefined".
- It passes in collect mode, where the loop never runs, so it cannot fail there.
- The route is a host's: a clock hook calling `InterruptHandle::interrupt`. The test ends where the dispatch's walk charge ends the run (no store is made). It does not compare steps against the loop switched off.
- CPU: 0.00 / 0.00 / 0.00 s in the default mode (under one 10 ms tick), 0.04 / 0.04 / 0.04 s in collect mode.

**7. The local catch.**
- (a) Finding 2.
- (b) Building the release CLI on top of the runner takes 20.9 to 23.4 s of CPU and 16.3 to 17.0 s of wall. One reading was 31.3 s of CPU and 29.1 s of wall, so 6 of 7 readings are under 30 s and this is not a finding by the order's rule.
  - No other part of the lane builds that binary; `test262.yml:118` is the only build.
  - The runner embeds the same engine and could run the script itself.
- (c) Spread:
  - A single run of the script spans 0.43 to 0.96 s within one reading; run means span 0.5595 to 0.7543 s across readings.
  - The loop samples one run every 4.6 to 4.9 s, about 9 to 15 % of the count's wall time, spread over the whole run.
  - The 590 s case is finding 3.
- (d) Mutants of the check: finding 4.
  - The loop does not keep running when the count is killed: the reading is written and the script exits 143.
  - When the script itself is killed with -9, its loop ends within 7 s; the count runs on as an orphan.
  - A count that ends before any run still counts the run that had started.
  - A path with a space works.

## Cases added (uncommitted)
- `crates/swell/src/interp/plain.rs`: the constant `ADVERSARY2_PUTS` (11 scripts) and 7 tests:
  - `adversary2_puts_on_frozen_sealed_and_fixed_arrays_at_every_step`
  - `adversary2_puts_past_accessors_and_indices_of_the_prototypes_at_every_step`
  - `adversary2_puts_on_exotic_chains_and_receivers_at_every_step`
  - `adversary2_puts_at_keys_and_chains_at_every_step`
  - `adversary2_stores_at_the_end_at_every_fill_byte_and_collection`
  - `adversary2_a_collection_due_before_a_stretch_that_drops_an_object`
  - `adversary2_the_entry_by_kind_at_every_step`
- `crates/regexp/tests/budgets.rs`: the helper `adversary2_search` and the test `adversary2_paired_entries_at_every_grant_and_byte`.
- CPU of the new cases, lowest of three in the default mode: 0.51 to 0.82 s.

## Commands
- Filters, default mode: "68 tests run: 68 passed, 2415 skipped", exit 0 (`SLOT_TIMEOUT=30m`).
- Filters, collect mode: "7 tests run: 7 passed, 2342 skipped", exit 0.
- `swell-regexp`: "80 tests run: 80 passed, 0 skipped", exit 0.
- `cargo fmt --all -- --check`: exit 0.
- `grep -ci adversary` on the three files: 0, 0, 0 at the head; 17, 0, 9 with my cases.
- `git diff --name-only c89a51a9..69f24f02`: 18 files, no `.py`, no added `unsafe`, no manifest or lock changed.
- CPU alone, lowest of three readings in one pool job:
  - default mode: `a_put_into_the_room…` 0.81 s, `a_collection_due_inside…` 0.68 s, `the_kept_stack_full…` 0.65 s (one reading);
  - collect mode: the collect test 0.26 s; operators tests 0.00 to 0.02 s;
  - all under 1.125 s and 1.5 s.
- Whole counts: spin 0 read 1376.8, load 11.27 before and 7.37 after; spin 48 read 992.6, load 6.62 before and 11.18 after.
- Mutants: everything listed above, plus X0 (loop never entered), P3, P4, P4b, P5, P6, P12 and P13. Each was planted alone and the file put back; the tree has only my two files changed.

## Not attacked
- An Array of another realm.
- The plain put rooting a value across a collection in collect mode: the loop runs nothing there.
- The regexp against a build of `c89a51a9`: I compared the fused loop on and off at the head instead.
- The paired reading (b), not run again.
- `check-runner`, `task slow`, the stack lane and the forge.

```findings
- file: crates/swell/src/interp/dispatch.rs
  line: 71
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'Moving the safe point behind the plain loop (P3, called equivalent) passes every test of the unit; a stretch that drops the last reference to an object lets the later collection free it, and adversary2_a_collection_due_before_a_stretch_that_drops_an_object fails: live 301787 against 302747 at a trigger of 2321 bytes.'
- file: taskfiles/slow-yardstick.js
  line: 1
  category: judgement
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: A spin of 48 rounds per dispatched instruction grew the count from 612.8 to 738.0 CPU s (+20.4 %) and a run of the script by 67 %, so the line fell from 1376.8 to 992.6; the fixed work runs the code under test and cannot see a slowdown of the engine.
- file: taskfiles/gate-time.yml
  line: 405
  category: judgement
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Code the forge would read at 590 s reads 1882.2 at low load and 2029.4 at high load against the bound 1914.1, by the readings 1990.7 and 2146.4 of 286cc708; at high load the line refuses all code the forge reads above 556.5 s.
- file: tests/gate/slow-yardstick-refuses-a-test262-run-over-its-bound.sh
  line: 1
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The planted script still passes with the rounding of the ratio dropped, with a reading of 5 fields accepted and with the check of the bound removed (a bound of abc accepted); it catches the turned comparison, not read for a whole reading and the missing file.
- file: taskfiles/slow-yardstick.sh
  line: 52
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: A run of the yardstick script that exits non-zero gives a reading of not read, and slow-yardstick-check passes it as a reading the machine cannot make, so a defect that breaks the script turns the line off.
```
