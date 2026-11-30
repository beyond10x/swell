---
format: aep.planning-md/3
id: review-result:adversary-tafind-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit tafind: no wrong answer; six mutants failed only the part run, the two releases of the kept stack were held by no test of the unit; corrected'
relations:
- reviews: story:typed-array-find-methods
revision: 1
---
Adversary pass 1 on the unit tafind of wave big-4, on impl/tafind at 1a7b6877 (before the correction 2bdc334c), 2026-11-30.
The adversary's own report follows as it was given.

```
unit: tafind
verdict: red
cases: executed 3→15 (12 of mine; 3 of the unit's pass in both modes), red 0 at the head
origin: introduced 4, pre-existing 0, undecided 0
wrote-outside-worktree: none (my files are under the scratch directory beside the unit's brief, in `adversary-1`)
needs-coordinator: no
```

I found no defect in the implementation. The head passes all 12 of my cases and the unit's 3, in both modes. The verdict is red because the gate's three tests leave several mutants alive, and some of those mutants are real defects.

Item 1: the code matches the pinned draft step by step. It checks `this` first, then the predicate, including over length 0. It reads the length once and passes `(value, 𝔽(k), O)` with `thisArg`. The first true answer ends the walk, `-1` or `undefined` come back when none matches, and `findLast` starts at length−1. In the pin, FindViaPredicate is 23.1.3.12.1; the brief's "7.3.37" is wrong. The code cites the anchors, which do exist in the pin.

Findings:

1. **Six mutants survive the gate and only the test262 part run kills them.** Each is a defect in `find.rs`.
   - `thisArg` replaced by `undefined` (line 125): 16 part-run failures.
   - Predicate check skipped when `length > 0` fails (line 101): 16.
   - ToBoolean replaced by `== true` (line 130): 16.
   - `findLastIndex` walks ascending (line 66): 20.
   - The `O` argument replaced by `undefined`: 24.
   - Answer re-read after the call (line 131): 8.
   - The gate's three tests stay green on all six. My `adversary_clause_steps*`, `adversary_receivers` and `adversary_handles_across_calls` kill them.
   - Origin: introduced.
