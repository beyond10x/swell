---
format: aep.planning-md/3
id: review-result:adversary-bigcore-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit bigcore: red, 19 cases, 2 failing, 10 findings'
relations:
- reviews: story:swell-num-bigint-core
revision: 1
---
Adversary pass 1 on the unit bigcore of wave big-3, on impl/bigcore at 5eef3603 (the unit's commit c535fa46 and the design's paragraph), 2026-11-28.
The adversary's own report follows as it was given.

unit: bigcore (story:swell-num-bigint-core), worktree swell-impl-bigcore at 5eef3603 plus my uncommitted cases
verdict: red
cases: executed 85→104, red 2
origin: introduced 10, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave3/bigcore/adversary-1/ (54 files, listed in part 6)
needs-coordinator: yes

The cases count is the story's filter plus `--lib`. The 85 comes from the unit's report (77 + 8). The 104 is my last run (95 + 9).

**Decisions for you:**
1. Finding 4: should the heap record copy a BigInt's limbs, or charge by the Vec's capacity?
2. Finding 2: your brief says any overflowable operator is a blocker. Every site I found can only be reached with lengths of about 2^63 or more, and today only behind a recursion that never ends. Is it a blocker or not?
3. I did two things your brief allowed and the role's procedure forbids:
   - I mutated library files in the tree and put them back. `cmp` against copies saved before the run shows every file is byte-equal again.
   - I added a `#[cfg(test)]` module to `crates/num/src/bigint/text.rs`. That path is not a test file. The module only touches test code, to read a private field.

**1. Diff**
```
 crates/num/src/bigint/text.rs |   42 ++   (only a #[cfg(test)] module, see item 3 above)
 crates/num/tests/bigint.rs    | 1614 ++++  (mod adversary, 18 tests)
```

**2. Cases added.** All cases were written before any test ran. They live in `crates/num/tests/bigint.rs` under `mod adversary`, from line 863; one more is in `text.rs:164`. The oracle is my own, on 32-bit digits.
- **Red: `cost_and_bit_functions_at_the_ends_of_u64`** (bigint.rs:2245). Run alone, it exits 100 with: `mul_cost(9223372036854775808, 9223372036854775808): no answer within 0.5 s`. The same happens for `karatsuba_mul_count`, `to_radix_cost`, `from_radix_digits_cost`, `string_to_bigint_cost` and `literal_value_cost` at 2^63: `6 probe(s) failed`. The other 16 functions answer for every pair of {0, 1, 2^63, u64::MAX−1, u64::MAX} without a panic.
- **Red: `bigint::text::adversary_room::a_result_keeps_no_more_room_than_its_limbs_need`** (text.rs:171). Run alone, it exits 100 with: `1n keeps room for 5264 limbs`. Also measured: `a − a` of 1,000 limbs keeps 1,000 limbs of room.
- **Green, 16 tests:**
  - `oracle_agrees_on_edge_shapes_and_lengths`: lengths 1, 2, 3, 23, 24, 25, 47, 48, 49, 96, 97 in each position, with six limb shapes; also 1×5,000, 24×5,000, 25×49 and squares.
  - `zero_is_never_negative_after_any_operation`
  - `division_corners_of_algorithm_d`
  - `add_back_steps_searched_digit_by_digit`: the best found was 11 add-backs in 42 digits, divisor `[2^63, 0, 2^63]`. No divisor reached one on every digit.
  - `division_of_10000_pairs_in_all_four_sign_pairs`
  - `text_both_ways_across_the_cut_in_every_radix`: 23 to 97 chunks in radices 2 to 36.
  - `decimal_text_of_ten_to_the_k_and_its_neighbours_to_20000`: 143 values of k, 1.23 s.
  - `string_to_bigint_against_the_grammar_of_the_draft`
  - `literal_value_of_texts_the_lexer_never_sends`
  - `to_f64_against_exact_rounding_at_every_binade_edge`
  - `to_f64_from_f64_and_cmp_f64_agree_on_10000_values`
  - `from_f64_of_powers_subnormals_and_edges`
  - `cmp_f64_at_rounding_and_fraction_edges`
  - `costs_bound_long_unbalanced_and_worst_shapes`
  - `bit_bounds_on_edge_shapes_and_which_bounds_are_reached`
  - `what_a_cost_function_costs_at_large_lengths`
  - `the_count_functions_beyond_96_and_where_karatsuba_counts_more`
