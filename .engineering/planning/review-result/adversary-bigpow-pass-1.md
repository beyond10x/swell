---
format: aep.planning-md/3
id: review-result:adversary-bigpow-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit bigpow: green, 7 cases, none failing, 8 findings, 9 mutants the tests miss'
relations:
- reviews: story:swell-num-bigint-powers-shifts-and-bits
revision: 1
---
Adversary pass 1 on the unit bigpow of wave big-3, on impl/bigpow at 3976bf9a (the unit's commit), 2026-11-28.
The adversary's own report follows as it was given.

unit: bigpow (story swell-num-bigint-powers-shifts-and-bits), head 3976bf9a plus uncommitted adversary cases in the worktree
verdict: green
cases: executed 71→78, red 0
origin: introduced 8, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave3/bigpow/adversary-1/
needs-coordinator: no

**No defect in the library code.** None of my 7 cases fails against the unit's code. The findings are tests that miss mutants (9 survive the unit's tests, and each one turns one of my cases red), plus four notes.

```
$ git --no-pager diff --stat
 crates/num/tests/bigint_ops.rs | 678 +++++++++++++++++++++++++++++++++++++++++
 1 file changed, 678 insertions(+)
```
Only a test file changed. **Deviation from the role procedure:** it says to mutate copies only. I followed the brief and planted each mutant in the worktree, ran the tests, and put the file back between pool jobs. `git status --short` at the end shows only ` M crates/num/tests/bigint_ops.rs`.

**Findings**

1. **Right shifts of values of two or more limbs are never checked for their value** (warning, introduced). `shifts_agree_with_i128_for_both_signs` (`bigint_ops.rs:195`) shifts one-limb values only, and the cost test checks counts, not values. Five mutants in `shift.rs` survive all 71 tests: S1 floor ignores whole dropped limbs (:114), S2 high limb lost (:125), S3 left-shift carry into the next limb lost (:74), S6 top dropped limb not read (:110), S7 floor carry lost between limbs (:129). Each turns `adversary_shifts_of_long_values_agree_with_a_product_and_the_floor` red, for example S1: `limbs: [MAX, MAX] } >> 64 = { negative: true, limbs: [MAX] }`. What reaches it: `<<` and `>>` on any value over 64 bits, once the operators story calls them. The code is correct today.
2. **The exact bound (1, 1) of a negative value shifted right by at least its bit length is not pinned** (warning, introduced). Mutant S5 (`shift.rs:172`, `s >= value_bits` → `s > value_bits`) survives. The unit's `Reached` groups s = a with s > a. My shift case and my ends-of-`u64` case catch it. Reaches: nothing today; the bound is only loosened, never wrong.
3. **The count of `0n ** e` can be dropped without any test going red** (warning, introduced). Mutant S4 (`pow.rs:134`) moves `counter.count(1)` after the early `return Ok(BigInt::zero())`. It survives: bases 0, 1 and −1 are checked only for "at most 4" and within the 64 slack. This breaks the rule that removing a promised charge turns some test red. `adversary_powers_of_0_1_and_minus_1_count_their_limb_and_hold_their_buffer` catches it (`0n ** 1n: counted`, 0 against 1).
4. **The upper bounds of `bitwise_bits` can be loosened for one order of the operands** (warning, introduced). `Reached` in `bit_bounds_enclose_the_result` is keyed by sign pair only. Two mutants survive: S13 `bitwise.rs:165` `(1, a)` → `(1, a.max(b))`, and S14 `bitwise.rs:158` `(0, a.min(b))` → `(0, a.max(b))`. My bitwise case tracks reach by operation, signs and order of the bit lengths and catches both: `["or -+ Less"]`, `["and ++ Greater", "and ++ Less"]`.
5. **Some lower bounds of `bitwise_bits` are loose** (note, judgement, `bitwise.rs:159`). Not wrong, just weaker than they could be:
   - `and` of mixed signs where the negative operand has fewer bits than the other: the result has exactly the other operand's bit count, but the bound says 0. My case asserts this.
   - By reading: `xor` of two non-negative operands of different lengths (real lower bound m), and `xor` of mixed signs where the non-negative operand is longer (real lower bound is its bit count, the bound says 1).
   - Reaches: the engine's early refusal only. Operands already fit the limit and the upper bound holds, so the harm is small.
