---
format: aep.planning-md/3
id: review-result:bigarith-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit bigarith after two adversary passes: ready to merge'
relations:
- reviews: story:bigint-arithmetic-and-bitwise-operators
revision: 1
---
Coordinator's read of the unit `bigarith` (`story:bigint-arithmetic-and-bitwise-operators`,
wave big-3, slice 12, order 8) after two adversary passes and two corrections, 2026-11-29.
Verdict: ready to merge into the wave branch, after the unit of the values story.

What the unit is. The BigInt operations of ApplyStringOrNumericBinaryOperator (the twelve
binary operators and their compound assignments), `~`, `++` and `--`:
`Agent::bigint_operation`, `bigint_not` and `bigint_increment` in
`crates/swell/src/ops/bigint.rs`, called from `ops/operators.rs` and from the arms
`bit_not` and `increment` of `interp/dispatch.rs`; the requirements HOST-23 and HOST-24
with a test each.

The branch `impl/bigarith`, base `74a3eab6` (the head of the values unit), head
`6268f8c2`, three commits; 9 files, 2,243 lines added and 28 removed;
`crates/swell/tests/bigint_arithmetic.rs` 1,855 lines with 35 tests, 4 tests of the two
requirements in `limits_scripts.rs`:

- `777b3993`, the unit's work (9 files, 924 lines added and 28 removed; 13 tests of the
  story and 2 of the requirements).
- `37048abe`, correction 1 (3 files, 1,069 lines added and 1 removed; one sentence of a
  doc comment in `ops/bigint.rs`, the rest tests).
- `6268f8c2`, correction 2 (1 file, 262 lines added and 11 removed, tests only).

The order of an operation, as built: `>>>` of two BigInts throws its `TypeError` first;
the lower bound of the result's bit length is compared with `bigint_bits` (a
`RangeError`); the steps of the `swell-num` cost are charged, which reads the interrupt,
and the scratch and result are held as one temporary; the value is computed; the record
is made, limited by its exact length; the temporary is given back on every path. A
BigInt with a Number throws a `TypeError` after both operands are converted. Division
and remainder by zero and a negative exponent throw a `RangeError`. A reservation the
allocator refuses ends in `Terminated(MemoryBudget)`.

Pass 1 (on `777b3993`): green, 16 cases added, none failing, 6 findings, all of the
unit, 4 mutants planted that passed the unit's tests: the memory charge of `~`, its
limit check before computing, the bound of `-` taken as the bound of `+`, and the
temporary never given back. Two findings were judgements: one operation reads the
interrupt once, before it computes (a division of a value of 2^20 bits by one of 2^19
charged 134,266,891 steps and ran 1,982 ms in a debug build), and the limit of `**` can
be found only after computing, with its steps charged before. What held: every operator
at the edges of a limb and of the sign against hand-computed values, the identities of
division, remainder, shifts and two's complement over 17 by 17 edge pairs, the order of
conversions before the `TypeError` of mixing, operands held only by the operation across
collections, and twelve further mutants that the unit's tests caught.

Rulings of correction 1, which the unit built in `37048abe`:

- The 16 cases join the unit, none dropped; one was split for its CPU seconds with a
  collection at every safe point, with every count kept. Each of the four mutants fails
  a named test.
- The interrupt inside one operation is not changed in this unit: a poll inside the
  integers changes the interface of `swell-num` and the design's section on
  interrupting. The doc comment of `bigint_operation` says what is so; the backlog draft
  is `story:an-interrupt-ends-a-long-bigint-operation-within-a-fixed-amount-of-work`.
- The late limit of `**` stays: the design compares the exact length after, and the
  steps are charged before. A test holds that such a power throws and gives back its
  temporary.

Pass 2 (on `37048abe`): green, no failing case among 7 added, 3 findings, all on tests:
the byte bound of the new power test and of the loop test let a leak through with a
collection at every safe point (960 bytes under a bound of 1,024), and the `TypeError`
of `>>>` moved after the limit check passed the unit's tests. All 6 findings of pass 1
closed or decided; no assertion of the 16 cases weakened; the split lost nothing. What
held: `x++` and `x--` on a local, a closure variable, a property, an element, a `super`
property and a private field; every compound assignment on each kind of reference with
a throwing right operand; the logical assignments; shifts and powers by counts that do
not fit 64 bits; seven further mutants.

Rulings of correction 2, which the unit built in `6268f8c2`:

- Six of the seven cases join the unit; the seventh held what the unit's power test
  holds and was dropped. Both byte checks are exact: the readings of two later runs are
  equal. Five mutants each fail a named test in both collection modes, among them one
  refused power in a hundred keeping its temporary.

No third pass, by the wave's budget of two. What I read on `6268f8c2` myself: the tree
is clean; `grep -ci adversary` reads 0 in both test files; 35 `#[test]` in
`bigint_arithmetic.rs`; the diff of the engine outside tests: the last `match` of
`apply_string_or_numeric_binary_operator` with a `keep` and `release` of the left
numeric around the right operand's ToNumeric (one more pair for every numeric binary
operation, also of two Numbers), `bit_not` and `increment` calling out to functions of
their own, `numeric_number` deleted, and `ops/bigint.rs` with `lower_bound_and_cost` and
`compute` as free functions. The unit's runs on that head: the filter of three test
modules 80 passed in both collection modes, `cargo fmt --all -- --check` and `task
clippy` exit 0; the part run of test262, 1,279 cases and 2,381 runs, all passed (`passed
1279 bound 1279 B 1246 F 33 R 0`). On `37048abe`, the last head with a change under
`crates/swell/src`: the library tests of the engine 307 and 303 passed in the two
modes, `host-requirements-check` reads `211 test, 14 pending`, `site-data-check` exit 0.
The stack lane ran on `777b3993`, exit 0. CPU seconds alone, lowest of three, with a
collection at every safe point: the power test 1.342 s, two edge tests 1.211 and 1.188
s, no other over 1 s; none over 0.5 s in the default mode.

What follows at the merge: the join with the two sibling units (the line `PENDING` of
`bigint_values.rs`, the generated `tests/main.rs`, `website/data/status.json`), the full
test262 run and the gate on the merged head, the stack lane.