2. **Removing the outer `self.release(mark)` (line 77) survives all of the unit's tests and the default mode.** It leaks the kept typed array on every call. Only my `adversary_a_throwing_predicate_leaves_nothing` turns red, and only with a collection at every safe point. Origin: introduced.
3. **Removing the per-index `agent.release(mark)` (line 133) survives everything the unit has.** The kept stack then grows by one element per index. A 2^16-element `BigInt64Array` under a 5 MiB memory budget ends in `Terminated(MemoryBudget)`. My `adversary_a_long_bigint_walk_holds_one_element_at_a_time` kills it. Origin: introduced.
4. **Note on the module doc.** `find.rs:10` says the element is "read again from the array after the predicate has run". The code reads it before the call. The next index is read after the previous call returns. Origin: introduced.
5. **Mutants that cannot go red.**
   - Removing the element keep (line 120) or the typed-array keep (line 61) survives, including with my bound-function, Proxy-`apply`, host-function and `Reflect.apply` predicates and an unheld `thisArg`. The arguments and `this` are rooted by the builtin activation (`builtin_function.rs:855-863`, traced in `trace_roots`). Script callees get an activation (`interp/mod.rs:165-177`), and `proxy_call` holds them with `with_kept_arguments` (`proxy.rs:1054-1061`). Nothing allocates between the call's return and the release. I agree with the unit that both are equivalent.
   - Checking the predicate before `this` is validated (not in the brief's list) survives even the part run. Both throw `TypeError`, and only the message differs. My `adversary_clause_steps` pins it by message.
   - `Err(agent.fault())` at line 114 cannot be reached. The index is below a length that came from a `usize`, so `usize::try_from(u64)` always succeeds.

Items 2 to 5 and 7: no defect found.
- **Buffer changes.** A predicate that detaches, shrinks or grows the buffer, or leaves the array out of bounds, passes. The walk visits all indices of the first length and passes `undefined` for gone indices. Writes ahead and a throw at the n-th index behave as the clause says, and length-tracking arrays pass.
- **Value kept across the call.** Under a collection at every safe point, a BigInt `find` or `findLast` answer survives later allocation. `-0` and NaN reach the predicate and the answer (`Object.is`).
- **NaN payload.** It comes back canonical (`7ff80000:0`). The spec leaves this implementation-defined.
- **Budgets.** All four methods end in the step budget on 2^17 elements of `BigInt64Array` and `Float64Array` (2^11 with a collection at every safe point), and the agent stays usable.
- **Kept stack.** After 3000 throwing and non-throwing calls, `live_bytes()` is unchanged after each round. `heap_bytes()` is flat from round 4 to 5, and it grew once from round 1 to 2 (the arena high-water mark). A first version that compared round 1 to round 2 was red for that reason.
- **Shape.** `length` is 1, `name` is right, there is no `prototype`, `new` throws, and the attributes are writable and configurable but not enumerable. The four keys are consecutive in `Reflect.ownKeys`, in the order of `realm_places.txt`.
- **Not tested in the gate.** The shape is only covered by the part run (`length.js`, `name.js`, `prop-desc.js`, `not-a-constructor.js`).

My ten mutants (planted in `find.rs`, then removed) and what kills them:
- **Gate's three tests kill:**
  - the walk stopping at the first false;
  - `findLast` starting at `length`;
  - index passed off by one;
  - element read once before the loop (`find_holds_what_it_reads_across_a_predicate_that_allocates`);
  - `findIndex` answering `-1` for index 0;
  - arguments `value` and index swapped;
  - the per-index step charge removed (`each_index_of_a_find_walk_charges_its_step`);
  - the walk capped at 3 elements.
- **Only the part run kills:** the six mutants of finding 1.
- **Only my cases kill:** findings 2 and 3, and the order of `this` against predicate checks.

CPU seconds, alone on the build node (user + system):

| Test | Default | Collect |
|---|---|---|
| `each_index_of_a_find_walk_charges_its_step` | 0.09 | 1.13 |
| `find_over_a_long_typed_array_ends_in_the_step_budget` | 0.57 | 0.58 |
| `find_holds_what_it_reads_across_a_predicate_that_allocates`, 5 runs | 0.02 to 0.03 | 1.361 to 1.398 |

- **Third test.** The unit did not read its CPU. It reads 1.13 with a collection at every safe point, under the 1.6 s mark.
- **Largest test.** The holds test is the largest and stays under 1.6 s in all five runs.
- **My cases.** Each of mine is under 2 s in both modes, apart from `adversary_a_throwing_predicate_leaves_nothing`, which read 1.76 s of CPU in the collect mode (rows read before that test was reduced to 3 iterations per round for the collect run). The long BigInt walk test reads 0.41 s in the default mode and returns early in the collect mode.

Cases added (uncommitted copy in the scratch directory, `adversary-1/adversary_tafind.rs`, plus `main.rs.diff`; removed from the tree so that it ends clean). In the tree they were `crates/swell/tests/adversary_tafind.rs`, registered in `crates/swell/tests/main.rs`.
- `adversary_shape_of_the_four`
- `adversary_clause_steps`
- `adversary_clause_steps_b`
- `adversary_floats`
- `adversary_buffer_changes`
- `adversary_receivers`
- `adversary_handles_across_calls`
- `adversary_a_throwing_predicate_leaves_nothing`
- `adversary_budget_over_other_element_types`
- `adversary_a_long_bigint_walk_holds_one_element_at_a_time`

Commands and results, all in the pool unless noted:
- **Default mode.** `cargo nextest run -p swell --test main -E 'test(/^adversary_tafind::/)'` gave 8 passed after I fixed my expectations (all 8 my own); after adding the long BigInt walk case it was 1 passed.
- **Collect mode.** `--features collect-every-safe-point` over my cases plus `typed_array_find::` gave 12 passed, exit 0.
- **CPU.** One pool job per mode, as in the table above.
- **Mutants, gate tests plus mine.** Nineteen runs in `mut-a.log`. The long BigInt walk case turned `m11` red (`Terminated(MemoryBudget)`).
- **Part run on the head.** `passed 3168 bound 3168 B 3012 F 156 R 0`, check exit 0, 26 s wall in its job.
- **Part run on seven mutants (156 story cases).** `thisArg` dropped, non-callable check skipped over length 0, strict ToBoolean, `findLastIndex` ascending, `O` argument dropped and answer re-read all fail. The `this`/predicate order mutant passes.
- **Formatting.** `cargo fmt --all -- --check` flags only my case file. It reports no diff in any of the unit's 7 files.

Not attacked:
- `findIndex`, `findLast` and `findLastIndex` mutants of every one of the ten kinds. I ran each kind on the shared walk once.
- Cross-realm `this`.
- Typed arrays over a `SharedArrayBuffer`. This engine has none yet; the case printed `nosab`.
- `subarray`, which does not exist yet.
- The whole workspace, `task test262` and `test-realm-sizes`, as the brief's bounds say.

```findings
- file: crates/swell/src/builtins/typed_array/find.rs
  line: 125
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: The gate's three tests miss six mutants (thisArg dropped, no TypeError for a non-callable predicate over length 0, strict ToBoolean, findLastIndex ascending, O argument undefined, answer re-read after the call) that only the test262 part run kills.
- file: crates/swell/src/builtins/typed_array/find.rs
  line: 77
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: Removing the outer release of the kept typed array survives every test of the unit and the default mode; only a collect-mode check of 500 throwing calls against live_bytes turns it red.
- file: crates/swell/src/builtins/typed_array/find.rs
  line: 133
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: Removing the per-index release of the kept element survives every test of the unit; a 2^16-element BigInt64Array walk under a 5 MiB memory budget ends in MemoryBudget with it and passes without it.
- file: crates/swell/src/builtins/typed_array/find.rs
  line: 10
  category: contract-drift
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: The module doc says the element is read again after the predicate has run, while the code reads each element before its call and the next one after the previous call returns.
- file: crates/swell/src/builtins/typed_array/find.rs
  line: 120
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: The keeps of the element and of the typed array cannot be turned red because the activation of the builtin, the activation of a script callee and proxy_call hold this, the arguments and the element across the call (builtin_function.rs:855, interp/mod.rs:177, proxy.rs:1054).
- file: crates/swell/src/builtins/typed_array/find.rs
  line: 114
  category: boundary
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: Err(agent.fault()) for an index that does not fit is unreachable by any script because the index is below a usize length and usize::try_from(u64) of it always succeeds.
- file: crates/swell/src/builtins/typed_array/find.rs
  line: 57
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: Checking the predicate before validating this survives the part run too because both throw TypeError and only the message differs; only a message test can pin the order.
```