- **Tests over 1 s:**

  | Test | Time |
  |---|---|
  | `oracle_agrees…` | 1.2 to 2.0 s |
  | `decimal_text…` | 1.25 s |
  | `what_a_cost_function…` | 1.1 to 1.6 s |
  | `the_count_functions…` | 1.0 to 1.1 s |
  | `cost_and_bit_functions…` | 3.0 to 4.2 s (red, mostly its 0.5 s waits) |

  None is over 5 s.

**3. Runs**
- **Story filter** (`cargo nextest run --locked -p swell-num --test main -E 'test(/^bigint::/) | test(/^to_string::/) | test(/^format::/) | test(/^literal::/) | test(/^parse::/)'`): `95 tests run: 94 passed, 1 failed`, exit 100.
- **Library tests** (`cargo nextest run --locked -p swell-num --lib`): `9 tests run: 8 passed, 1 failed`, exit 100.
- **The unit's own 16 tests** all pass. So do the `to_string::`, `format::`, `literal::` and `parse::` tests. `nat.rs` and `to_string.rs` are unchanged since the base.
- **One pool job, before my cases existed:** `slot --timeout 30m sh -c 'task clippy; task nostd-build; task libm-check; task forbid-unsafe-check'` gave:
  - `clippy exit 0`
  - `nostd-build: 6 libraries for x86_64-unknown-none`
  - `libm-check: no forbidden call under 235 file(s)`
  - `forbid-unsafe-check: 10 crate root(s)`
- **Other acceptance checks, all as the story says:**
  - `cargo fmt --all --check` and `sh taskfiles/test-main.sh check` exit 0.
  - The `vec!`/`push` grep prints nothing.
  - `try_reserve_exact` and `.resize(` count 1 each, in `bigint.rs`.
  - The `slice 12` grep on `literal.rs` prints nothing.
  - The design greps print 1, 0, 0, 1.
  - The `Cargo.lock`/`Cargo.toml` check with `BASE=191775ed` exits 0.
  - `git diff --name-only` lists only `crates/num/` files and `docs/design/engine.md`.
- **Mutants.** Each ran in the tree through `mutants.sh` (its own pool job, file put back after) with the bigint filter, leaving out my two slow probe tests:
  - Each of the 16 unit tests goes red under the mutant aimed at it (T01 to T16).
  - The brief's nine mutants (M1 to M9) are each caught by the unit's own tests, and by mine.
  - Missed by every unit test:
    - T14b: the add-back charge of `div_cost` removed. Mine catch it.
    - S1, S2, S3: `scratch_limbs` lowered in `mul`, `div` and `to_radix` respectively. Mine miss these too.
- **`SWELL_FULL_COUNTS=1`** changes which lengths the radix test reads. Neither mode reaches:
  - lengths over 200 limbs in any radix;
  - in the 31 radices other than 2, 10, 16 and 36, the lengths 25 to 200 outside {31, 47, 64, 100, 150, 200} and the every-seventh set.

**4. Findings** (all introduced: the files do not exist at the base)

