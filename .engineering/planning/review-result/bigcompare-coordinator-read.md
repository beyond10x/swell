---
format: aep.planning-md/3
id: review-result:bigcompare-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit bigcompare after two adversary passes: ready to merge'
relations:
- reviews: story:bigint-comparison-and-loose-equality
revision: 1
---
Coordinator's read of the unit `bigcompare` (`story:bigint-comparison-and-loose-equality`,
wave big-3, slice 12, order 8) after two adversary passes and two corrections, 2026-11-29.
Verdict: ready to merge into the wave branch, after the unit of the values story.

What the unit is. The BigInt steps of IsLessThan and IsLooselyEqual in
`crates/swell/src/ops/testing.rs`: `<`, `>`, `<=`, `>=`, `==` and `!=` of a BigInt with a
BigInt, with a Number exactly (`cmp_f64`; NaN and the infinities as the clauses say) and
with a String through StringToBigInt, a private function of that file whose value is a
temporary of `swell-num` and no record of the heap.

The branch `impl/bigcompare`, base `74a3eab6` (the head of the values unit), head
`f8b7ee2c`, three commits; 4 files, 1,435 lines added and 18 removed;
`crates/swell/tests/bigint_comparison.rs` 935 lines with 18 tests, 7 tests in the `mod
tests` of `ops/testing.rs`:

- `c32cb0ea`, the unit's work (4 files, 538 lines added and 18 removed; 6 tests of the
  story and one of the temporary's charge).
- `e3fb7efd`, correction 1 (2 files, 698 lines added and 8 removed).
- `f8b7ee2c`, correction 2 (2 files, 207 lines added, tests only).

Pass 1 (on `c32cb0ea`): red, 12 cases added, 1 failing, 4 findings, all of the unit, 2
mutants planted that passed the unit's tests. What failed: StringToBigInt compared only
the lower bound of the value's bit length with `bigint_bits` and never the exact length
after it computed, so with `bigint_bits` 1,000 the String of 10^302 (1,004 bits, lower
bound 997) compared with `1n` answered and did not throw. The mutants: the upper bound
checked in place of the lower one; the step charge of an order ignoring the sign. A note:
the comparison with a finite Number charges up to 15 steps also when the signs or the bit
lengths decide. What held: the orders at limb edges, a BigInt against every Number edge,
NaN and the infinities in every operator, the other types, the left operand first, the
grammar of StringToBigInt with every white space, a fresh BigInt across `valueOf` with a
collection at every safe point, an agent usable after a comparison ended from `valueOf`.

Rulings of correction 1, which the unit built in `e3fb7efd`:

- StringToBigInt compares the exact bit length with `bigint_bits` after it computes and
  throws the `RangeError` the lower bound throws, as decision 6 of the engine's design
  orders; the temporary's charge is credited on that path.
- The 12 cases join the unit, none dropped, no assertion weakened. Four mutants each fail
  a named test: the two of the pass, the exact check removed, and the exact-length path
  throwing without the credit.
- The charge against a Number stays the upper bound of `cmp_f64_cost`: the design
  precharges from a cost's upper bound. The doc comment of `bigint_number_order` says so.

Pass 2 (on `e3fb7efd`): green, no failing case among 3 added, 1 finding, a note: the
exact check made only for a value that is not negative passed the unit's tests. All 4
findings of pass 1 closed; no assertion of the 12 cases weakened; the six rows written
as `\uXXXX` hold the characters they held. The edges of the exact check held in radix 2,
8, 10 and 16, with a sign, leading zeros and white space, in all six operators with the
String on either side; the steps of an entry did not move between `c32cb0ea` and
`e3fb7efd` for a String under the limit; three further mutants of the check each failed
a test of the unit.

Ruling of correction 2, which the unit built in `f8b7ee2c`: the 3 cases join the unit;
the mutant of the note fails `the_exact_length_at_its_edge`. No code of the engine
changed.

No third pass, by the wave's budget of two. What I read on `f8b7ee2c` myself: the tree
is clean; `grep -ci adversary` reads 0 in both files; 18 `#[test]` in
`bigint_comparison.rs`; the diff of `ops/testing.rs` outside its `mod tests`: two arms in
`is_loosely_equal`, the BigInt steps of `is_less_than` with ToNumeric of each primitive,
`string_to_bigint` with both checks and the charge held by the caller until its
comparison returns, `charge_bigint_order`, `bigint_order`, `bigint_order_with` and
`bigint_number_order`, each charging before it reads limbs. The unit's runs on that head:
the filter of the two test modules and the library tests of `ops::testing` 58 passed in
both collection modes, `cargo fmt --all -- --check` and `task clippy` exit 0; the part
run of test262, 1,275 cases and 2,373 runs, all passed (`passed 1275 bound 1275 B 1241 F
34 R 0`). On `e3fb7efd`, the last head with a change of the engine's code: the library
tests of the engine 310 and 306 passed in the two modes. CPU seconds alone, lowest of
three: no test over 0.712 s in the default mode or 0.709 s with a collection at every
safe point.

What the unit leaves for others. StringToBigInt exists twice, privately: here and in the
constructor's unit, as the two stories say. The exact check after the conversion is this
unit's ruling; the constructor's unit is read against the same sentence of the design.

What follows at the merge: the join with the two sibling units (the second table of
`bigint_values.rs` and the generated `tests/main.rs`), the full test262 run and the gate
on the merged head, the stack lane.
