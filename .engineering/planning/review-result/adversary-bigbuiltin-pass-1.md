---
format: aep.planning-md/3
id: review-result:adversary-bigbuiltin-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit bigbuiltin: green, 13 cases, none failing, 7 findings, 8 mutants the unit''s tests miss'
relations:
- reviews: story:bigint-constructor-and-prototype
revision: 1
---
Adversary pass 1 on the unit bigbuiltin of wave big-3, on impl/bigbuiltin at 0e42719d (the unit's work), 2026-11-29.
The adversary's own report follows as it was given.

```
unit: bigbuiltin
verdict: green
cases: executed 44→57, red 0
origin: introduced 6, pre-existing 1, undecided 0
wrote-outside-worktree: <scratch>/wave3/bigbuiltin/adversary-1 (work files only)
needs-coordinator: no
```

No case breaks the unit against the specification. I checked every value the brief lists for the constructor, `asIntN` and `asUintN`, `toString` in every radix 2–36 (against a reference I wrote in Rust, separate from `swell-num`), the radix argument, receivers, a second realm and the wrapper. All pass in both modes. The findings are gaps in the unit's tests, shown by mutants they do not catch, plus one doc contradiction and one older cost issue.

**Findings**
1. **The limit after the conversion is untested** (`crates/swell/src/builtins/bigint.rs:264` and `:293`). With `new_bigint(..., false)` the unit's tests stay green. A result longer than `bigint_bits` then gets out: `BigInt('18446744073709551616')` at 64 bits, or `asIntN(100, <200-bit literal>)`. Only `adversary_bigint_bits_at_its_edges` goes red. This is the limit the brief asked about. Introduced.
2. **`bigint_bits` 0 is untested** (`bigint.rs:214`). With the Boolean arm unlimited the unit's tests stay green and `BigInt(true)` answers `1n`. host-interface.md says 0 allows "only `0n` results". Only my bits case goes red. Introduced.
3. **The `string_length` edge is untested** (`bigint.rs:382`). Changing `>` to `>=` survives the unit's tests: they use texts of 1,024 and 256 units against a limit of 1,000. Only `adversary_string_length_at_its_edge` goes red. Introduced.
4. **`toLocaleString` arguments are untested** (`bigint.rs:125`). A `toLocaleString` that reads its first argument as a radix survives the unit's tests. My `10n.toLocaleString(16) === '10'` catches it. Introduced.
5. **Memory holds of the conversions are untested** (`bigint.rs:256`, `:181`, `:264-265`).
   - StringToBigInt's held bytes set to zero survives the unit's tests; my new `adversary_the_temporary_of_string_to_bigint_is_held` catches it.
   - NumberToBigInt's held bytes set to zero, and StringToBigInt giving back its temporary before the record is made, survive every test, mine included.
   - Introduced.
6. **The `run_builtin` doc now contradicts itself** (`crates/swell/src/object/builtin_function.rs:831` against `:836`): "each part holds the arms of at most nine groups" and "Part d holds ten groups". `AGENTS.md:1200` says a tenth group goes into a new part. The unit already raised this in `for-coordinator.md`. Introduced.
7. **One large `toString` runs a long time without reading the interrupt** (`crates/num/src/bigint/radix.rs:224`). The conversion is quadratic in every radix, 2 and 16 included, and is charged in one go. Measured on the build node: 8,192 limbs takes 69.8M steps and 0.763 s in radix 10, 70.9M steps and 0.564 s in radix 2. From 4,096 to 8,192 limbs, both time and steps grow 4×. The steps track the time (90–150 steps per µs). Pre-existing.

**Mutants** (31 planted one at a time, each file restored and compared with the commit)
- **Caught by the unit's tests:** B1–B7, B9–B16 (B8 not planted, see below); X1 (ToBigInt with hint string, red at the order test).
  - B17, the wrapper's trace arm removed, is red in the default mode too (`a_wrapper_keeps_its_bigint_across_collect`), as well as with a collection at every safe point. The unit's claim holds.
- **Caught only by my cases:** X2, X3, X4, X5, X8, X9.
- **Caught by no test:** X7, X10, and X6. X6 changes the exponent bound from 1022 to 1023; the result is still a lower bound and the record limit still applies, so I count it as equivalent.
- **The three tests outside the story:**
  - Backtrack stack not charged: red at `regexp_objects.rs:567` (the run took 43.8 s).
  - Credit dropped (a leak): red at `:576` (`8135946` vs `7742180`).
  - Private instance not charged: red at `private_methods.rs:538` in both modes. That is the assertion the unit did not change; the changed memory-budget part would not catch it, before or after the change.
  - Escaped private name: red at `:1032`.
  - No assertion was weakened. `ROOM` is now read with the script parsed. The test does not print the loop's count, so before and after are not measured.

**Cases added** (all uncommitted, in `crates/swell/tests/builtins_bigint.rs`)
- The reference and the shared harness start at line 1036.
- Tests:
  - `adversary_constructor_and_to_bigint_against_the_specification`
  - `adversary_as_int_n_and_as_uint_n_against_a_reference` (1,218 comparisons)
  - `adversary_to_string_against_a_reference` (893)
  - `adversary_radix_argument_and_receivers`
  - `adversary_another_realm`
  - `adversary_the_wrapper_object`
  - `adversary_bigint_bits_at_its_edges`
  - `adversary_string_length_at_its_edge`
  - `adversary_refused_steps_leave_the_agent_usable`
  - `adversary_refused_memory_leaves_the_agent_usable`
  - `adversary_the_temporary_of_string_to_bigint_is_held`
  - `adversary_conversions_leave_nothing_charged`
  - `adversary_conversions_across_collections`
- Two readings, marked `#[ignore]`: `adversary_probe_heap_after_repeated_runs` and `adversary_reading_steps_against_time`.
- No case is over 1.006 CPU s in the default mode or 0.934 s with a collection at every safe point.

**Commands and results**
- The brief's filter, default: `57 tests run: 57 passed`, exit 0. With `--features collect-every-safe-point`: `57 tests run: 57 passed`, exit 0.
- `regexp_objects`, `private_methods` and `builtins_symbol_values`, default: `74 tests run: 74 passed`. Collect mode: `69 tests run: 69 passed`. The walk test and the partition test pass.
- `cargo fmt --all -- --check`: exit 0. Before I ran `rustfmt` on my test file, its diffs were the only ones.
- `git diff --name-only 74a3eab6..HEAD`: the 14 files the unit lists. No `unsafe` added, no `Cargo.toml` or `Cargo.lock` change.
- CPU seconds, lowest of three, one pool job on the build node per round (load 32 in the first, 13 in the second), default then collect:

| Test | Default | Collect |
|---|---|---|
| `to_string_in_every_radix` | 0.511 | 1.511 (load 32), 1.432 (load 13) |
| `as_int_n_and_as_uint_n` | 0.846 | 1.243 |
| `the_properties_of_the_constructor_and_the_prototype` | 0.514 | 0.808 |
| `private_methods::instances_are_charged_to_the_memory_budget` | 0.516 | 1.448 |

  None is over the bound by its lowest reading. `to_string_in_every_radix` in collect mode is within 0.07 s of the 1.5 s cut.
- The shared table, printed outcome of each source: the rows owned by this story now give the specification's answers. Examples: `[...1n]` throws a `TypeError`, `Object.is(1n, Object(1n))` is `false`, `[1n].toLocaleString()` is `"1"`. The three changed rows answer `"undefined"`, `true` and `undefined`.
- Observation, not a finding: after a collection, `heap_bytes()` grows once from the first run of a `toString` loop to the second, in radix 7 and in radix 10 alike, then stays flat over runs 2–5. `live_bytes()` stays flat. It is not a leak.

**Not attacked**
- `JSON.stringify` of a wrapper: the code falls into the wildcard arm in `builtins/json/mod.rs`, but that place belongs to the pending JSON story.
- Mutant B8 (a sign before `0x`): the code is in `swell-num` `scan_string`, and the unit's test at line 188 asserts it.
- `task test-realm-sizes`, the stack lane, test262 and the slow lane, which the brief forbids.

```findings
- file: crates/swell/src/builtins/bigint.rs
  line: 264
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: With new_bigint unlimited in StringToBigInt (264) or asIntN and asUintN (293) every unit test stays green and a BigInt longer than bigint_bits is made; only adversary_bigint_bits_at_its_edges goes red.
- file: crates/swell/src/builtins/bigint.rs
  line: 214
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: An unlimited ToBigInt of a Boolean survives the unit tests, so BigInt(true) at bigint_bits 0 would answer 1n against the only-0n contract; only the adversary bits case catches it.
- file: crates/swell/src/builtins/bigint.rs
  line: 382
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The string_length check of toString in another radix changed from > to >= survives the unit tests; adversary_string_length_at_its_edge catches it.
- file: crates/swell/src/builtins/bigint.rs
  line: 125
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: A toLocaleString that reads its first argument as a radix survives the unit tests; the adversary case 10n.toLocaleString(16) === '10' catches it.
- file: crates/swell/src/builtins/bigint.rs
  line: 256
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The held bytes of StringToBigInt zeroed survive the unit tests (caught only by the new adversary case), and the held bytes of NumberToBigInt zeroed (181) or the temporary credited before the record (264) survive every test.
- file: crates/swell/src/object/builtin_function.rs
  line: 831
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The doc of run_builtin says each part holds at most nine groups and five lines later that part d holds ten, and AGENTS.md line 1200 still says a tenth group goes into a new part.
- file: crates/num/src/bigint/radix.rs
  line: 224
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: to_radix is quadratic in every radix and charged in one go, so one toString of 8,192 limbs runs 0.763 s (69.8M steps) on the build node without reading the interrupt, growing 4x per doubling.
```
