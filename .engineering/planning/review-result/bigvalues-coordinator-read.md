---
format: aep.planning-md/3
id: review-result:bigvalues-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit bigvalues after two adversary passes: ready to merge'
relations:
- reviews: story:bigint-values-and-literals
revision: 1
---
Coordinator's read of the unit `bigvalues` (`story:bigint-values-and-literals`, wave big-3,
slice 12, order 7) after two adversary passes and two corrections, 2026-11-29. Verdict:
ready to merge into the wave branch.

What the unit is. BigInt values in the engine: the lexer reads the literals (`1n`,
`0x1Fn`, `0o17n`, `0b101n`, `1_000n`), the compiler keeps each literal's value once in a
constant pool (`Code::bigints`, `Instruction::BigInt`), the heap has an arena of BigInt
records that the collector traces and sweeps, and `typeof`, `!`, ToString, property keys,
`===`, `Object.is`, `switch`, unary `-` and the keys of `Map` and `Set` work on them. The
operators, ToObject, `Number` and `JSON.stringify` of a BigInt are the later stories of
slice 12.

The branch `impl/bigvalues`, base `5f09f906`, head `74a3eab6`, three commits of its own and
one merge; against the wave branch at `286cc708` 37 files, 2,802 lines added and 88
removed; `crates/swell/tests/bigint_values.rs` 1,487 lines with 33 tests, 18 tests in the
compiler's `mod tests`:

- `65dd35e7`, the unit's work (33 files, 1,355 lines added and 82 removed; 11 new tests).
- `489781ef`, correction 1 (7 files, 1,138 lines added and 13 removed).
- `5f09dd83`, the merge of the wave branch at `286cc708` (no file of the unit conflicted).
- `74a3eab6`, correction 2 (3 files, 317 lines added and 1 removed).

The choice the story left to the unit: the keys of `Map` and `Set` are interned in a table
of key BigInts beside the atom table, one key BigInt per value, each entry owning a copy
of the limbs and holding the key's handle weakly; the keyed table's trace keeps the key
alive and the sweep drops the entries whose BigInt died.

Pass 1 (on `65dd35e7`): red, 22 cases added, 2 failing, 7 findings, all of the unit, 9
mutants planted that passed the unit's 11 tests. What failed: 44 sources with a BigInt
ended in `Terminated(EngineFault)` at six places the later stories own; `eval` of a long
literal converted its digits with no step charged. The mutants: the sweep of the key
table, five charges of the engine and three of the compiler. What held: the forms of the
literals with the 29 refused ones, the radixes, the property names, ToString and
ToPropertyKey in every place, the edges of `bigint_bits` for negation, a BigInt held by
each kind of holder across collections, one pool entry for one value in five radixes.

Rulings of correction 1, which the unit built in `489781ef`:

- The conversion of a literal at run time is charged in steps before it is done. The
  frontend's ledger has a step channel (`Ledger::steps`, a provided method that charges
  nothing by default; `Stop::StepBudget`); the compiler charges the steps of
  `from_radix_digits_cost` before a literal's conversion and those of `to_radix_cost`
  before the decimal text of a BigInt property name; `Agent::entry_ledger` charges the
  running entry's budget for `eval` and the `Function` constructors and reads the
  interrupt first. A refusal ends the run in `Terminated(StepBudget)`. The conversion
  polls no interrupt: its charge keeps it short.
- The six places stay as the story leaves them, and one test holds the list:
  `no_script_with_a_bigint_reaches_an_engine_fault` keeps the 44 sources, each with the
  story that owns its arm, and a list `PENDING` of three stories; a later story takes its
  name out of the list as its first step, and the close of the slice asserts the list is
  empty. Five answers of comparison and loose equality are in a second table that
  `story:bigint-comparison-and-loose-equality` changes.
- A literal is not limited by `bigint_bits`, also in `eval` code: its source text bounds
  it, and its conversion is paid in steps. Every BigInt computed at run time is limited.
- The 22 cases join the unit; two were cut for their CPU seconds with a collection at
  every safe point, two rows were dropped as duplicates. Ten mutants, the nine of the
  pass and the one of the step charge, each fail a named test.

Pass 2 (on `5f09dd83`): no failing case among 9 added, 6 findings, all of the unit, 3
mutants of the correction that passed the unit's tests. All 7 findings of pass 1 were
closed; no assertion of the 22 cases was weakened. The mutants: the steps charged after
the conversion in place of before; no steps for a property name; `Function` compiling
with the ledger that charges no step. The other findings: no deterministic case reaches
the interrupt read of `entry_ledger`; a host's compile of a long literal outside an entry
charges no step and reads no interrupt during the conversion (1,000,000 digits took
230.6 ms in a release build against 9.1 ms for a Number literal of that length, growing
about with the power 1.55 of the digit count); a method named by a BigInt literal is
converted and charged twice.

Rulings of correction 2, which the unit built in `74a3eab6`:

- Eight of the nine cases join the unit; the ninth only printed times and is deleted.
  Each of the three mutants fails a named test: the refused step charge that comes
  before the conversion, the steps of a property name charged once, and `Function` with
  the indirect `eval` charging the conversion.
- The interrupt read of `entry_ledger` stays untested: within one thread the interrupt
  is always read earlier.
- The host's compile outside an entry is not changed in this unit. The doc comment of
  `Agent::ledger` says what is so; the backlog draft is
  `story:a-host-compile-of-a-long-bigint-literal-is-bounded-in-time`.
- The doubled charge of a method name stays, held by a test of its own, so a change that
  converts the name once is seen.

No third pass, by the wave's budget of two. What I read on `74a3eab6` myself: the tree is
clean; `grep -c adversary` reads 0 in both test files; 33 `#[test]` in
`bigint_values.rs`; the diff of correction 2 touches two test regions and four lines of a
doc comment in `crates/swell/src/script.rs`. The unit's runs on that head: the engine
filter of seven test modules 140 passed in both collection modes, the compiler's library
tests 19 passed, `cargo fmt --all -- --check` and `task clippy` exit 0. On `5f09dd83`,
the last head with a change of the engine's code: the library tests of the engine 307
and 303 passed in the two modes, the syntax tests 133, the stack lane exit 0. No test
the unit took over runs over 0.5 s of wall time in either mode on the last head.

What follows at the merge: the full test262 run and the gate on the merged head, the
stack lane, the sentence of the host-interface page on the bound of a literal, and the
lines of `conformance/test262/later-parts.tsv` that name the old refusal.
