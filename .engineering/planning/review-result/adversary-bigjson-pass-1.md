---
format: aep.planning-md/3
id: review-result:adversary-bigjson-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit bigjson: green, 16 cases, none failing, 3 findings, 1 mutant the unit''s tests miss, equivalent'
relations:
- reviews: story:bigint-json-number-and-joined-cases
revision: 1
---
Adversary pass 1 on the unit bigjson of wave big-3, on impl/bigjson at 5b122a72 (the unit's work), 2026-11-29.
The adversary's own report follows as it was given.

unit: bigjson
verdict: green
cases: executed 39→55, red 0
origin: introduced 2, pre-existing 1, undecided 0
wrote-outside-worktree: <scratch>/wave3/bigjson/adversary-1/ (logs, scripts, saved originals, mutant files)
needs-coordinator: no

I found no failing case. All 16 new cases pass in both modes, on head `5b122a72`. Every brief attack except point 9's `import()` was run. The unit's claim holds: throwing the TypeError at step 4 instead of step 10 makes no difference a script can see. Between steps 4 and 10 the pinned draft only checks the value's type. The error kind, its realm, its message and the order of logged calls are the same at 9 places, for `1n`, `Object(1n)` and a large BigInt object. Another realm and a `toJSON` chain around `reentry_depth` give the same answers too. 13 of the 14 mutants fail on at least one of the unit's own tests; the 14th cannot be caught (finding 2).

**Findings**
1. **The `Number` constructor's frame grew** (point 7). In the `stack-debug` build, read by `objdump` in a pool job:
   - `number_constructor`: 0x1a8 = 424 bytes on the base, 0x218 = 536 on the head (+112).
   - `json_serialize_property`: 0x798 = 1,952 on both, as the unit reported.
   - `bigint_to_number` (new): 0x1c8 = 456. It calls no script, so no re-entry goes through it.
   
   It reaches `new Number(o)` when `o.valueOf` or a `prototype` getter runs script. The path is far below the `toJSON` path, so the stack constant still holds. Origin: introduced, `number.rs:286`.
2. **One mutant cannot be caught** (point 8): the step charge moved after the conversion (`number.rs:316`). The outcome is still `Terminated(StepBudget)` with the same step count, and `to_f64` allocates nothing, so no script or host can see the difference. Origin: introduced (the unit's code; nothing to fix).
3. **Two rows of the fault table do not give the specification's answer** (point 9). `new WeakRef(1n)` and `new FinalizationRegistry(...).register(1n, 1)` throw a `ReferenceError`, because neither global exists in the engine. The specification's answer is a TypeError. It is not a BigInt arm. Origin: pre-existing (`bigint_values.rs:1212-1217`). I read every other row of the table against the specification and found nothing wrong.

**What was measured**
- **`Number` steps**: the steps grow by the limb count minus one (2 limbs 11 steps, 16 limbs 25, 16,384 limbs 16,393, one limb 10). So the whole length is charged, which is more than `to_f64` reads. A budget one step short ends in `StepBudget` and the same agent answers its next entry.
- **`JSON.stringify` steps**: every budget from 40 below the entry's steps to one below ends in `StepBudget`; at the full budget it answers the TypeError. An array of 10,000 BigInts takes 23 steps, the same as an array of one.
- **Memory budget**: with the heap full, `1n` and `Object(1n)` are refused twice, then answer once 2 links are freed. Each refusal gives back everything (live bytes after a collection are the same as before) and the agent answers.
- **The `toJSON` lookup wrapper**: live bytes read 296,186 after one call, again after one call, and after 10,000 calls.
- **`Number` rounding**: 212 values checked against a rounding written in the test itself, including all the edge values the brief names. All match.
- **Collections**: no fault from a BigInt held only by an operator while the other operand's `valueOf` allocates and collects, for 16 operators, `Number` and `JSON.stringify`.

**Mutants** (`mutants.txt`), each planted alone and put back byte-equal:
- J1 step 2 skipped for a BigInt: 7 tests red. J2 wrapper as the getter's receiver: 2. J3 key argument dropped: 5. J4 replacer before `toJSON`: 2.
- J5 step 4 answers `null`: 11. J6 error made in the wrapper's realm: 2. J7 unwrap only this realm's wrapper: 3.
- N1 ties away from zero: 3. N2 sign lost: 3. N3 largest finite Number instead of Infinity: 3. N4 BigInt object faults: 3.
- N5 charge after the conversion: 0 red (finding 2). N6 one-limb charge for every length: 2. P1 `PENDING` given its entry back: 1 (the fault table).

**Cases added**, uncommitted, in `<trees>/swell-impl-bigjson/crates/swell/tests/builtins_bigint_json_and_number.rs`:
- `adversary_step_four_and_step_ten_answer_alike_at_every_place`
- `adversary_another_realm_reaches_step_four_and_step_ten_alike`
- `adversary_to_json_of_a_bigint_in_every_form`
- `adversary_replacer_and_the_rest_of_json`
- `adversary_a_to_json_chain_at_the_reentry_depth`
- `adversary_number_of_a_bigint_against_a_reference_rounding`
- `adversary_number_through_conversions_and_what_still_throws`
- `adversary_joined_operators_in_every_form`
- `adversary_joined_unary_update_compound_and_mixing`
- `adversary_fresh_bigints_across_collections_in_conversions`
- `adversary_number_steps_by_limbs_and_refused_one_short`
- `adversary_json_stringify_step_budgets`
- `adversary_json_stringify_at_the_memory_budget`
- `adversary_the_lookup_wrapper_is_given_back`
- `adversary_bigint_places_no_story_named`
- `adversary_wrapper_conversions_follow_the_prototype`

With a collection at every safe point, several cases run fewer of their inputs so they stay under 2 CPU seconds.

**CPU seconds**, lowest of three, in a pool job on the build node:
- The unit's two largest: `operators_read_a_bigint_through_a_wrapper_or_value_of` 0.162 default; `number_of_a_bigint_rounds_to_nearest_even` 0.399 collect. Both are under 1.125 and 1.5, so no finding.
- My cases: none over 1 s in default mode. In collect mode, `adversary_joined_operators_in_every_form` takes 1.249 and `adversary_json_stringify_at_the_memory_budget` 1.807, close to the 2 s bound. Sums: 2.00 default, 9.61 collect.

**Commands and result lines**
- Unit and adversary cases, default (last run): `55 tests run: 55 passed, 2155 skipped`, exit 0.
- The same, `--features collect-every-safe-point`: `55 tests run: 55 passed, 2127 skipped`, exit 0.
- Story's acceptance filter, default: `142 tests run: 142 passed, 2068 skipped`, exit 0.
- Story's acceptance filter, collect: `142 tests run: 142 passed, 2040 skipped`, exit 0.
- `cargo fmt --all -- --check`: exit 0.
- `git diff --name-only 23e3e7f0..HEAD`: the 5 files.
- `git grep -n 'before slice 12' HEAD -- crates/swell/src`: nothing (exit 1). No `unsafe` added; nothing changed in `Cargo.lock`, the manifests, `ops`, `interp` or `crates/num`.
- `slot --timeout 30m sh -c "$(cat frame.sh)"`, base files planted, then head: exit 0 both; base files put back.
- `mutants.sh J1 … P1`: 14 runs, each `restored`.
- `git status --short`: only the test file; `git diff --stat -- crates/swell/src crates/num` prints nothing.

**Not attacked**: `import()` of a BigInt specifier; a promise's `then` callbacks (only that `Promise.resolve(1n)` makes a Promise); typed arrays (slice 13); `test-realm-sizes`, test262, the stack lane's tests and clippy.

```findings
- file: crates/swell/src/builtins/number.rs
  line: 286
  category: boundary
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The frame of number_constructor in the stack-debug build grew from 0x1a8 (424) bytes on the base to 0x218 (536) on the head, which the unit did not measure; it is far below the toJSON path, so the stack constant still holds.
- file: crates/swell/src/builtins/number.rs
  line: 316
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: Moving the to_f64_cost charge after the conversion survives every test because no script or host can see the difference (same steps, same StepBudget, nothing allocated).
- file: crates/swell/tests/bigint_values.rs
  line: 1214
  category: acceptance
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: In the fault table new WeakRef(1n) and FinalizationRegistry.register(1n) answer ReferenceError because neither global exists, not the specification's TypeError; this is not a BigInt arm.
```
