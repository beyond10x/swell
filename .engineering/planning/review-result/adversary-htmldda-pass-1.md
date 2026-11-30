---
format: aep.planning-md/3
id: review-result:adversary-htmldda-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit htmldda: no wrong answer; the nullish test of ?? and ?. cost 9 instructions where the base cost 4; a mutant gap and a dead arm; corrected'
relations:
- reviews: story:annexb-html-dda
revision: 1
---
Adversary pass 1 on the unit htmldda of wave big-4, on impl/htmldda at 19252c8b (before the correction db186ebf), 2026-11-30.
The adversary's own report follows as it was given.

unit: htmldda (story annexb-html-dda), branch `impl/htmldda`, head `19252c8b`, base `c4a79e4a`
verdict: CONFIRMED (one cost finding of severity warning, three notes; no red case)
cases: executed 67→76 (`host_objects::` plus `host_overrides::`, collect mode 116→125 with `language::`), red 0
origin: introduced 4 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 scratch directory (part 6); inside the worktree I also touched gitignored `.out/` files (part 6)
needs-coordinator: no

I found no case the code gets wrong, so none of my cases is red. The findings are a measured cost, one mutant gap and two judgement points.

**1. `git --no-pager diff --stat`**

```
 crates/swell/tests/host_objects.rs | 815 +++++++++++++++++++++++++++++++++++++
 1 file changed, 815 insertions(+)
```
Only the test file is changed. The mutants and the base-like trees were planted by scripts and put back from byte copies.

**2. Cases added**

All are in `crates/swell/tests/host_objects.rs` (the helpers are `adv_*` and `adversary_*`). All 9 are green now, each at most 0.25 s default. A hand-written script that is wrong would have shown up red, and two were. I fixed them (a wrong expectation and a script I broke with a sed).

- `adversary_language_reads_the_slot`: 56 scripts. It covers `typeof` in several forms and ToBoolean through `!`, `?:`, `if`, `while`, `for`, `do`, `&&`, `||`, `&&=`, `||=`, `filter`, `find`, `some`, `every`, `findLast`, Proxy traps and descriptor fields. It also covers `==` and `!=` in both orders, `switch`, defaults and destructuring defaults.
- `adversary_language_does_not_read_the_slot`: 95 scripts. They cover:
  - `===`, `??`, `?.`, `Object.is`, `includes`, `indexOf`, Set, Map and JSON.
  - Callability through `Reflect.apply`, `Array.from`, `map`, `sort`, `JSON.parse` and `JSON.stringify` replacers, and `toJSON`.
  - GetMethod keys: `toPrimitive`, `hasInstance`, `iterator`, `species`, `replace`, `split`, `match`, `search`, `matchAll`, and an iterator's `return`.
  - `new Map(dda)`, `Object.create(dda)`, `{get: dda}`, and the `IsRegExp` ToBoolean path.
- `adversary_language_slot_with_changed_function`: 27 scripts, each in its own agent. They cover a changed `toString`, `valueOf` and `toPrimitive`, an own `q`, `length`, `unscopables`, a changed prototype, `freeze`, and Proxy traps returning it.
- `adversary_compiled_nullish_and_optional_chains`: 151 scripts. They cover:
  - `a ?? b ?? c`, `(a ?? b) || c`, `a?.b?.[c]?.(d)`, `delete a?.b`, `a?.b.c(d)` with its `this`, `(a?.b)()`, and `a ?.5 : 1`.
  - Early errors, `super.x ?? y`, `yield` and `await`-free generator forms, and `??=` on a member, a private name, a `with` binding and a `const`.
  - Stack balance inside arrays, calls, loops, `switch`, `try`, templates and computed keys.
- `adversary_every_kind_of_object_is_unaffected`: about 48 kinds of object, plus revoked Proxy objects and function Proxies. None answers `"undefined"`, falsy or `== null`, and the agent stays Alive.
- `adversary_holder_without_data_reads_like_a_function_without_the_slot`: `brand` and `host_data` answers are equal with and without the slot, with and without data.
- `adversary_slot_leaves_heap_bytes_of_a_host_function_alone`: `heap_bytes()` rises by the same amount in six alternating makings.
- `adversary_stale_handle_to_a_collected_html_dda_function`: after two collections the stale handle gives `Err`, and the agent stays Alive.
- `adversary_slot_is_on_the_function_not_the_realm`: a function made in realm one and bound in realm two (and the reverse) answers `"undefined"`, `!x`, `== null`, `!== undefined`, and keeps its own realm's prototype.

