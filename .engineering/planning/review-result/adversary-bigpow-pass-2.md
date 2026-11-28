---
format: aep.planning-md/3
id: review-result:adversary-bigpow-pass-2
kind: review-result
status: active
title: 'Adversary pass 2 on the unit bigpow: green, 4 cases, none failing, 6 findings'
relations:
- reviews: story:swell-num-bigint-powers-shifts-and-bits
revision: 1
---
Adversary pass 2 on the unit bigpow of wave big-3, on impl/bigpow at f671282f (correction 1 and what pass 1 left), 2026-11-28.
The adversary's own report follows as it was given.

unit: bigpow (story swell-num-bigint-powers-shifts-and-bits), pass 2, head f671282f plus uncommitted adversary2 cases
verdict: green
cases: executed 81→85, red 0
origin: introduced 6, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave3/bigpow/adversary-2/
needs-coordinator: no

**The library holds.** No pair of operands goes outside a bound of `bitwise_bits`, so there is no blocker. All 9 pass-1 mutants now fail a unit test by an assertion. Two new gaps in the unit's tests remain (findings 1 and 2), plus four notes.

```
$ git --no-pager diff --stat
 crates/num/tests/bigint_ops.rs | 295 +++++++++++++++++++++++++++++++++++++++++
```
Only the test file changed. As in pass 1, I planted each mutant in the worktree and put it back between pool jobs, as the brief orders. `git status --short` at the end shows only ` M crates/num/tests/bigint_ops.rs`.

**Findings**

1. **Two tightened bounds can be loosened again without any unit test going red** (warning, mutant, introduced; `bigint_ops.rs:821`). L1 loosens `and` of two non-negative operands of equal bits to `(a − 1, a)`; L5 loosens `xor` of two non-negative operands of equal bits to `(0, a)`. Both survive the unit's tests. The cause: in `bitwise_bits_enclose_the_result` the key "a = b" also holds the pair (0, 0), and 0 reaches the loosened bound, so the key counts as reached. `adversary2_bitwise_bits_against_every_pair_of_up_to_9_bits` checks every (a, b) and catches both (`and ++ a=1 b=1: results 1..=1, bounds 0..=1`). Reaches: nothing today; it is a hole in the tests.
2. **A dropped `free` is caught by no unit test** (note, mutant, introduced; `bigint_ops.rs:863`). P8a to P8d each remove one `counter.free` (in `shl`, `pow`, `combine`, `as_uint_n`). All four survive the unit's tests, because they only read `peak_limbs` from a new counter. `adversary2_a_counter_used_twice_holds_no_more_than_one_operation` runs each operation twice on one counter and catches all four (`by 130, left true: the peak of two runs on one counter, left: 16`). Reaches: any caller that uses one counter for several operations; the engine passes one and does not read it.
3. **Some lower bounds of `bitwise_bits` are still loose at specific bit lengths** (note, judgement, introduced; `bitwise.rs:188`). They are never passed, and each key reaches its bound somewhere, so these are not blockers:
   - `xor` of two negatives of unequal bits: the bound gives lower 1, but where the lengths differ by 2 or more every result has at least m − 1 bits (asserted in my case). The bound (1, m) is exact only when the lengths differ by 1.
   - The keys the unit did not tighten leave some (a, b) unreached. The largest groups are 36 (a, b) each of `or` and `xor` of mixed signs where the non-negative operand is shorter (lower bound, smallest gap +1). Smaller ones are by one at (1, 1) or with −1 or 0 as an operand (`and --` upper, 8 pairs each order).
   - The unit's report says no other key has a lower bound below its results. That is true per key, not per (a, b).
