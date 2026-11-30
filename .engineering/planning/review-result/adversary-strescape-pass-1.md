---
format: aep.planning-md/3
id: review-result:adversary-strescape-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit strescape: no case the code gets wrong; the unit''s tests pinned limits and steps but not the text the new functions answer (15 of 16 mutants passed them); corrected'
relations:
- reviews: story:annexb-string-and-escape-functions
revision: 1
---
Adversary pass 1 on the unit strescape of wave big-4, on impl/strescape at 37d6ba63 (before the correction 8b6746c3), 2026-11-30.
The adversary's own report follows as it was given.

unit: strescape (story annexb-string-and-escape-functions), branch `impl/strescape`, head `37d6ba63`, base `c4a79e4a`
verdict: NEEDS-CHANGE (one finding, warning level: the unit's tests do not pin the output of the new functions; the implementation matched my models everywhere)
cases: executed 68→83 in the unit filter, default mode (68 is 83 minus my 15, not a separate run); red 0 of 15 against the unit's code, 16 of 16 mutants killed by them
origin: introduced 1 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 directory, `<scratch>/wave4/strescape/adversary-1` (logs, fragments, `mutants.sh`, `runall.sh`, `runown.sh`, `.orig` copies)
needs-coordinator: none

**1. `git --no-pager diff --stat`**
```
 crates/swell/tests/builtins_string.rs | 791 ++++++++++++++++++++++++++++++++++
 1 file changed, 791 insertions(+)
```
`git status --short` shows only that file. Mutants were planted in `global.rs` and `html.rs` and put back after each run. The last run was clean.

**2. Cases added**

All 15 are in `crates/swell/tests/builtins_string.rs`, uncommitted. None was red on the first run against the unit's code. Four failed on my own mistakes (two wrong expectations, a budget too tight for the setup, a join over the string limit). I fixed those in the tests before counting. All 15 are green now.

- `adversary_escape_of_every_code_unit_matches_the_model`: all 65,536 units against a model. It checks the unescaped set, upper-case hex, `%uD800` for a lone surrogate, and `unescape(escape(s)) === s`.
- `adversary_unescape_matches_the_model`: 54 named inputs plus 3,000 generated (150 in collect mode) against a model written from the clause.
- `adversary_escape_and_unescape_properties_and_arguments`: both modes. It checks length 1, name, attributes, non-constructor, no arguments, a Symbol, one `toString` call, and a throwing `toString`.
- `adversary_html_methods_match_the_clause`: all 13 methods. It checks text with and without an argument, `"` becoming `&quot;` with `&`, `<` and `'` kept, name, length, attributes, and the order of conversions. A `this` of undefined or null throws before the argument converts, and a Symbol `this` or argument throws.
- `adversary_trim_aliases_and_key_order`: `trimLeft` and `trimRight` are the same objects as `trimStart` and `trimEnd`, with those names. No key is repeated and `substr` is not on `String`.
- `adversary_substr_matches_the_model`: 1,568 calls, 27 values each for start and length, on two Strings (one with a surrogate pair cut in the middle).
- `adversary_substr_conversion_order`: order this, start, length, a Number `this`, and abrupt conversions.
- `adversary_results_at_the_string_limit`: `string_length` 1,000. All 13 methods with quote-heavy values sit below, at and above the limit, and `escape` is checked at 998 to 1,003 units.
- `adversary_range_errors_leave_the_heap_as_it_was`: after the `RangeError`s, live bytes are unchanged, the settled heap bytes are the same in every round, and the agent stays alive.
- `adversary_memory_sweep_escape`, `_unescape`, `_fontcolor`, `_substr`: a 100,000-unit String. The least budget that completes is found by bisection, then every budget from 2 KiB below it in 64-byte steps. Each run ends in `MemoryBudget` or completes, and each terminated run leaves the heap as it was.
- `adversary_steps_are_linear_and_exact`: the four calls at 5,000, 10,000 and 20,000 units are linear. A budget of exactly the steps completes and one under ends in `StepBudget`. `unescape` of 999,999 units costs at most 4 steps a unit for `%`, `%41` and `%u0041` runs.
- `adversary_strings_survive_conversions_that_allocate`: receiver and attribute Strings across a `toString` or `valueOf` that allocates, for `fontcolor`, `link` and `substr`.

Wall times in the pool, parallel, from nextest. I took no CPU timing.
- Slowest in default mode: `adversary_strings_survive_conversions_that_allocate` 3.9 s, `adversary_unescape_matches_the_model` 2.6 s, `adversary_steps_are_linear_and_exact` 1.6 s, `adversary_memory_sweep_escape` 1.5 s.
- Slowest in collect mode: `adversary_substr_matches_the_model` 7.6 s, `adversary_unescape_matches_the_model` 2.5 s, `adversary_results_at_the_string_limit` 1.4 s.
- Some may be over the 1.5 and 2 CPU-second bounds. They are not for committing as they stand.
- My first versions of three cases timed out at 60 s in collect mode. They built the 65,536-unit String and a long loop in script, and a collection at every safe point made that slow. I changed them to a host-built String and smaller counts under collect. This was a test-weight problem, not an engine defect.

**3. Suite runs, after the cases existed**

All through `cargo` (the pool), `SLOT_TIMEOUT=30m`.
- `cargo nextest run -p swell --test main --no-fail-fast -E 'test(/^builtins_string::/) | test(/^builtins_global::/) | test(/^builtins_symbol_values::/) | test(/^language::/)'` → `83 tests run: 83 passed, 2147 skipped`, exit 0. This included my first versions of the cases.
- The same filter in collect mode (`--features collect-every-safe-point --config .cargo/collect-profile.toml --cargo-profile collect --profile default`) → `82 tests run: 79 passed, 3 timed out`, exit 100. The three timeouts were my first versions of the heavy cases above. Every other test of that filter passed, the unit's included. I did not re-run the whole filter in collect mode after the fix.
- After the fix, my 15 alone:
  - default → `15 tests run: 15 passed, 2215 skipped`, exit 0.
  - collect → `15 tests run: 15 passed, 2187 skipped`, exit 0.
- `cargo nextest run -p swell --lib -E 'test(/^builtins::(string|global)::/)'` → `22 tests run: 22 passed, 316 skipped`, exit 0.
- `cargo nextest run -p swell-test262` → `87 tests run: 87 passed, 0 skipped`, exit 0.
- I did not run `task test-realm-sizes`, `task check`, `task test262` or `task slow`.

Mutants, one per build. Filter: my cases plus the unit's two new tests. After the last edit to my cases I re-ran 1, 2, 3 and 15; the other mutants were killed under the earlier version of those cases.

| # | Mutant | Red test |
|---|---|---|
| 1 | `-` out of the unescaped set | `adversary_escape_of_every_code_unit_matches_the_model` |
| 2 | `/` out of the unescaped set | the same |
| 3 | lower-case hex in `escape` | the same |
| 4 | `%U` accepted as `%u` | `adversary_unescape_matches_the_model` |
| 5 | `%u` advance 4 instead of 5 | `adversary_unescape_matches_the_model`, `adversary_escape_of_every_code_unit_matches_the_model` |
| 6 | `%XX` advance 1 instead of 2 | `adversary_escape_and_unescape_properties_and_arguments`, `adversary_unescape_matches_the_model`, `adversary_escape_of_every_code_unit_matches_the_model` |
| 7 | `unescape` run not moved after a sequence | the same three as 6 |
| 16 | `escape` run not moved | `an_html_method_of_a_long_string_throws_the_limit_error_and_not_a_fault` (the unit's), `adversary_escape_and_unescape_properties_and_arguments`, `adversary_escape_of_every_code_unit_matches_the_model` |
| 8 | `&quot;` replaced once only | `adversary_html_methods_match_the_clause` |
| 9 | `fixed` tag `tt` to `i` | the same |
| 10 | `strike` tag to `small` | the same |
| 11 | `anchor` attribute `name` to `href` | the same |
| 12 | `link` attribute `href` to `name` | the same |
| 13 | `substr` negative start not counted from the end | `adversary_substr_matches_the_model` |
| 14 | `fontsize` length 1 to 0 | `adversary_html_methods_match_the_clause` |
| 15 | `escape` boundary 256 to 255 | `adversary_escape_of_every_code_unit_matches_the_model` |

**4. Findings**

- `crates/swell/tests/builtins_string.rs:1084`, NEEDS-CHANGE, warning, origin introduced.
  - Measured: 15 of 16 planted mutants (every row of the table but 16) pass the unit's own two new tests and the older ones. The unit's tests check only limits, `RangeError`s and step counts.
  - Missing: the output text of `escape`, `unescape`, the 13 HTML methods and `substr`, their `length` values, and `trimLeft` being `trimStart`. The unit's own lib test does check that `trimLeft` and `trimRight` are the same objects as `trimStart` and `trimEnd`.
  - What reaches it: the semantics are held only by the 140-case test262 part run (`task test262`), which is not in the `swell` test lane. A change that breaks them is red only on that lane.
  - Fix: take in the semantic cases above, trimmed to the weight bounds. They are green against this commit.
  - Covers `37d6ba63`.

**5. Attacked and not broken**

- `escape` of all 65,536 units, the unescaped set, upper-case hex, lone surrogates, and `unescape(escape(s)) === s`.
- `unescape` clause cases (`%u00410`, `%%41`, `%25%34%31`, `%uZZ41`, `%u41ZZ`, a sequence one unit past the end, a surrogate pair) and 3,000 generated inputs against the model.
- Properties, arguments, Symbol `TypeError`, `toString` called once, and both modes.
- All 13 HTML methods: text, `"` escaping, `undefined`/`null` `this` before the argument's `toString`, name, length.
- `substr` against the model over 1,568 calls, including `NaN`, `-0`, ±Infinity, `2**53`, fractions and `1e21`, plus conversion order and a Number `this`.
- String limit, boundaries, and heap state after the `RangeError`s. I found no path where the reserved length differs from the written length: the `&quot;` expansion and the `%uXXXX` form are covered by the reservation.
- Memory sweeps over four calls on 100,000 units. They are monotone, end only in `MemoryBudget` or completion, and leave no residue.
- Steps are linear and exact, and `unescape` of about a million units has no quadratic scan.
- Receiver and attribute Strings across an allocating conversion, in both modes. This could not be broken: no script code runs between the release of the receiver and its last read, so the scenario is not reachable.
- Not attackable by a case: `%escape%` and `%unescape%` are marked in `Intrinsics::mark`, and a mutant there would not show, because the global property keeps them alive.

**6. Paths written outside the worktree**

`<scratch>/wave4/strescape/adversary-1` holds everything in the listing above, and nothing else outside the tree. One cargo job from a killed mutant script kept running after I killed the script. It finished on its own and I ignored its result.

```findings
- file: crates/swell/tests/builtins_string.rs
  line: 1084
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 15 of 16 planted mutants of escape, unescape, CreateHTML and substr pass the unit's own tests, which check limits and step counts but not the output text, so only the test262 part run holds the semantics, and the 15 adversary cases in this file kill all 16.
```