6. **The unit did not join the core's shared tests** (note, contract-drift, `crates/num/tests/bigint.rs:2486`). The start facts asked the unit to add its operations to `each_bit_bound_is_reached_on_edge_shapes`, `the_peak_of_an_operation_is_the_sum_of_its_buffers` and `cost_and_bit_functions_at_the_ends_of_u64`. It did neither; `bigint_ops.rs` holds equivalents (`assert_exact`, `Reached`, the 30-limb cube). Its ends probe used only {0, 1, 2^63, MAX}, without 2^32 or MAX−1, and checked only for panics. `adversary_cost_and_bit_functions_at_the_ends_of_u64` now checks every cost and bit function against `u128` references at 0, 1, 2, 63, 64, 65, 2^32, 2^63, MAX−1 and MAX, and passes.
7. **The new module lines are not where the story put them** (note, contract-drift, `bigint.rs:39`). The story says the three `mod` lines are "appended after" the core's; `cargo fmt` sorted them among the core's instead. The module doc of `bigint.rs` (lines 6–18) still lists only the core's submodules.
8. **Powers of a base near a power of two do extra work** (note, judgement, `pow.rs:81`). Operands are b·k bits long without trimming. For base 2 that is about twice the limbs of the value and about four times the schoolbook limb work, and the result's room is twice its size. The story's cost lengths together with the "≤ 2 × counted + 64" rule force this; a tighter length would need a change to the story.

**Cases added** (all in `crates/num/tests/bigint_ops.rs`, all green now):
- `adversary_bitwise_on_carry_shapes_against_a_twos_complement_by_subtraction`: values like −2^(64k), ±(2^(64k)−1), ±2^(64k−1), low limbs zero, over 1 to 3 limbs. Checks each result against my own two's complement over max+2 limbs, exact counts and peak, the identities, and reach of the upper bound by order.
- `adversary_shifts_of_long_values_agree_with_a_product_and_the_floor`: shifts 0, 1, 63, 64, 65, 127, 128, 129, 191, 192 and points around the value's length (l, a and their neighbours). Checks shl against x·2^s, shr against the floor with core `mul` and order, negative shifts, (x << s) >> s = x, exact cost, and bit bounds.
- `adversary_huge_shifts_and_exponents_answer_without_a_loop_or_a_reservation`: shifts by 2^64−1, 2^64−2, 2^63, 2^64, 2^64+1 and 2^1000 in both directions; exponents of 65 and 1,000 bits for bases 0, 1, −1, 2, −2; negative exponents.
- `adversary_powers_of_0_1_and_minus_1_count_their_limb_and_hold_their_buffer`
- `adversary_pow_at_exponents_the_unit_test_does_not_read`: exponents 71 to 200, 127, 128, 255, 256, 511, 512, 1023, 1024, against repeated multiplication. Checks `cost == cost_of_products`, counted equal to the cost, the peak, and that a power of 2^m is a 1 followed by zeros.
- `adversary_as_int_n_and_as_uint_n_of_long_values_at_their_edges`: values ±2^(b−1), ±2^b, ±(2^b−1) for b up to 640; bits a−1, a, a+1 and 1,000; both round-trip identities.
- `adversary_cost_and_bit_functions_at_the_ends_of_u64`

**Mutants**

Each of the 11 unit tests catches at least one mutant; all of T1–T11 went red:

| Mutant | Unit tests that caught it |
|---|---|
| T1 sign of even powers | `pow_agrees_with_repeated_multiplication` |
| T2 lower bound without +1 | `pow_bits_refuse_before_computing`, `bit_bounds_enclose_the_result` |
| T3 base 1 not treated as small | `pow_bits_and_pow_cost_of_bases_0_1_and_minus_1_ignore_the_exponent_length` |
| T4 negative shift not turned around | `shifts_agree_with_i128_for_both_signs`, `a_left_shift_longer_than_64_bits_is_err_alloc` |
| T5 long left shift gives finite bits | `a_left_shift_longer_than_64_bits_is_err_alloc` |
| T6 two's complement without carry | both bitwise tests (`bitwise_operations_of_long_operands_of_mixed_sign` included) |
| T7 no sign limb | `costs_bound_the_counted_limb_operations`, `bitwise_operations_agree_with_i128_twos_complement` (not the long-operands test) |
| T8 sign bit off by one | `as_int_n_and_as_uint_n_agree_with_i128_for_bits_0_to_130` |
| T9 negative `asUintN` takes the operand's length | `as_uint_n_of_a_negative_value_has_bits_bits` |
| T10 dropped limbs uncounted | `costs_bound_the_counted_limb_operations` |
| T11 short upper bound of unlike-sign `xor` | `bit_bounds_enclose_the_result` |

Of the candidates I tried, 9 survive the unit's tests (S1–S7, S13, S14; findings 1–4). Five were caught by the unit's tests: S8 negation carry in `combine`, S9 operand carry, S10 sign read from the low limb, S11 parity read from the top limb, S12 negation carry in `as_int_n`. "A squaring replaced by a product in the cost only" does not apply here: `Walk` drives both the code and the cost.