4. **`as_n_bits` is no longer called at the ends of `u64`** (note, contract-drift, introduced; `bigint_ops.rs:1456`). The unit removed its panic probe. The ends case calls `as_n_bits` there only for a negative value with `bits` above its length, and twice at `MAX`. That is not the "where the case holds the same" of ruling 4a. `adversary2_as_n_bits_at_the_ends_of_u64` now covers every combination against the doc, and passes.
5. **The doc of `shr` lacks the sentence on the limit** (note, contract-drift, introduced; `shift.rs:47`). `shr` by a negative shift is a left shift with the same unbounded reservation, yet the "no limit of its own" sentence is only on `shl`. `as_int_n` does not need the sentence: it reserves at most the operand's limbs. `as_int_n(2^32, −1n)` copies 1 limb.
6. **Line 2 of `shift.rs` is 132 columns** (note, judgement, introduced; `shift.rs:2`). The unit's report says it rewrapped that doc line to 100 columns.

**The 8 findings of pass 1**
1. Long shift values: closed. S1, S2, S3, S6 and S7 each fail `shifts_of_long_values_agree_with_a_product_and_the_floor`.
2. The (1, 1) bound at s = a: closed. S5 fails 3 tests.
3. The count of `0n ** e`: closed. S4 fails `powers_of_0_1_and_minus_1_count_their_limb_and_hold_their_buffer`.
4. Upper bounds by operand order: closed for S13 and S14 (`bitwise_bits_enclose_the_result`). The same class of gap is open for L1 and L5 (finding 1).
5. Loose lower bounds: the three ruled bounds are tightened and exact at every (a, b). Others remain loose per (a, b) (finding 3).
6. The core's shared tests: closed by ruling 4, except `as_n_bits` at the ends (finding 4).
7. Module doc and `mod` lines: closed. The bullets are there, and all 11 anchors exist in the pinned draft.
8. The base-2 cost: closed. The doc sentence holds: `2n ** 1000n` keeps 32 limbs of room for 16 limbs of value, and counts between 3 and 5 times the limb work on the value's own lengths.

**Point 1: my 7 cases as the unit took them over.** No assertion was weakened and no range narrowed.
- The `and` bounds in the carry-shapes test became exact.
- The per-order table of upper bounds moved into `bitwise_bits_enclose_the_result`, which now requires both bounds.
- `bitwise_pairs` now holds every pair from −32 to 32, a superset of the old edge list.
- The joined two's complement reference (`negate` by borrow subtraction) shares no code with the library.
- The only thing lost is the unit's own panic probe (finding 4).

**Point 3: exhaustive check of `bitwise_bits`.** I ran every pair of values up to 9 bits, both signs, zero and −1 included. All 36 keys reach both bounds. No pair passes a bound in either direction. The tightened keys `and ++ a=b`, `and` with the negative operand shorter, `xor ++`, and `xor` mixed with the non-negative operand longer are exact at every (a, b).

**Points 4 to 8: mutants** (one pool job each, `mutants.log`):
- **Tightened bounds loosened by one** (L1 to L11): all fail a test. Only L1 and L5 are caught by my case alone; the other nine fail `bitwise_bits_enclose_the_result`. I loosened only the `(true, false)` arm of the two mixed-sign bounds.
- **`shift_bits` at s below, equal to and above a** (H1 to H3): each fails `shift_bits_enclose_the_result` and `cost_and_bit_functions_at_the_ends_of_u64`.
- **Peak as a sum**: buffers left untold in `shr` (P4), `as_int_n` (P5) and `as_uint_n` (P6), and `pow`'s first buffer freed early (P7), each fail `the_peak_of_an_operation_is_the_sum_of_its_buffers`, plus `costs_bound_the_counted_limb_operations`. A dropped free (P8a to P8d) is finding 2.
- **New mutants**: N1 (second buffer of `pow` only from 3 products) fails 5 tests. N2 (the top of `as_uint_n` masked only for a negative value) fails 3. N3 (`pow_cost` keeps only the scratch of the last product) fails `costs_bound_the_counted_limb_operations` and `pow_agrees_with_repeated_multiplication_at_exponents_to_1024`.