**3. Runs** (all through the pool)

- First run, my cases alone, default mode: `10 tests run: 7 passed, 3 failed`, exit 100. All three were my own mistakes: a wrong expectation, a script mangled by a sed, and a promise test that needs a job queue `TestHost` does not run. I fixed two and dropped the promise test.
- My cases alone after the fixes: `9 tests run: 9 passed`, exit 0 (`a2.log`).
- `cargo nextest run --locked -p swell -p swell-compiler -p swell-test262 -E 'host_objects:: | host_overrides:: | language:: | package(swell-compiler) | package(swell-test262)'`: `269 tests run: 269 passed`, exit 0.
- Collect mode, same swell filter (`--features collect-every-safe-point`, profile `collect`): `125 tests run: 125 passed`, exit 0.
- After `cargo fmt -p swell` on my additions, `host_objects::` plus `host_overrides::` gave `76 tests run: 76 passed`, exit 0.
- test262 cases that name `IsHTMLDDA` outside the unit's 34 (8 cases, unit's `run-part.sh`, `test262-slice 18 1 2 0 0 1 0 1 0`):
  - `staging/sm/expressions/nullish-coalescing.js` and `staging/sm/generators/yield-star-throw-htmldda.js` now pass. Both failed on the base.
  - `staging/sm/Reflect/defineProperty.js` passes, as it did on the base.
  - `TypedArrayConstructors/from/iterator-method-emulates-undefined.js` fails with `Float64Array is not defined`.
  - The 4 `staging/sm/Iterator/prototype/{every,filter,find,some}/coerce-result-to-boolean.js` cases fail with `TypeError: the value is not a function`. The cause is not shown in the run line, so I cannot say what is missing.
  - None of the failures comes from the slot.