1. **Some cost functions never answer at 2^63.** Measured at bigint.rs:2245 (red). `karatsuba_mul_count` and the cost functions built on it recurse with no memo, so their time grows as n^1.585: `mul_cost(2^18, 2^18)` takes 360 ms in the dev profile. This breaks the promise at `bigint.rs:82`, "Each saturates at `u64::MAX`". What reaches it: nothing found. The engine passes lengths of real operands and strings; only a later caller passing a computed length would get here (for example the powers story, an assumption). INFEASIBLE, warning. Fix: memoize the recursion and saturate the arithmetic.
2. **Unchecked arithmetic in the count and scratch functions.** Found by reading:
   - `mul.rs:233` (`2 * b`), `:241` (`2 * h`), `:242` (`2 * (2 * h + 2)`), `:243` (`a + b - h`), `:269` (`2 * b`), `:271` (`4 * h + 4`);
   - `radix.rs:381` (`w + 2`).

   They overflow for lengths of about 2^62 or more. Release builds also have `overflow-checks = true`, so that is a panic. Today they sit behind the recursion of finding 1, which never ends. They become reachable as soon as that recursion is memoized. INFEASIBLE, blocker by your brief's rule.
3. **The padded reading charges by the text's length.** `text.rs:78`: one digit after 99,999 spaces counts 5,069,352 limb operations; `"1"` alone counts 2. At one step per limb operation, `BigInt(s)`, `1n == s` and `1n < s` cost millions of steps for a trivial string. What reaches it: the callers of `string_to_bigint` in `story:bigint-comparison-and-loose-equality` and `story:bigint-constructor-and-prototype`. CONFIRMED, warning. Fix: read only the digits and charge a monotone envelope of `from_radix_digits_cost`.
4. **A result keeps room beyond its limbs.** `bigint.rs:271`: `truncate` keeps the capacity (text.rs:171 is red). 1n read from 100,000 units holds 5,264 limbs of room. What reaches it: the heap record of `story:bigint-values-and-literals`, if it keeps the Vec and charges memory by `limbs().len()`. CONFIRMED, warning.
5. **No unit test holds the add-back charge.** `div.rs:226`: mutant T14b (`add_backs * 0`) leaves all 16 unit tests green. My `division_corners…`, `add_back_steps…` and `division_of_10000…` go red under it. CONFIRMED, warning.
6. **No test holds `scratch_limbs`.** `mul.rs:269`, `div.rs:236` and `radix.rs:417` were each lowered (S1 to S3) and every test stayed green, mine included. Reading every `zeroed` call alive together in `mul`, `div` and both text directions found no bound below what the code reserves. CONFIRMED, warning.
7. **One bit bound is never reached.** `bigint.rs:426`: for opposite signs, `add_bits`'s upper bound `max(a, b) + 1` is never reached, since |a − b| ≤ max. The story itself prescribes that bound. CONFIRMED, note.
8. **The design's RangeError list is incomplete.** `engine.md:2661` lists the RangeErrors written in 6.1.6.2 and 21.2: I count 4, and the claimed searches reproduce (0 "implementation limit" in the whole draft; 0 implementation-approximated, 0 host-defined and 1 implementation-defined in 6.1.6.2 and 21.2). The list leaves out `toString`'s `SnapToInteger` and `asIntN`/`asUintN`'s `ToIndex`. CONFIRMED, note.
9. **`to_f64` and `cmp_f64` take no counter.** `number.rs:35`: `any_below` scans up to every limb, but the two functions count nothing. `to_f64_cost` and `cmp_f64_cost` are held by no test, and the unit's claim "every computing operation takes `counter`" does not hold for them. CONFIRMED, note.
10. **Choosing by count would charge less (a planning note).** `mul.rs:36`: among balanced lengths 24 to 4,096, Karatsuba counts more than schoolbook only at 25. Choosing each product by the two counts would count fewer than `mul` at 996 of those lengths. CONFIRMED, note.

