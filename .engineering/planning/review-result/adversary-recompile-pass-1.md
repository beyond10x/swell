---
format: aep.planning-md/3
id: review-result:adversary-recompile-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit recompile: no wrong answer; a mutant that skips the owned bytes of the replaced program passed the tests; a RegExp kept the realm it was made in alive; corrected'
relations:
- reviews: story:annexb-regexp-compile
revision: 1
---
Adversary pass 1 on the unit recompile of wave big-4, on impl/recompile at cf164d0a (before the correction de4319e9), 2026-11-30.
The adversary's own report follows as it was given.

unit: recompile (story annexb-regexp-compile), branch `impl/recompile`, head `cf164d0a`, base `c4a79e4a`; findings cover that commit plus my uncommitted `adversary_*` cases
verdict: NEEDS-CHANGE (one mutant survives the unit's tests; one note)
cases: executed 101→118 (default mode; 117 in collect mode, one test is skipped there), red 1 on the tree as handed; 1 more case is red only against a planted mutant
origin: introduced 2 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 directory, `<scratch>/wave4/recompile/adversary-1/` (listed in part 6)
needs-coordinator: no

## 1. Diff stat

`git --no-pager diff --stat` shows only the test file. I touched no other path in the tree. The mutants edited `crates/swell/src/builtins/regexp/mod.rs` and I put it back from a copy after each one. `git status --short` shows only ` M crates/swell/tests/regexp_objects.rs`.

```
 crates/swell/tests/regexp_objects.rs | 766 +++++++++++++++++++++++++++++++++++
 1 file changed, 766 insertions(+)
```

## 2. Cases added

All are in `crates/swell/tests/regexp_objects.rs`, after the unit's tests, uncommitted. 17 tests, plus the helpers `adversary_long`, `adversary_long_of`, `adversary_limits`, `adversary_run`, `adversary_attempt`, `adversary_source_after` and `adversary_all_true`.

| Case | What it asserts | Now |
|---|---|---|
| `adversary_a_loop_of_compiles_of_one_source_keeps_the_bytes_to_the_byte` | `compile` with the same source 1,000 times (40 in collect mode): `heap_bytes()` and `live_bytes()` after a collection are unchanged; after the drop they are back at the base | green |
| `adversary_alternating_a_short_and_a_long_source_has_constant_readings` | Short and long in turn: both readings constant, never under the base; in-script loop of 1,000 | green |
| `adversary_a_dropped_regexp_credits_the_program_it_holds_when_it_is_freed` | Made short then compiled long, and made long then compiled short, each dropped while holding the compiled program: both readings return to the base to the byte | green; red against the skipped-`set_owned` mutant |
| `adversary_a_budget_near_the_base_ends_a_compile_loop_as_a_new_regexp_loop_does` | Memory budget of the short reading plus three long programs: a 2,000-compile loop ends `Normal`, and a later oversized allocation is still refused | green |
| `adversary_a_memory_refusal_at_every_limit_near_the_need_leaves_the_object` | Binary search for the least limit, then every 64 bytes from 4 KiB under it: after each refusal `source`, `flags`, `lastIndex`, `exec` and both byte readings are as before | green |
| `adversary_a_step_refusal_at_every_count_near_the_need_leaves_the_object` | Same with `steps_per_entry`, from need−1 down 300 steps. A refusal leaves the object either as it was or fully compiled | green |
| `adversary_a_step_refusal_of_the_constructor_leaves_the_heap` | The same sweep with `new RegExp(lp)`, as a control | green |
| `adversary_a_step_cut_leaves_the_object_old_or_fully_compiled` | A cut in the last steps never leaves the program replaced with `lastIndex` unchanged | green |
| `adversary_compile_clause_this_pattern_and_flags` | `this` not an object, a non-RegExp, a Proxy of a RegExp; the TypeError for a RegExp pattern with flags comes before any ToString; `compile(re)`, `compile(other)`, `compile()`, `compile(undefined, "g")` | green |
| `adversary_compile_clause_last_index` | A non-writable or frozen `lastIndex` throws a TypeError after the program was replaced; the return value is `this` | green |
| `adversary_compile_function_properties` | `length` 2, `name`, descriptors, not a constructor | green |
| `adversary_compile_clause_legacy_features` | Subclass, `Reflect.construct` with another `newTarget`, a Proxy of `RegExp` as `newTarget` (all TypeError); `RegExp(...)`, a literal, a bound `RegExp` and the `match`/`search`/`matchAll` RegExpCreate paths (all allowed) | green |
| `adversary_compile_across_realms` | A RegExp from another realm with this realm's `compile` and the reverse (TypeError), and each realm's `compile` on its own RegExp (allowed), including `Reflect.construct` with the other realm's `newTarget` | green |
| `adversary_compile_while_the_object_is_in_use` | `compile` inside a `replace` callback (with and without `g`), inside the `lastIndex` conversion of `exec`, inside a `flags` getter during `replace` and `split`, and inside a `matchAll` iterator loop | green |
| `adversary_compile_conversions_reenter_and_throw` | SyntaxError cases, ToString order, a throwing `toString`, and re-entry from the pattern and from the flags | green |
| `adversary_compile_keeps_its_receiver_across_the_conversions` | `this` dropped inside the conversion, with allocation churn; `Reflect.apply` and `.call` on temporaries | green |
| `adversary_a_regexp_does_not_pin_a_realm_it_was_made_in` | A RegExp from a dropped realm (prototype set to null) costs no more than a plain object | red |

Red output, captured when each case first ran (`run8-default.log` and `noset-red.log` hold the full runs):

```
regexp_objects::adversary_a_regexp_does_not_pin_a_realm_it_was_made_in
  a RegExp made in a dropped realm holds 254671 bytes more than an object
regexp_objects::adversary_a_dropped_regexp_credits_the_program_it_holds_when_it_is_freed   (skipped set_owned planted)
  panicked at regexp_objects.rs:1663:9:  left: (426223, 314690)  right: (410735, 299202)
```

My own errors on the way, each fixed and none a finding:
- 1 compile error (u32 against u64).
- 1 test bug (loop steps above the 1M budget).
- 1 infinite loop of my own scripts (hit the step budget).
- `e instanceof TypeError` across realms.
- The first sweep red (`left: 481675 right: 418379`) was a wrong claim of mine. The entry is cut after `compile` finished, so the flags and `lastIndex` read `:0`. I changed the sweep to accept the two whole states and refuse a mixed one.

## 3. Suite runs, after the cases existed

All ran on the tree with the three mutants not planted and the file restored.

| Command | Result |
|---|---|
| `cargo nextest run --locked -p swell --test main -E '<the unit's filter>'` (default) | `118 tests run: 117 passed, 1 failed` (the failure is the pin case), exit 100 |
| same with `--features collect-every-safe-point --config .cargo/collect-profile.toml --cargo-profile collect --profile default` | `117 tests run: 116 passed, 1 failed` (the pin case), exit 100 |
| `cargo nextest run --locked -p swell --test main -E 'test(/adversary_/)'` (default), last run | `16 tests run: 15 passed, 1 failed`; the 17th case was added afterwards |
| same filter, collect mode | `16 tests run: 15 passed, 1 failed` |
| `cargo nextest run --locked -p swell --lib -E 'test(regexp) \| test(arena)'` | `4 tests run: 4 passed`, exit 0 |
| `cargo nextest run --locked -p swell-test262` | `87 tests run: 87 passed`, exit 0 |
| `sizes.sh`: the unit's three tests and 8 of my cases at `SWELL_TEST_REALM_FUNCTIONS` 0, 4, 11, 17, 38, 64, 65, 96, 128, 129, 200, 201 | default: `11 tests run: 11 passed` at all 12 sizes; collect: same at all 12 |

Timing (wall seconds in the pool, not CPU, which I did not read):
- Slowest in default mode: `adversary_compile_keeps_its_receiver_across_the_conversions` at 2.1 s.
- Next: `adversary_a_loop_of_compiles…` at 1.4 s.
- Any case over 1.5 CPU seconds? Not measured, so I cannot rule it out for those two.
- In collect mode every case runs under 0.5 s.

Mutants planted (11 in the series, plus the later `set_owned` run). Each was killed except one. Names are the ones in `mutants.sh`:
- Killed by the unit's tests or mine: flags check removed, `lastIndex` not set, `lastIndex` set before the replace, return value `undefined`, `legacy_features` true for a subclass, `regexp_create` passing false, realm check replaced by `is_none`, credit of the old program removed, credit made twice, credit including the box.
- Survived: `set_owned` skipped. See finding 1.

## 4. Findings

1. **Mutant survives the unit's tests: `set_owned` skipped** (`crates/swell/src/builtins/regexp/mod.rs:682`, test at `crates/swell/tests/regexp_objects.rs:729`).
   - Measured: with `if self.heap.objects.set_owned(...).is_err()` replaced by `if false`, the unit's three tests and every other case of mine except the new one stay green. `heap_bytes()` and `live_bytes()` follow the accounting counter, and the slot's owned bytes are read only by the sweep that frees the object.
   - The unit's test and my first two byte cases all end holding the program the object was made with, so they never see a stale slot.
   - Fix: keep `adversary_a_dropped_regexp_credits_the_program_it_holds_when_it_is_freed`, which is red against that mutant, with a leak of 15,488 bytes in one direction.
   - Reaches: any RegExp compiled to a program of a different size and then collected. A sweep credits the wrong amount, and the counter drifts permanently.
   - Origin: introduced.
2. **A RegExp pins the realm it was made in** (`crates/swell/src/object/regexp.rs:63`, `mark.push(Item::Realm(realm))`).
   - Measured: a RegExp from a dropped realm, with its prototype set to null and every other reference gone, keeps 254,671 bytes. A plain object costs none (`adversary_a_regexp_does_not_pin_a_realm_it_was_made_in`, red in both modes).
   - The trace is not needed for `compile`: realm handles carry a generation, so a freed realm never compares equal to a live one.
   - Reaches: nothing found. With the default prototype the realm is held anyway through the methods of `%RegExp.prototype%`, so only a cut prototype chain shows the difference. I built that state myself.
   - Verdict INFEASIBLE, severity note. Origin: introduced.

## 5. Attacked and not broken

- Bytes over 1,000 `compile` calls of the same source and of alternating sources: readings constant to the byte, none under the base, both modes.
- Memory refusal swept from 4 KiB under the need at 64-byte steps (512 in collect mode): the object and both readings are unchanged at every limit.
- Step refusal swept down 300 steps from the need: always the old whole state or the fully compiled state. The constructor control behaves the same.
- Double credit: no sign of it. A budget loop of 2,000 compiles ends `Normal`, and a later oversized allocation is still refused. The loops of `new RegExp` that I added as comparisons end in `MemoryBudget` by themselves, since garbage is not collected below the 1 MiB collection threshold. That is not a defect of `compile`.
- The clause step by step:
  - `this` of every kind, including a Proxy of a RegExp.
  - A RegExp pattern with defined flags, before any ToString.
  - `compile(re)`, `compile(other)`, `compile()`, `compile(undefined, "g")`.
  - A non-writable or frozen `lastIndex`: it throws after the program was replaced.
  - The return value, `length`, `name`, descriptors, not a constructor.
- Legacy and realm steps: subclass, Proxy `newTarget`, bound `RegExp` (allowed, as the specification says), RegExpCreate through `match`/`search`/`matchAll`, both directions across realms.
- `compile` in use: `replace` callback, `lastIndex` conversion, `flags` getter, species clone iterator.
- Re-entry, ToString order and throws.
- A dropped `this` under collection at every safe point: no fault, no stale program.
- Key order of `Object.getOwnPropertyNames(RegExp.prototype)`: test262 and the clause fix no place for `compile`.
- Realm sizes: 12 sizes, both modes, the unit's three tests and 8 of mine.
- `-p swell-test262` and the lib tests are green.
- Observed, not pursued: after a `Terminated(StepBudget)` entry, a script parsed and run in the next entry that reads `source` of a 24,000-unit pattern ends `Terminated(StepBudget)` again. Reading `source` charges a step per code unit, and the step limit is per entry. This looks pre-existing and out of the unit's scope.

Not attacked:
- `Arena::set_owned` with a stale handle was read, not run. `self.slot(handle)?` returns `Err(Stale)`. The `cfg(test)` arithmetic of `self.owned` ran only through the existing lib tests.
- No `.out/test262-*` run lines were read or run.
- The pool's two older reds at size 200 (the unit's ruling 18) were not repeated.
- Nothing was run on `task` lanes, as the brief forbids.