**Mutants** (each run against the unit's three tests, my cases and the compiler goldens, default mode)

| Mutant | Red tests |
|---|---|
| `Behaviour::Host` arm of `is_html_dda` removed | host_115, host_320, 5 of mine |
| ToBoolean arm removed | host_115, 5 of mine |
| `typeof` arm after `has_call` | host_115, host_320, 4 of mine |
| `==` for the order null/undefined first only | host_115, host_320, 3 of mine |
| `==` for the order (Object, null/undefined) only | host_115, 1 of mine |
| `??` back to `== null` | golden, host_115, 2 of mine |
| `?.` back to `== null` | golden, host_115, 3 of mine |
| null test removed from `??` | golden, 1 of mine |
| null test removed from `?.` | golden, 1 of mine |
| undefined test removed from `??` | golden, 1 of mine |
| undefined test removed from `?.` | golden, 1 of mine |

The first `==` mutant I planted was a compile error (wrong line). I redid it correctly, and the table lists the two corrected orders.

**4. Findings**

1. **Cost of `??` and `?.` (warning, introduced).**
   - Measured with `last_entry_steps()` at 1e5 iterations, base-like tree against head:

     | Loop | Base steps | Head steps | Per iteration |
     |---|---|---|---|
     | `o ?? 0` | 2.4M | 2.9M | +5 |
     | `o?.a?.b` | 3.1M | 3.9M | +8 (+4 per `?.`) |
     | `o?.a?.b ?? 0` | 3.5M | 4.8M | +13 (+37 %) |

   - The base-like tree is HEAD with the five behaviour files reverted by the unit's own diff, not a checkout of the base.
   - Wall time was too noisy to use. The loop with no change at all moved by about 20 % between the runs. The per-step cost also rises, because `StrictEq` against `undefined` or `null` leaves the plain loop for the dispatch.
   - Any `?.` or `??` in hot code reaches it.
   - A single instruction that pops a value and jumps when it is `undefined` or `null` makes `??` cost `Dup, JumpIf…` (2 steps) against 4 on the base. It would be fewer steps than the base. `?.` would also go from 4 steps to 2.
   - It would touch these places, as the existing `JumpIfNotUndefined` does:
     - `crates/compiler/src/bytecode.rs` (variant, `target()`, `with_target()`);
     - `crates/compiler/src/disasm.rs`;
     - `crates/swell/src/interp/dispatch.rs`;
     - optionally `interp/plain.rs`;
     - the two emit sites in `expression.rs` and `lib.rs`;
     - the four goldens.
   - There is no verifier or stack table to update.

2. **ToBoolean read on hot paths (note, introduced).**
   - Steps are identical to the base: `if (o)` 2,700,032, `o && o` 2,000,032, `!o` 1,700,032. The read is not a step.
   - The CPU cost could not be told from noise: the control loop `if (1)` moved like `if (o)`.
   - A flag on the agent would not change the step count, because it is already equal. It would only skip one heap lookup per ToBoolean of an Object.
   - `set_host_function_html_dda` (`crates/swell/src/object/builtin_function.rs:631`) is the only place the field becomes true. The flag would be set there.

3. **Mutant gap (note, introduced).** The unit's three swell tests have `dda ?? 1` and `dda?.name` only. Removing either strict test of `??` or `?.` is caught only by the compiler goldens. A case such as `(undefined ?? null ?? 4) === 4` kills all four, and `adversary_compiled_nullish_and_optional_chains` does.

4. **Dead arm and contract drift (note, introduced).**
   - `crates/swell/src/ops/testing.rs:239`, the `ObjectKind::Host` arm of `is_html_dda`, can never be true. Every literal sets `false`, and the only setter touches `Behaviour::Host`.
   - `docs/design/engine.md:3722` ("`document.all` ... is a host object with the [[IsHTMLDDA]] slot"), `host-interface.md:1926` and HOST-115 (line 1999) still describe a host object with `is_html_dda` in `HostObjectSpec`. The unit says this in its brief and sends the rewording to the coordinator.

**5. Attacked and not broken**

- Every language place in the brief that must or must not read the slot gave the answer I computed by hand.
- Every built-in that tests "undefined or null" through GetMethod, `IsRegExp`, descriptors or iterator closing uses strict tests or ToBoolean as the spec says. None goes through `is_loosely_equal`.
- Stack balance of `??`, `??=` and `?.` on every path I wrote, including `yield`, a private name, a `with` binding and a `const`.
- `heap_bytes`, collection, a stale handle, two realms, every object kind and revoked Proxy objects.
- The unit's filter in both modes, `-p swell-compiler` and `-p swell-test262` are green.

**Not attacked**

- Promise reactions with `then: dda`, `Symbol.asyncIterator` and `for await` need a job queue that `TestHost` does not run.
- Typed arrays and Iterator helpers are absent in this tree.
- I did not run `task test-realm-sizes`, so I cannot say what causes the realm-size red the unit reports.
- The `callee()` optional-call arm of the other unit is not in this base. If it emits `Dup, Null, Eq` itself, it brings `== null` back for `dda?.()`. Every golden with `?.` or `??` needs the expanded sequence after the merge.
- CPU timing, which the brief asked for. I report steps and noisy wall times only.

**6. Paths written outside the worktree**

- `<scratch>/wave4/htmldda/adversary-1/` holds logs, the case sources, `mutants.sh`, `probe.sh`, `m4b.sh`, `orig/` and `unit-result/` (a backup of the unit's `.out/test262-result`).
- `<scratch>/wave4/htmldda/dda-files.txt` lists the 42 test262 files that name `IsHTMLDDA`.
- Inside the worktree, gitignored and not in `git status`:
  - The `run-part.sh` job deleted the unit's `.out/test262-part` (1832 files, regenerable with its part script).
  - `.out/part.cases.txt` and `.out/test262-result` I restored (the case list regenerated, the result from the backup).
- One slip: I edited `host_objects.rs` (removing probe tests) while the base-like probe job was still running. That run's result was discarded, and the next probe run redid it.

```findings
- file: crates/compiler/src/expression.rs
  line: 99
  category: judgement
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: '?? and ?. now cost 9 instructions where the base cost 4 (steps per loop +5 for ?? and +4 per ?., 3.5M to 4.8M on o?.a?.b ?? 0 at 1e5 iterations), and one jump-if-nullish instruction would be fewer steps than the base'
- file: crates/swell/src/ops/conversion.rs
  line: 164
  category: judgement
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: 'the added heap read in ToBoolean of an Object adds no step (2,700,032 on both trees) and its CPU cost could not be told from noise, so an agent flag would change nothing measurable'
- file: crates/compiler/src/expression.rs
  line: 102
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'removing either strict test of ?? or ?. passes the unit three swell tests and only the compiler goldens go red, while adversary_compiled_nullish_and_optional_chains kills all four mutants'
- file: crates/swell/src/ops/testing.rs
  line: 239
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'the ObjectKind::Host arm of is_html_dda can never be true because nothing sets the flag on a host object, while engine.md and host-interface.md (HOST-115) still say a host object carries the slot'
```
