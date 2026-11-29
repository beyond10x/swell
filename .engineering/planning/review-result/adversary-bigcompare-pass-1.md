---
format: aep.planning-md/3
id: review-result:adversary-bigcompare-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit bigcompare: red, 12 cases, 1 failing, 4 findings, 2 mutants the unit''s tests miss'
relations:
- reviews: story:bigint-comparison-and-loose-equality
revision: 1
---
Adversary pass 1 on the unit bigcompare of wave big-3, on impl/bigcompare at c32cb0ea (the unit's work), 2026-11-29.
The adversary's own report follows as it was given.

unit: bigcompare
verdict: red
cases: executed 44→55, red 1
origin: introduced 4, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave3/bigcompare/adversary-1/ (logs, job scripts, saved copies of the two files)
needs-coordinator: yes

**One real defect:** when a String is converted for a comparison, the result is never checked against `bigint_bits` after it is computed. Two of the unit's tests don't catch a mutant planted in the unit's code. All the rest held: 54 of 55 filter tests pass in both modes, `swell --lib` passes in both modes, and the outcomes printed by the first table are byte-identical between base and head.

## Findings

1. **The converted value is not limited by its exact bit length** (`crates/swell/src/ops/testing.rs:319-322`).
   - `string_to_bigint` checks only the lower bound before computing. It never compares the exact length afterwards, though `docs/design/engine.md` (decision 6) says the engine "compares the exact length after".
   - Measured with `bigint_bits` 1,000: `"1" + "0".repeat(302) > 1n` answers `"no throw"`, though 10^302 has 1,004 bits (lower bound 997). `"9".repeat(302)` and `"0o2" + "0".repeat(333)` (1,001 bits) do the same. The red case is `adversary_the_converted_temporary_is_limited_by_its_exact_length` (`bigint_comparison.rs:781`), exit 100 in both modes.
   - What reaches it: any `==`, `<`, `>`, `<=` or `>=` between a String and a BigInt. For decimal input the gap grows with the length, about 0.18 % of the bits. The sibling unit's ToBigInt makes its result a record, which is checked exactly, so `BigInt(s)` would throw where `s == 1n` answers.
   - Origin: introduced.
2. **Mutant MA survives the unit's tests** (`testing.rs:318`): the upper bound checked in place of the lower one.
   - Every unit test passes with it. Only my case `adversary_bigint_bits_lower_bound_in_every_radix` fails: `"1" + "0".repeat(300) > 1n` (997 bits, upper bound 1,024) throws where it should answer.
   - Origin: introduced.
3. **Mutant MB survives the unit's tests** (`testing.rs:331`): `charge_bigint_order` ignores the sign (`x.1 == y.1`).
   - Every unit test passes with it. Only my case `adversary_each_order_is_refused_one_step_short` fails: it checks that an order decided by the sign costs the same steps as one decided by the length.
   - Origin: introduced.
4. **The Number comparison charges up to 15 steps even when it reads no limb** (`testing.rs:373`).
   - When the signs differ, `cmp_f64` reads no limb, yet the step charge is made. When the bit lengths differ it reads one limb and still charges up to 15.
   - The order of two BigInts charges nothing in those cases ("none otherwise"). The story says "a step per limb read". The charge is bounded and errs high.
   - Origin: introduced.

## Answers to the brief's questions
- **Item 5, the twelfth mutant (charge dropped before the comparison):** equivalent; no case can tell the two apart.
  - Between the return of StringToBigInt and reading the order there is only `charge_steps`. It charges steps, not memory, and there is no safe point, allocation or hook in between.
  - The high-water mark is reached inside `bigint_charge`, while the copy of the code units is still held, so dropping earlier changes no reading and no refusal.
  - When the comparison's own step charge is refused, the run ends in `Terminated(StepBudget)` in both versions, and both give the bytes back.
- **Item 6, `bigint_bits` 0:** `"0"`, `""` and `"-0"` against `0n` answer true. `"1" == 0n` and `"0b1" < 0n` throw the RangeError, as the design's "only 0n results" says. A String that is no literal still answers false first.
- **Item 4, the most a Number comparison reads:** 16 limbs, for a value of 1,024 bits against a Number of the same bit length (`Number.MAX_VALUE` and its exact BigInt), charged as 15 steps. No value reads more: anything longer is decided by its length.
- **Item 8, the first table:** the 72 printed outcomes are identical on base (the unit's `red.log`) and head (`table.log`).
- **Item 9, the cut test:** if one row is wrong, the joined script answers wrong, and the test then runs each row alone. MD (Number comparison through `to_f64`) made five of these tests fail, the unit's tables among them. I could not compare against the test before the cut: it is not in git or in the unit's scratch.
- **Items 1, 2, 3, 5 and 7 otherwise:** these pass in both modes:
  - the limb edges (2^63 to 2^128 and their negatives);
  - Numbers around 2^53, 2^64 and 2^128, fractions, ±0, `MIN_VALUE`, `MAX_VALUE` and 2^1024;
  - NaN and ±∞ in every operator;
  - Booleans, null, undefined, Symbols (TypeError) and objects through ToPrimitive;
  - the order of the two `valueOf` calls and a throw from the second;
  - all of the StringToBigInt grammar, including every white-space character, lone surrogates and 100,000 leading zeros;
  - a freshly made BigInt operand surviving the other operand's `valueOf` in the collect mode;
  - a run ended from `valueOf`, after which the agent still runs a script;
  - the temporary given back after a refused memory charge, a refused step charge and an interrupt.

## My cases (uncommitted, in the tree)
- `crates/swell/tests/bigint_comparison.rs`, tests: `adversary_bigint_orders_at_limb_edges`, `adversary_bigint_against_numbers_exactly`, `adversary_nan_and_infinities_in_every_operator`, `adversary_bigint_against_other_types`, `adversary_left_first_with_bigints`, `adversary_string_to_bigint_grammar`, `adversary_a_fresh_bigint_operand_survives_value_of`, `adversary_a_comparison_ended_from_value_of_leaves_the_agent_usable`, `adversary_bigint_bits_lower_bound_in_every_radix`, and `adversary_the_converted_temporary_is_limited_by_its_exact_length` (red).
- Two helpers in the same file, not named `adversary_*`: `bits_rows` and `over`.
- `crates/swell/src/ops/testing.rs` `mod tests`: the macro `adversary_refused_one_short!`, `adversary_each_order_is_refused_one_step_short` and `adversary_the_temporary_is_given_back_on_every_path_out`.
- Times: every case is under 0.3 s wall in the default mode. In the collect mode the slowest is `adversary_a_fresh_bigint_operand_survives_value_of` at 0.541 s.
- Two of my cases ran too long in the collect mode on the first try and I shortened them: `adversary_a_comparison_ended_from_value_of_leaves_the_agent_usable` hit the 60 s timeout, and `adversary_a_fresh_bigint_operand_survives_value_of` took 3.5 s. Both are in the run3 numbers above.

## Commands
| command | result |
|---|---|
| `SLOT_TIMEOUT=30m cargo nextest run --locked -p swell --lib --test main --no-fail-fast -E <filter>` (run3) | 55 run: 54 passed, 1 failed; exit 100 |
| the same with `--features collect-every-safe-point` (run3) | 55 run: 54 passed, 1 failed; exit 100 |
| `cargo nextest run --locked -p swell --lib` | 310 passed; exit 0 |
| the same in the collect mode | 306 passed; exit 0 |
| `cargo nextest ... --no-capture -E 'test(=bigint_values::no_script_with_a_bigint_reaches_an_engine_fault)'` | 1 passed; outcomes identical to base |
| `slot --timeout 30m sh adversary-mutants.sh` (MA, MB, MD) | MA: 1 failed, only mine; MB: 2 failed, mine only (the 2nd is the item 1 red case); MD: 5 failed, the unit's included; file put back (`cmp` equal) |
| `cargo fmt --all -- --check` | exit 0, after formatting my cases (all the diffs were in my added lines) |
| `git diff --name-only 74a3eab6..HEAD` | the 4 files the unit names; no `unsafe` added; no `Cargo.toml` or `Cargo.lock` change |

- `git status --short` after: only `crates/swell/src/ops/testing.rs` and `crates/swell/tests/bigint_comparison.rs`.
- Unit tests over 1 s wall:
  - `a_comparison_of_long_bigints_is_charged_per_limb`: 1.272 s default, 1.111 s collect.
  - `relational_operators_with_strings`: 1.203 s default, 1.562 s collect.
  - These are wall times with other tests running in parallel, not CPU seconds.

## Not attacked
- CPU seconds: I read wall times only.
- Whether `scanned_value` allocates no more than its charge: that needs a counting allocator.
- The bytes after a RangeError: the error object is a heap record, so `heap_bytes()` cannot be compared.
- An interrupt in the middle of StringToBigInt.
- Clippy on my cases.
- The stack lane and test262, which the brief excludes.

```findings
- file: crates/swell/src/ops/testing.rs
  line: 319
  category: contract-drift
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: StringToBigInt checks only the lower bound against bigint_bits and never the exact length after computing, so with bigint_bits 1000 the String of 10^302 (1004 bits) compares without the RangeError the design's limit requires.
- file: crates/swell/src/ops/testing.rs
  line: 318
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Checking the upper bound of from_radix_digits_bits in place of the lower bound passes every test of the unit; only adversary_bigint_bits_lower_bound_in_every_radix catches it.
- file: crates/swell/src/ops/testing.rs
  line: 331
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: charge_bigint_order ignoring the sign passes every test of the unit; only adversary_each_order_is_refused_one_step_short catches it.
- file: crates/swell/src/ops/testing.rs
  line: 373
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The comparison against a finite Number charges up to 15 steps even when the signs or the bit lengths decide and no limb or one limb is read, unlike the order of two BigInts and the story's wording of a step per limb read.
```
