---
format: aep.planning-md/3
id: review-result:adversary-bigcore-pass-2
kind: review-result
status: active
title: 'Adversary pass 2 on the unit bigcore: 8 cases, 2 failing, 8 findings, one a panic for a misused radix'
relations:
- reviews: story:swell-num-bigint-core
revision: 1
---
Adversary pass 2 on the unit bigcore of wave big-3, on impl/bigcore at e06733e3 (correction 1, 88a48da6, the design's paragraph after it, and what pass 1 left), 2026-11-28.
The adversary's own report follows as it was given.

unit: bigcore (story:swell-num-bigint-core), worktree swell-impl-bigcore at e06733e3 plus my uncommitted cases
verdict: NEEDS-CHANGE
cases: executed 107→115, red 2
origin: introduced 7 / pre-existing 1 / undecided 0
wrote-outside-worktree: 43 paths, all in <scratch>/wave3/bigcore/adversary-2/
needs-coordinator: finding 7 is in your own lines of engine.md. Finding 8 is in tests outside the story's files.

**1. `git --no-pager diff --stat`**
```
 crates/num/tests/bigint.rs | 739 +++++++++++++++++++++++++++++++++++++++++++++
 1 file changed, 739 insertions(+)
```
`git status --short` shows only ` M crates/num/tests/bigint.rs`.

One deviation, the same as in pass 1. The role procedure says not to mutate files under attack. As your brief orders, I planted the mutants in the tree: each file was saved, mutated, tested and put back, and `cmp` checked it byte for byte after every run.

**The 10 findings of pass 1**
1. Cost functions hang at 2^63: **closed.** The ends test is green at 2^63 and u64::MAX. My sweep below finds no argument over the written step bounds.
2. Overflowing operators: **closed.** The named lines saturate. I read all six library files (2,284 lines) and found no unchecked operator that real lengths can overflow.
3. Padded reading cost: **closed.** The text is read in two calls. A "1" after 99,999 spaces or 100,000 zeros counts what "1" counts.
4. Room kept: **closed.** `room() ≤ result_limbs` holds over every operation, and `try_clone` gives a room equal to the limbs (0 for zero).
5. Add-back charge untested: **closed.** I re-ran T14b. It fails `add_back_steps_searched_digit_by_digit`, `division_corners_of_algorithm_d`, `division_of_10000_pairs_in_all_four_sign_pairs` and my peak case.
6. `scratch_limbs` untested: **closed.** 6 of my 7 accounting mutants are caught. The one that survives is finding 4.
7. `add_bits` upper bound for opposite signs: **closed.** It is now `(0, max)`, and every bound is reached.
8. RangeError list in engine.md: **closed, with a residue** (finding 7).
9. `to_f64` and `cmp_f64` without a counter: **closed.**
10. Choosing each product by its count: **closed**, not taken by your ruling.

**Ruling by ruling (attack 1)**
- R1 is met. The memo is pure in (c, w), so caching it changes no value. The bounds are derived in the comments, but they are loose (finding 2).
- R2 is met, except that a misused scan can panic (finding 1).
- R3 is met.
- R4 is met, apart from finding 4.
- R5 is met.
- R6 is met, apart from finding 6.
- R7 is met.

**Your cases as the unit changed them (attack 2): no assertion was weakened.**
- `cost_and_bit_functions_at_the_ends_of_u64`: the waits are gone, as ruled. It now also asserts that counts saturate, which is stronger. u64::MAX−1 moved to the full mode only. It takes the same saturating path as u64::MAX.
- `a_result_keeps_no_more_room_than_its_limbs_need`: for 1n the bound is now 1 limb instead of my capacity ≤ 2, which is stronger. The rest only printed in my version and is now asserted.
- `costs_bound_long_unbalanced_and_worst_shapes`: "every split counts the same" became "each split counts what its digits alone count". Under ruling 2 that is the correct form. The 2×+64 check only prints, as it did in my version.

**2. Cases added** (in `crates/num/tests/bigint.rs`, from line 2885)

Run alone first, in `run1.log`. Red now: 2.
- `adversary2_scanned_value_misused_never_panics_or_reserves_beyond_its_cost`: **red.** Verbatim output:
  `panicked at .../core/src/char/methods.rs:407:9: to_digit: invalid radix -- radix must be in the range 2 to 36 inclusive`
  `880 of the misused scans failed, 880 of them by a panic; the first: Some("units \"123\" as Scanned { radix: 0, negative: false, digits: 1, start: 0, end: 3 }: panicked")`
  Wrong text, span or digit count, and start/end out of range, give no panic and stay within the cost. The radices 0, 1, 37 and u32::MAX panic.
- `adversary2_to_radix_len_saturates_where_its_length_passes_u64`: **red.** Verbatim output:
  `170 lengths below the digits of the largest value (radix, limbs, length, digits): [(3, 576460752303423488, 11712218459498128041, 18446744073709551615), ...`
- `adversary2_counts_equal_the_counter_between_the_steps_and_around_powers_of_two`: green. It covers:
  - 887 balanced lengths from 97 to 1,000 that the unit's test steps over;
  - 2^k−1, 2^k and 2^k+1 for k from 5 to 12, balanced and against n/2, n/2+1, n/2+2 and n/3+1;
  - 22 ratios that are no power of two;
  - 30 random pairs up to 4,096 limbs.

  CPU: 3.43 s default, 4.13 s full.
- `adversary2_steps_stay_within_the_written_bounds_at_odd_arguments_and_every_radix`: green. It uses the unit's bounds on 2^k±1, random u64 values and u64::MAX, with 12 second operands, and every radix 2 to 36 from 2^57 up. The most steps seen against their bounds: mul 8,984 of 20,865, text 5,894 of 17,878, value 139,438 of 3,842,686. CPU: 6.99 s default, 9.91 s full.
- `adversary2_scan_grammar_edges_in_both_forms`: green. 44 String texts and 29 literal texts, each through both forms.
- `adversary2_peak_and_room_on_division_text_and_digit_edges`: green.
  - Division by a 1-limb divisor, an equal-length divisor (±1 included) and a longer divisor, with 0 as the dividend, in all four sign pairs.
  - `to_radix` of 0 and of one limb in radices 2, 10 and 36.
  - One digit in every radix, and 23, 24 or 25 chunks ±1 digit.
  - Texts at 127 to 2,048 limbs around powers of two.
- `adversary2_cmp_f64_of_seventeen_limbs_and_at_the_bit_length_of_the_number`: green.
  - 17-limb and 40-limb values against ±f64::MAX, ±∞, NaN and subnormals.
  - f64::MAX ±1 and 2^1024−1.
  - Every binade k ≤ 1023: 2^k ±1, and the top of the binade ±1.
  - The count is never above `cmp_f64_cost`.
- `adversary2_mul_counts_within_2ab_plus_64_past_the_tested_lengths`: green. b from 1 to 300 against a up to 2^20, and balanced lengths up to 262,145.

**3. Suite run** (after the cases)
- `cargo nextest run --locked -p swell-num --test main -E '<story filter>' --no-fail-fast`: `Summary [6.302s] 107 tests run: 105 passed, 2 failed, 92 skipped`, exit 100. The two failures are my red cases.

Mutants, each one pool job, file put back (`mutants.log`):

| Mutant | Change | Result |
|---|---|---|
| P1 | 9 extra square calls (unbalanced loop branch) | caught by `cost_functions_evaluate_…` and mine |
| P2 | 9 extra square calls (balanced loop branch) | caught by `cost_functions_evaluate_…` and mine |
| P6 | every mul step ×10 | caught by `cost_functions_evaluate_…` and mine |
| P3 | 9 extra products per ReadCost cut | **not caught** by the unit's test; only my sweep, by its 60 s timeout |
| P7 | radix write/read steps ×10 | **survives** every test |
| K1, K1c | buffer not told | caught by `costs_bound_the_counted_limb_operations` |
| K2, K2b | buffer told twice | caught by `costs_bound_the_counted_limb_operations` |
| K3, K3b | buffer not freed | caught by `costs_bound_the_counted_limb_operations` |
| K1b | knuth's shifted dividend not told | **survives** |
| K3c | final free of `div_rem` dropped | survives; no effect on a single operation's peak |
| X1 | `pub fn x_cost` in div.rs | caught by `every_cost_function_is_held_by_the_cost_test` |
| X2 | sixth file with a mod line | caught by `every_cost_function_is_held_by_the_cost_test` |
| X3 | sixth file, no mod line | caught by `every_cost_function_is_held_by_the_cost_test` |
| X6 | `pub const fn x_cost` | **survives** |
| X7 | two spaces after `fn` | survives; rustfmt would reject it |

**4. Findings** (they cover e06733e3)
1. **text.rs:37–39 and :182: NEEDS-CHANGE, introduced, blocker.** `digit()` passes `Scanned.radix` to `char::to_digit` without clamping it. Its fields are public, so a caller that sets radix 0, 1, 37 or u32::MAX with digits ≥ 1 gets a panic. The doc promises no panic. Fix: clamp the radix in `scanned_value`, or make the fields private.
2. **tests/bigint.rs:2729: NEEDS-CHANGE, introduced, warning.** `value(L)` is 27× above the most steps measured, and `text(L+1)` is 3× above. A tenfold regression of the text costs passes `cost_functions_evaluate_polylogarithmically_many_steps` (P3 and P7). A per-function bound near the measured maximum would catch it.
3. **radix.rs:57: INFEASIBLE, introduced, note.** `chunks_for` saturates 64·n and then divides. From 2^59 limbs on, `to_radix_len` and `to_radix_cost.result_limbs` give a finite value below the real length, not u64::MAX. No such value can be allocated.
4. **tests/bigint.rs:752: CONFIRMED, introduced, note.** The check `scratch + result ≤ 2 × peak + 64` lets an untold buffer of up to half the peak go unseen (K1b, div.rs:96). The cost stays an upper bound, but the counter is wrong.
5. **div.rs:105 (also `powers` and `Reader::read`): INFEASIBLE, introduced, note.** An `Err(Alloc)` after a buffer was told returns without a free. A reused Counter then keeps those limbs counted as alive, and later peaks read too high, never too low. Only an allocator failure between two reservations reaches this. `ByZero` returns before any reservation.
6. **tests/bigint.rs:988: CONFIRMED, introduced, note.** The check splits on `pub fn `, so a `pub const fn x_cost` slips through (X6).
7. **docs/design/engine.md:2663 and 2686: CONFIRMED, introduced, note.**
   - SnapToInteger (7.1.6) also throws a RangeError for a NaN or ±∞ radix. That is not "outside 2 to 36". ToIndex (7.1.24) matches the text.
   - Line 2686 credits `cost_functions_evaluate_polylogarithmically_many_steps` with "u64::MAX included, and its counts saturate". That test reads only 2^10 to 2^63; saturation is held by the ends test, and `to_radix_len` does not saturate (finding 3).
   - Every other sentence I checked matches the code. That includes the threshold of 24, "every 53rd length from 97 to 1,000", 2·a·b+64, `peak_limbs`, `room`, `try_clone` and the two calls of the scan.
8. **crates/num/tests/to_string.rs (from :268): CONFIRMED, pre-existing, warning.** This file is unchanged since 191775ed. With `SWELL_FULL_COUNTS=1`, 13 of its tests in the story filter take 1.507 to 2.279 CPU s each, over the 1.5 s bound. In the default mode each takes ≤ 0.13 s.

**Times (attack 4)**
- `radix_round_trips_in_every_radix_from_2_to_36`, full mode, three runs each alone in a pool job: 1.522, 0.938 and 1.004 CPU s. One of three is over 1.5 s, so this is not a finding.
- The unit's bigint tests: default max 0.806, sum 6.630; full max 0.976, sum 7.779.
- No ruling is held only in the full mode. Every ruling has a test that holds it in the default mode.

**5. Attacked and not broken**
- Memo equality of the mul counts at every shape listed in part 2.
- Saturation: the counts only add and take the max, and every subtraction is on lengths. The only saturate-then-divide is finding 3, plus `power_limbs` in the same ≥ 2^58 range.
- The `cmp_f64_cost` claim for 17 or more limbs.
- The scan grammar of the pinned draft, both forms, including `-0x1`, a sign before a prefix, empty and white-space-only texts, and separators at the edges.
- Peak and room on all the listed shapes.
- `pub fn x_cost` in a file of `bigint/`, and a sixth file.
- 2·a·b+64 beyond the tested lengths.
- No panic, unwrap, expect, unchecked index or overflowing operator in the 2,284 library lines that real lengths reach.

Acceptance on the clean head (before my cases), all as the story states:
- `slot task clippy`, `forbid-unsafe-check` (10 roots), `libm-check` (235 files), `nostd-build` (6 libs): exit 0.
- `cargo fmt --all --check`: 0. `sh taskfiles/test-main.sh check`: 0.
- The three story nextest commands: 99/99, 8/8 and 99/99 passed.
- Greps:
  - the lock/manifest check exits 0;
  - the vec/push grep finds nothing (exit 1);
  - `try_reserve_exact` and `.resize(` each give `bigint.rs:1`;
  - "slice 12" is absent;
  - the design greps print 1, 0, 0, 1.
- `git diff --name-only c535fa46..HEAD`: only `crates/num/` and `docs/design/engine.md`.

Not attacked:
- `task slow-tests`, check-runner, slow and test262: not run.
- Clippy with my cases in the tree: not run. Some lines may need a lint fix if you take the cases.
- S1–S3 in their old form: those lines no longer exist. K1–K3 cover the same buffers.

**6. Paths written outside the worktree** (`<scratch>/wave3/bigcore/adversary-2/`)
- Scripts: cases.rs, cases2.rs, mutants.sh, story-tests.sh, greps.sh, cpu.sh, radix3.sh.
- Logs: checks.log, story.log, story-default.log, story-lib.log, story-full.log, run1.log, run2.log, final.log, cpu-default.log, cpu-full.log, radix3.log, mutants.log, mutants.out, and mut-{P1,P2,P3,P6,P7,K1,K1b,K1c,K2,K2b,K3,K3b,K3c,X1,X2,X3,X6,X7,T14b}.log.
- Copies: bigint.rs.head, bigint.rs.with-cases, mut-backup, mut-new.

```findings
- file: crates/num/src/bigint/text.rs
  line: 39
  category: boundary
  severity: blocker
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'scanned_value panics in char::to_digit when a caller sets the public Scanned.radix outside 2 to 36 (0, 1, 37, u32::MAX; 880 of 880 such cases), against its doc promise of no panic for a misused scan'
- file: crates/num/tests/bigint.rs
  line: 2729
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'the step bounds of cost_functions_evaluate_polylogarithmically_many_steps are 27 and 3 times the measured maxima for the text costs, so mutants P3 (nine extra products per ReadCost cut) and P7 (ten steps per write and read) pass it'
- file: crates/num/src/bigint/radix.rs
  line: 57
  category: boundary
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: 'chunks_for saturates 64 times n and then divides, so to_radix_len and to_radix_cost.result_limbs answer a finite length below the real one from 2^59 limbs on (170 of 280 rows) instead of u64::MAX'
- file: crates/num/tests/bigint.rs
  line: 752
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'the lower peak bound scratch + result at most 2 x peak + 64 lets a buffer of up to half the peak go untold; mutant K1b (the shifted dividend of knuth at div.rs:96 not told) passes every test'
- file: crates/num/src/bigint/div.rs
  line: 105
  category: judgement
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: 'an Err(Alloc) after a buffer was told (knuth, powers, Reader::read) returns without a free, so a reused Counter keeps those limbs alive and reports later peaks too high; only an allocator failure between two reservations reaches it'
- file: crates/num/tests/bigint.rs
  line: 988
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'every_cost_function_is_held_by_the_cost_test splits on the text pub fn and misses a pub const fn x_cost added to div.rs (mutant X6 passes)'
- file: docs/design/engine.md
  line: 2663
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'the RangeError list names a radix outside 2 to 36 but SnapToInteger also throws for a NaN or infinite radix, and line 2686 credits cost_functions_evaluate_polylogarithmically_many_steps with u64::MAX and saturation, which that test does not read and to_radix_len does not meet'
- file: crates/num/tests/to_string.rs
  line: 268
  category: acceptance
  severity: warning
  verdict: CONFIRMED
  origin: pre-existing
  message: '13 to_string tests of the story filter take 1.507 to 2.279 CPU s each with SWELL_FULL_COUNTS=1, over the 1.5 s bound (each at most 0.13 s in the default mode)'
```