**Commands, in order**
- `cargo nextest run --locked -p swell-num --test main -E 'test(/^bigint_ops::/)'` (first run with my cases): 17 passed, 1 failed. My own ends case had a wrong reference for a negative operand of 0 bits; I fixed my case.
- The acceptance filter: exit 0, `78 tests run: 78 passed, 153 skipped`.
- The same filter without `adversary_`: exit 0, `71 tests run: 71 passed`.
- `--lib`: exit 0, `8 tests run: 8 passed`.
- `slot --timeout 30m task clippy`: exit 201 on 3 lints in my code; after I fixed them, exit 0.
- `forbid-unsafe-check`: exit 0, `10 crate root(s)`.
- `libm-check`: exit 0, `239 file(s)`.
- `nostd-build`: exit 0, `6 libraries`.
- `sh taskfiles/test-main.sh check`: exit 0.
- `cargo fmt --check -p swell-num`: exit 0.
- The `BASE=64def947` command: exit 0.
- The `git grep` of the rule of form: prints nothing, exit 1.
- 23 + 2 mutant runs, each a pool job (`mutants.log`, `mutants2.log`).

**CPU seconds** (one pool job, alone, `--test-threads 1`, load 30):
- The unit's 11 tests: sum 2.679 default, 2.228 at the full count. `bit_bounds_enclose_the_result` is the only test over 1 s: 1.022 (the unit measured 0.681), still under the 1.5 bound. Then `costs_bound…` 0.825 and `pow_agrees…` 0.428.
- My 7 tests: sum 0.624 default, 0.595 full. The longest is `adversary_pow_at…` at 0.389.
- All 18: 3.303 default, 2.823 full. No test is over its bound; none reads `SWELL_FULL_COUNTS`.

**Read and not broken** (817 lines of `pow.rs`, `shift.rs` and `bitwise.rs`):
- No `unwrap`, `expect` or unchecked index. Every variable shift has r between 1 and 63; every subtraction is guarded; the two `as u32` are of `% 64`; `copy_from_slice` always has equal lengths.
- `pow_cost` walks at most 126 products, and saturation happens in `u128` before rounding, so there is no saturate-then-divide.
- `as_uint_n(2^32, −1n)` is never refused: it reserves 2^26 limbs (512 MiB), computes, and the counter has no limit. The engine must compare `as_n_bits` first. I read this and did not run it.
- I did not attack: allocator behaviour between 2^30 and 2^40 limbs, the core's Karatsuba, or callers (none exist outside `crates/num` yet).

**Files outside the worktree**, all in `<scratch>/wave3/bigpow/adversary-1/`:
- scripts: `mutants.sh`, `mutants2.sh`, `cpu.sh`, `accept.sh`
- logs: `run1.log` to `run3.log`, `final.log`, `mutants.log`, `mutants2.log`, `mutant-*.log` (25), `accept.log`, `acc-*.log`, `acc-clippy2.log`, `cpu.log`
- copies: `saved.rs`, `bigint_ops.rs.orig`

```findings
- file: crates/num/tests/bigint_ops.rs
  line: 195
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Right and left shifts of values of two or more limbs are never checked for their value, so five shift.rs mutants (floor of whole dropped limbs, high limb lost, left-shift carry lost, top dropped limb unread, floor carry lost between limbs) survive all 71 tests.
- file: crates/num/src/bigint/shift.rs
  line: 172
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: The exact bound (1, 1) of a negative value shifted right by at least its bit length is not pinned, so loosening it at s equal to the bit length survives the unit's tests.
- file: crates/num/src/bigint/pow.rs
  line: 134
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: The count of one limb operation for 0n to a positive power can be dropped with no test going red, against the rule that every promised charge has a test.
- file: crates/num/src/bigint/bitwise.rs
  line: 158
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: The upper bounds of bitwise_bits for and of two non-negatives and for or of mixed signs can be loosened to max(a, b) undetected, because the reach check is keyed by sign pair and not by which operand is longer.
- file: crates/num/src/bigint/bitwise.rs
  line: 159
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Lower bounds of bitwise_bits are loose where the result length is fixed, for example and of mixed signs with the negative operand shorter has exactly the other operand's bits while the bound gives 0.
- file: crates/num/tests/bigint.rs
  line: 2486
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The unit's operations did not join the core's edge-shape, peak-as-sum and ends-of-u64 tests as the start facts asked, and its own ends probe left out 2^32 and MAX-1 and checked only for panics.
- file: crates/num/src/bigint.rs
  line: 39
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The three mod lines stand sorted among the core's rather than appended after them as the story says, and the module doc still lists only the core's submodules.
- file: crates/num/src/bigint/pow.rs
  line: 81
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Powers multiply untrimmed operands of b·k bits, so a base of 2 works on about twice the limbs and about four times the schoolbook limb operations of its value and returns twice the room, which the story's cost form forces.
```
