---
format: aep.planning-md/3
id: review-result:adversary-bigcompare-pass-2
kind: review-result
status: active
title: 'Adversary pass 2 on the unit bigcompare: green, 3 cases, none failing, 1 finding, 1 mutant the unit''s tests miss'
relations:
- reviews: story:bigint-comparison-and-loose-equality
revision: 1
---
Adversary pass 2 on the unit bigcompare of wave big-3, on impl/bigcompare at e3fb7efd (correction 1), 2026-11-29.
The adversary's own report follows as it was given.

unit: bigcompare
verdict: green
cases: executed 55→58, red 0
origin: introduced 1, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave3/bigcompare/adversary-2/ (logs, job scripts, saved copies of the two files)
needs-coordinator: no

**The correction holds.** The new exact-length check passes every attack in both modes, and my 3 new cases are green. One mutant of the correction gets past the unit's tests, so it goes in as a note: the exact check made only for positive values. Only my new case `adversary2_the_exact_length_at_its_edge` catches it.

## Pass 1 findings
1. The converted value not limited by its exact length: closed. `the_converted_temporary_is_limited_by_its_exact_length` passes. The unit added three rows at the limit that must answer; they pass.
2. Mutant MA (upper bound in place of the lower) surviving: closed. On this head it fails `bigint_bits_lower_bound_in_every_radix`, `the_converted_temporary_is_limited_by_its_exact_length` and 3 of my new cases.
3. Mutant MB (`charge_bigint_order` ignoring the sign) surviving: closed. It fails `each_order_is_refused_one_step_short`.
4. The Number comparison charging when the signs or lengths decide: closed by ruling 3. The doc comment now says so; I did not reopen it.

## New finding
1. **Mutant X3 survives the unit's tests** (`crates/swell/src/ops/testing.rs:329`): the exact check made only when the value is not negative.
   - Every unit test passes with it. Only `adversary2_the_exact_length_at_its_edge` fails, on `over("\"-\" + S < -1n")`, where S is 2^1000 written in decimal.
   - What reaches it: any String with a minus sign whose value is over `bigint_bits` while its lower bound is not.
   - Origin: introduced.

## The questions of the order
- **Item 1, my cases as the unit took them over:**
  - Diffed against `c1-orig` with the `adversary_` prefix taken out, the only changes are: doc comments starting with a capital letter, rustfmt line breaks, the unit's added rows and its credit check, and the six rows now written as escapes.
  - No assertion was weakened and no shape was dropped.
  - The six rows hold the same characters as before. In `c1-orig` they held the raw characters: U+00A0, FEFF, 1680, 2000, 200A, 2028, 2029, 202F, 205F, 3000, 180E, 200B, FF10 (checked with `od`). The head writes the same code points, in the same order, as `\uXXXX` inside Rust raw strings. Rust leaves the escapes alone, so the script reads each one into the same character.
- **Item 3, the edges** (all pass):
  - With `bigint_bits` 1,000: a 1,000-bit value answers and a 1,001-bit value throws in radix 2, 8 and 10. In decimal, 2^1000 - 1 answers and 2^1000 throws (302 digits, lower bound 997).
  - Radix 16 at 999, since 250 hex digits reach 1,000 bits at most: 2^999 - 1 answers and 2^999 throws. Leading zeros and white space around the digits behave the same.
  - With a `-` or `+` sign, with leading zeros and with white space around the digits (`\n`, U+3000, U+FEFF, U+2028, U+00A0, `\t`): the same answers.
  - All 12 forms throw: `<`, `>`, `<=`, `>=`, `==`, `!=`, each with the String on either side.
  - The exact-length RangeError has the same constructor, prototype and message as the lower bound's.
  - A non-literal String longer than the limit (`S + "x"`, `"9".repeat(302) + "_"`) answers false everywhere, true for `!=`, and never throws.
  - `bigint_bits` 0 gives the same answers as in pass 1.
  - `u64::MAX` is accepted by `Agent::new` and a long String compares under it.