**Point 7: what changed in the library.** Only doc text and `bitwise_bits` changed. The bounds tightened beyond the three ruled ones are all sound by the exhaustive check, and I found no other change of behaviour.

**Cases added** (`crates/num/tests/bigint_ops.rs`, all green on the head):
- `adversary2_bitwise_bits_against_every_pair_of_up_to_9_bits`
- `adversary2_a_counter_used_twice_holds_no_more_than_one_operation`
- `adversary2_a_power_of_2_works_on_twice_the_limbs_of_its_value`
- `adversary2_as_n_bits_at_the_ends_of_u64`

**Commands on the head**
| Command | Result |
|---|---|
| acceptance filter | exit 0, `85 tests run: 85 passed` |
| acceptance filter without `adversary2_` | exit 0, `81 tests run: 81 passed` |
| `bigint_ops::` | exit 0, 25 passed (21 without `adversary2_`) |
| `--lib` | exit 0, `8 tests run: 8 passed` |
| `slot --timeout 30m task clippy` | exit 201 on two `type_complexity` lints in my cases; fixed, then exit 0 |
| `forbid-unsafe-check` | exit 0, `10 crate root(s)` |
| `libm-check` | exit 0, `239 file(s)` |
| `nostd-build` | exit 0, `6 libraries` |
| `sh taskfiles/test-main.sh check` | exit 0 |
| `cargo fmt --check -p swell-num` | exit 0 |
| the `BASE` command | exit 0 |
| the story's `git grep` | prints nothing, exit 1 |
| `git diff --name-only 64def947..HEAD` | 7 files |

**CPU seconds** (one pool job, each test alone, load 22). The unit's 21 tests sum to 2.674 in the default mode and 2.516 at the full count. The longest is `costs_bound_the_counted_limb_operations` at 0.479 / 0.435; `pow_agrees_with_repeated_multiplication_at_exponents_to_1024` is 0.401 and `bit_bounds_enclose_the_result` 0.391. My 4 cases add 0.176 / 0.186. No test is over 1 s.

**Not attacked:** allocator behaviour at very large reservations, the core's Karatsuba, and callers (none exist outside `crates/num` yet).

**Files outside the worktree**, all in `<scratch>/wave3/bigpow/adversary-2/`:
- scripts: `mutants-p2.sh`, `accept.sh`, `cpu.sh`, `anchors.sh`
- logs: `mutants.log`, `mutant-*.log` (33), `run1.log` to `run4.log`, `base.log`, `final.log`, `accept.log`, `acc-*.log`, `acc-clippy2.log`, `cpu.log`
- copy: `saved.rs`

```findings
- file: crates/num/tests/bigint_ops.rs
  line: 821
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: The reach table of bitwise_bits keys the pair (0, 0) with a = b, so loosening the tightened bounds of and and xor of two non-negatives of equal bits by one survives every unit test.
- file: crates/num/tests/bigint_ops.rs
  line: 863
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: A counter.free removed from shl, pow, the bitwise operations or as_uint_n survives the unit's tests, which read only the peak of a new counter.
- file: crates/num/src/bigint/bitwise.rs
  line: 188
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The tightened lower bound 1 of xor of two negatives of unequal bits is exact only when the lengths differ by one, every result having at least m - 1 bits beyond that, and or and xor of mixed signs with the non-negative operand shorter leave 36 pairs of lengths each with an unreached lower bound.
- file: crates/num/tests/bigint_ops.rs
  line: 1456
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Removing the unit's panic probe left as_n_bits uncalled at the ends of u64 except for a negative value with bits above its length, which ruling 4a did not allow.
- file: crates/num/src/bigint/shift.rs
  line: 47
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The doc of shr lacks the sentence that the operation has no limit of its own, though a negative shift makes it a left shift with the same unbounded reservation as shl.
- file: crates/num/src/bigint/shift.rs
  line: 2
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The rewrapped module doc line is 132 columns long where the unit's report says it was wrapped to 100.
```