## 6. Paths written outside the worktree

`<scratch>/wave4/recompile/adversary-1/` holds:
- `cases1.rs`, `cases2.rs`, `cases3.rs`, `cases4.rs`: the case sources appended to the test file.
- `mutants.sh`, `mutant-one.sh`, `sizes.sh`: the scripts.
- `mod.rs.orig` and `mod.rs.orig-one`: the backup copies of the file I mutated.
- `mutant-*.log`, `mutants-default.log`, `noset-red.log`, `run1` to `run11` logs, `suite-default.log`, `suite-collect.log`, `lib.log`, `t262.log`, `sizes-default.log`, `sizes-collect.log`.

```findings
- file: crates/swell/src/builtins/regexp/mod.rs
  line: 682
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: Skipping Arena::set_owned leaves every test of the unit green because all of them end holding the program the object was made with; the new case adversary_a_dropped_regexp_credits_the_program_it_holds_when_it_is_freed kills the mutant and should be kept
- file: crates/swell/src/object/regexp.rs
  line: 63
  category: judgement
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: RegExpObject::trace pushes Item::Realm so a RegExp whose prototype chain is cut keeps its whole realm alive (254,671 bytes in the case adversary_a_regexp_does_not_pin_a_realm_it_was_made_in) although a generation-checked handle needs no trace for compile, reached only through a state built by hand
```