- **Item 4, the charge on the new path:**
  - The steps charged before the exact-length throw are exactly the code units plus the conversion's limb operations.
  - One step less ends in `StepBudget`, and one byte less for the temporary ends in `MemoryBudget`. Both leave the bytes charged as before.
  - The answer path costs the same steps, so nothing is charged twice.
  - After the throw, a later entry reads the same `live_bytes()` and `heap_bytes()` as after the lower bound's throw and after an answer, and the agent still answers.
  - `last_entry_steps()` has not moved between `c32cb0ea` and `e3fb7efd`: 7/10,006, 7/22, 380,960/379,961 (twice), 9/125,931/10,008, measured with `--no-capture` on the unit's two step tests. Those tests assert only differences, so no test pins the absolute readings.
- **Item 5, mutants** (each planted alone in the tree inside the pool job and put back; `cmp` equal afterwards):
  - X1, the exact check with `>=`: caught, by 5 tests including 2 of the unit's.
  - X2, the exact check on the lower bound again: caught, by 5 tests including 2 of the unit's.
  - X3, the check for one sign only: survives the unit's tests (the finding above).
  - X4, the check skipped when the lower bound equals the limit: caught, by 3 tests including 2 of the unit's.
  - MA and MB: caught, as listed under pass 1 findings.

## Cases added (uncommitted)
- `crates/swell/tests/bigint_comparison.rs`: `adversary2_the_exact_length_at_its_edge`, `adversary2_the_exact_length_leaves_no_bytes_live`, and the constants `ADVERSARY2_P1000` and `ADVERSARY2_P1000_LESS_1`.
- `crates/swell/src/ops/testing.rs` `mod tests`: `adversary2_the_exact_length_path_is_charged_once`.
- Times: at most 0.063 s wall in the default mode and 0.868 s in the collect mode.

## Commands
| command | result |
|---|---|
| `SLOT_TIMEOUT=30m cargo nextest run --locked -p swell --lib --test main --no-fail-fast -E <filter>` | 58 tests run: 58 passed; exit 0 |
| the same with `--features collect-every-safe-point` | 58 tests run: 58 passed; exit 0 |
| `cargo nextest ... --no-capture` on the unit's two step tests | 2 passed; the readings above |
| `slot --timeout 30m sh adversary2-mutants.sh` (X1–X4, MA, MB) | every mutant exit 100; X3 failed only my case; file put back |
| `cargo fmt --all -- --check` | exit 0 (I formatted my added lines; no line of the unit's moved) |
| `grep -c adversary` on the two files | 0 on the head's files; 1 in `testing.rs` and 2 in `bigint_comparison.rs` with my cases |
| `git diff --name-only 74a3eab6..e3fb7efd` | `ops/testing.rs`, `tests/bigint_comparison.rs`, `tests/bigint_values.rs`, `tests/main.rs`; no `unsafe` added; no `Cargo.toml` or `Cargo.lock` change |

- `git status --short` after: only `crates/swell/src/ops/testing.rs` and `crates/swell/tests/bigint_comparison.rs`.
- Tests under `bigint_comparison::` over 1 s wall: none in the default mode. In the collect mode, `a_comparison_of_long_bigints_is_charged_per_limb` took 1.215 s and `relational_operators_with_strings` 1.013 s. These are wall times with other tests running in parallel.

## Not attacked
- CPU seconds: I read wall times only.
- Clippy on my new cases.
- An interrupt during the conversion.
- `swell --lib` in full, which the order did not ask for this pass.
- The stack lane and test262, which the order excludes.

```findings
- file: crates/swell/src/ops/testing.rs
  line: 329
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The exact-length check made only for a value that is not negative passes every test of the unit; only adversary2_the_exact_length_at_its_edge catches it, on a minus sign before the decimal String of 2^1000 with bigint_bits 1000.
```