**5. Attacked and not broken**
- add, sub, neg, mul and div against my oracle, including the add-back step and the estimate equal to the base.
- No add-back with a two-limb divisor (3,000 pairs).
- Zero is never negative after any operation.
- Text both ways in every radix across 23, 24, 25, 48, 49 and 97 chunks.
- 10^k ± 1 up to k = 20,000.
- The StringIntegerLiteral grammar with all 25 white-space code points.
- `to_f64` rounding at every binade edge from 2^52 to 2^1100.
- The counts equal the counter at 200, 500 and 1,000 limbs and unbalanced shapes.
- 2·a·b + 64 holds for every pair up to 300×300 and up to 4,096×48.
- The cost ≤ 2·counted + 64 bound holds on my long shapes: nothing printed.
- At the 28 lengths up to 5,000 where `from_radix_digits_cost` falls, the padded readings stay within cost for every split.
- Every index, `split_at_mut`, `copy_from_slice` and `chunks` is in bounds. I read all 1,939 library lines; clippy only denies `unwrap_used`, `expect_used`, `panic` and `indexing_slicing`.
- Not done: a counting-allocator test for `scratch`, a release-build timing, and division of 20,000-limb operands.

**6. Paths written outside the worktree.** All under `<scratch>/wave3/bigcore/adversary-1/`:
- Logs: `alone1.log`, `alone2.log`, `checks1.log`, `final.log`, `finallib.log`, `fmt.log`, `run1.log`, `run2.log`, `run2lib.log`, `mutants.log`, `mutants.out`
- Mutant run logs: `mut-{T01..T16,T14b,M1..M9,S1..S3}.log` (29 files)
- Mutant work files: `mut-backup`, `mut-new`
- Sources and scripts: `cases.rs`, `lib-case.rs`, `mutants.sh`, `engine.md`
- Saved originals: `orig/bigint.rs`, `orig/text.rs`, `safe/{bigint,div,mul,number,radix,text}.rs`

```findings
- file: crates/num/src/bigint.rs
  line: 82
  category: contract-drift
  severity: warning
  verdict: INFEASIBLE
  origin: introduced
  message: 'mul_cost, karatsuba_mul_count, to_radix_cost, from_radix_digits_cost, string_to_bigint_cost and literal_value_cost do not answer at 2^63 because the count recursion has no memo, against the promise that each cost saturates'
- file: crates/num/src/bigint/mul.rs
  line: 242
  category: boundary
  severity: blocker
  verdict: INFEASIBLE
  origin: introduced
  message: 'unchecked 2 * h, 2 * (2 * h + 2), a + b - h, 2 * b, 4 * h + 4 (mul.rs 233, 241-243, 269, 271) and w + 2 (radix.rs 381) overflow and panic for lengths near 2^63, today only behind the non-terminating recursion'
- file: crates/num/src/bigint/text.rs
  line: 78
  category: judgement
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'the padded reading charges by text length, so one digit after 99,999 spaces counts 5,069,352 limb operations against 2 for the digit alone'
- file: crates/num/src/bigint.rs
  line: 271
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'from_vec keeps the room of the untrimmed buffer, so 1n read from 100,000 units holds 5,264 limbs, which a heap record charging by limbs().len() undercounts'
- file: crates/num/src/bigint/div.rs
  line: 226
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'removing the add-back charge from the division cost leaves all 16 unit tests green; only the adversary division cases catch it'
- file: crates/num/src/bigint/mul.rs
  line: 269
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'lowering scratch_limbs in mul, div (div.rs 236) or to_radix (radix.rs 417) leaves every test green, so no test holds the memory precharge'
- file: crates/num/src/bigint.rs
  line: 426
  category: property
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'the opposite-sign upper bound max(a, b) + 1 of add_bits is never reached, since a difference of opposite signs has at most max(a, b) bits'
- file: docs/design/engine.md
  line: 2661
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'the list of BigInt RangeErrors omits the ones reached through SnapToInteger in toString and ToIndex in asIntN and asUintN'
- file: crates/num/src/bigint/number.rs
  line: 35
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'to_f64 and cmp_f64 scan up to every limb without a counter, and no test holds to_f64_cost or cmp_f64_cost'
- file: crates/num/src/bigint/mul.rs
  line: 36
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'choosing each product by the two counts instead of the threshold would count fewer limb operations at 996 of the balanced lengths 24 to 4,096'
```
