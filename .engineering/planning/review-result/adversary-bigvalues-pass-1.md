---
format: aep.planning-md/3
id: review-result:adversary-bigvalues-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit bigvalues: red, 22 cases, 2 failing, 7 findings, 9 mutants the unit''s tests miss'
relations:
- reviews: story:bigint-values-and-literals
revision: 1
---
Adversary pass 1 on the unit bigvalues of wave big-3, on impl/bigvalues at 65dd35e7 (the unit's work), 2026-11-29.
The adversary's own report follows as it was given.

unit: bigvalues
verdict: red
cases: executed 38→60, red 2
origin: introduced 7, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave3/bigvalues/adversary-1 (logs run1–run15, saved originals in `orig/`, copies of the case files)
needs-coordinator: yes

The two red cases are F1 and F2. The other 20 cases pass on head `65dd35e7`. The tree is at the head plus my cases only. `git status --short` shows ` M crates/compiler/src/lib.rs` and ` M crates/swell/tests/bigint_values.rs`, both additions only. Every implementation file I planted a mutant in matches its saved copy (`cmp`).

**Findings**

1. **F1: 44 script sources end in `Terminated(EngineFault)`** (`bigint_values.rs:1039`, red in both modes). Before this unit, these scripts got the lexer's refusal; now they fault the agent. The unit's report names two fault places; there are six:
   - `ops/operators.rs:117`: every binary arithmetic, bitwise and shift operator, `+=`, and `1n + 1`.
   - `interp/dispatch.rs:1588` (`numeric_number`, so `~`) and `:1140` (`++`, `--`). Owner: `bigint-arithmetic-and-bitwise-operators`.
   - `ops/conversion.rs:334`, ToObject: `1n.toString()`, `1n?.x`, `Object(1n)`, `Object.keys(1n)`, for-in, spread, destructuring, `with`, sloppy `.call(1n)`, `Array.prototype.map.call(1n)`, `[1n].toLocaleString()`, `` `${Object(1n)}` ``. Owner: `bigint-constructor-and-prototype`.
   - `builtins/number.rs:287` (`Number(1n)`) and `builtins/json/mod.rs:456` (every `JSON.stringify` path). Owner: `bigint-json-number-and-joined-cases`.
   - The coordinator should know that until those stories merge, `main` faults on any such script.

2. **F2: converting a literal at run time charges no step** (`bigint_values.rs:785`, red in both modes; `compiler/src/lib.rs:945`).
   - `eval` of a 50,000-digit literal does 1,628,671 limb operations, but it ends `Normal` under a budget of 70,001 steps.
   - `engine.md:827` says "a step per limb operation for `BigInt`"; `:2706` says the engine "precharges steps".
   - One eval of 200,000 digits took 264 ms in a debug build in a pool job. 1,000,000 digits cost 194,496,290 limb operations.
   - No interrupt poll runs inside the conversion. Owner: this story.

3. **F3: removing the key table's sweep (`heap/collect.rs:440`) leaves all 10 of the unit's tests green.**
   - With the sweep removed, `adversary_the_key_table_sweep_credits_the_limb_copies` reads 792,317 against 758,757 bytes: the limb copies of dead keys stay charged.
   - `adversary_a_bigint_held_by_each_holder_survives_and_is_freed` goes red too.

4. **F4: five engine charges had no failing test.** I planted all five in one job; every one of the unit's tests stayed green. Each case below reads only its own charge:
   - copy at `Instruction::BigInt` (`ops/bigint.rs:102`): `bigint_values.rs:633`
   - `bigint_equal` (`:180`): `:674`
   - key hash, both sites in `keyed_entries.rs`: `:706`
   - per-code-unit steps of ToString (`:158`): `:740`
   - the `bigint_charge` temporary (`:77`): `:773`, planted alone

   Each case is red under its mutant and green on head.

5. **F5: three compiler charges had no failing test; the unit named two of them.**
   - The pool's map entry: `adversary_the_bigint_pool_map_entries_are_charged` reads a high-water mark of 2,628,339 against a floor of 3,087,528.
   - The `from_radix_digits_cost` scratch: `adversary_the_conversion_scratch_of_a_literal_is_charged` reads 43,045 against 110,040 plus the copies.
   - The decimal conversion of a BigInt property name (`resolve.rs:3102`), which the unit did not name: `adversary_the_decimal_text_of_a_bigint_property_name_is_charged` is red.
   - Each mutant was planted alone. All 10 of the unit's compiler tests stayed green.

6. **F6 (note): loose equality gives a wrong answer with no error.** `1n == 1`, `1n == '1'` and `1n == true` answer `false` (`ops/testing.rs:190`). `1n < 2n` throws a TypeError whose message does not name the later story. Owner: `bigint-comparison-and-loose-equality`.

7. **F7 (note, design): `eval` can build a BigInt of any size under any `bigint_bits`.** `bigint_constant` calls `new_bigint(value, false)` (`ops/bigint.rs:112`). The limits row in `host-interface.md:195` says the limit covers a BigInt "computed or converted at run time". The story decided literals are not limited. Whether eval-built literals should be is a decision for the operator.

**Cases added** (all uncommitted)

In `crates/swell/tests/bigint_values.rs`, 16 tests plus 3 helpers:
- `adversary_the_key_table_sweep_credits_the_limb_copies`
- `adversary_a_second_round_of_keys_reuses_the_key_table_room`
- `adversary_key_bigints_across_collections`
- `adversary_a_bigint_held_by_each_holder_survives_and_is_freed`
- `adversary_the_copy_of_a_long_literal_is_charged_a_step_per_limb`
- `adversary_strict_equality_of_long_bigints_is_charged_a_step_per_limb`
- `adversary_a_long_key_is_charged_a_step_per_limb`
- `adversary_to_string_charges_a_step_per_code_unit`
- `adversary_the_temporary_of_a_negation_is_charged`
- `adversary_eval_of_a_long_literal_charges_its_conversion`
- `adversary_negation_at_the_edges_of_bigint_bits`
- `adversary_literal_forms_parse_or_are_syntax_errors`
- `adversary_long_literals_in_every_radix_agree`
- `adversary_property_names_of_bigint_literals_are_decimal_text`
- `adversary_to_string_and_to_property_key_in_every_place`
- `adversary_no_script_reaches_an_engine_fault`

In `crates/compiler/src/lib.rs` `mod tests`:
- `adversary_one_value_in_five_radixes_is_one_pool_entry`
- `adversary_a_long_literal_is_charged_as_the_walk_counts`
- `adversary_the_conversion_scratch_of_a_literal_is_charged`
- `adversary_the_decimal_text_of_a_bigint_property_name_is_charged`
- `adversary_the_bigint_pool_map_entries_are_charged`
- `adversary_a_refused_charge_around_bigint_literals_credits_everything`

**What held up**
- **Key table (item 5):**
  - Keys stay correct across collections, `clear`, `delete`, iteration, two `Map`s and a `WeakMap` value. `1n`, `1` and `"1"` are three keys; `0n` and `-0n` are one.
  - 10,000 dead keys leave 4,376,342 bytes charged (arena capacity and the table's room); a second round adds 0.
- **Collector (item 4):** after all seven holders were dropped, `live_bytes` read 568,257 against 567,617 before.
- **Frontend and values (items 1–2):** every valid literal form and its value; 29 invalid forms each give a SyntaxError, none the old refusal. Long literals in every radix match `swell-num`. Property names are the decimal text, including `9007199254740993n`.
- **Host interface (item 8):** `surface.txt` is unchanged from the base.
- **Old refusal tests (item 10):** `interrupt.rs` and `dynamic_function.rs` still assert what they asserted, on the slice-18 source.
- **Loop test at 40 (item 11):** default mode, 10,000 negations, still catches a partial sweep. The collect-mode run alone cannot show a collection during the script.

**Commands** (all in the worktree, through the pool)
- `SLOT_TIMEOUT=30m cargo nextest run --locked -p swell --test main -E 'test(/^bigint_values::/) | test(/^host_objects::/)'`
  - run14, default: `44 tests run: 42 passed, 2 failed`.
  - run15, with `--features collect-every-safe-point`: `44 tests run: 42 passed, 2 failed`.
- `cargo nextest run --locked -p swell-compiler --lib` (run13, head): `16 tests run: 16 passed`.
- Engine mutant runs:
  - run6, five step charges and the key-table sweep planted together: `27 tests run: 18 passed, 9 failed`, every unit test passed.
  - run7, `bigint_charge` temporary planted alone: `1 test run: 0 passed, 1 failed`.
- Compiler mutant runs:
  - run8, map-entry and property-name charges: `16 tests run: 15 passed, 1 failed`.
  - run11, property-name charge alone, revised case: `0 passed, 1 failed`.
  - run12, scratch charge alone: `16 tests run: 14 passed, 2 failed`.
- Earlier runs (run1–run5, run9, run10) were drafts of the cases.

**Times:** nextest wall times on the loaded node; I did not measure CPU per test. No case was over 1 s in default mode. In collect mode the slowest were `adversary_the_temporary_of_a_negation_is_charged` at 1.907 s and `adversary_literal_forms_parse_or_are_syntax_errors` at 1.720 s.

**Not attacked**
- Module code (export and import name positions, module bindings) and class fields.
- Host data without `trace` beyond what HOST-219 covers.
- The stack lane and `SWELL_FULL_COUNTS`.
- Item-9 mutants I did not plant, judged from the tests by reading:
  - caught by the unit's tests: `0n` truthy (`!0n`), equality ignoring the sign (`1n !== -1n`), the leaf mark left out (`bigints_made_in_a_loop_are_collected`), the property name taken from the source text (`({ 0x10n: 1 })["16"]`).
  - equivalent mutants: the key hash leaving out the sign (equality still compares it), `-0n` (`swell-num` normalizes it), one record shared between evaluations (no operation is in place).
  - a pool keyed by text: the unit's test misses it; `adversary_one_value_in_five_radixes_is_one_pool_entry` covers it.

```findings
- file: crates/swell/tests/bigint_values.rs
  line: 1039
  category: acceptance
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 44 scripts with a BigInt now end in Terminated(EngineFault) at six places (operators.rs:117, dispatch.rs numeric_number and increment, conversion.rs:334 ToObject, number.rs:287, json/mod.rs:456) where the base gave the lexer refusal, and the unit's report names two of them.
- file: crates/compiler/src/lib.rs
  line: 945
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: The run-time conversion of a literal in eval or Function charges no step and polls no interrupt, so 1,628,671 limb operations for 50,000 digits pass a budget of 70,001 steps against engine.md lines 827 and 2706.
- file: crates/swell/src/heap/collect.rs
  line: 440
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Removing the key table's sweep leaves every unit test green while the limb copies of dead keys stay charged (792,317 against 758,757 bytes), caught now by adversary_the_key_table_sweep_credits_the_limb_copies.
- file: crates/swell/src/ops/bigint.rs
  line: 77
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: The step charges of the literal copy, bigint_equal, the key hash and ToString code units and the bigint_charge temporary had no failing test, and each now has an adversary case that is red under its mutant and green on the head.
- file: crates/compiler/src/resolve.rs
  line: 3102
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: The compile-time charges of the from_radix scratch, the pool's map entry and the decimal conversion of a BigInt property name (the last not named by the unit) had no failing test, and each is now caught by an adversary case.
- file: crates/swell/src/ops/testing.rs
  line: 190
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 1n == 1, 1n == '1' and 1n == true answer false with no error, and 1n < 2n throws a TypeError that does not name the later story, both for bigint-comparison-and-loose-equality.
- file: crates/swell/src/ops/bigint.rs
  line: 112
  category: judgement
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: A literal built by eval at run time is not limited by bigint_bits, though host-interface.md line 195 says the limit covers a BigInt computed or converted at run time, so whether eval-built literals are limited is a decision for the operator.
```
