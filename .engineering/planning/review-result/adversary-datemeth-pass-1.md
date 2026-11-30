---
format: aep.planning-md/3
id: review-result:adversary-datemeth-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit datemeth: five mutants passed the tests (corrected); the step order it asked for is not the pinned draft''s'
relations:
- reviews: story:annexb-date-methods
revision: 1
---
Adversary pass 1 on the unit datemeth of wave big-4, on impl/datemeth at d72ce466 (before the corrections cbac2fd7 and 08c4fdda), 2026-11-30. Its first finding, the order of the steps of setYear, was read against the pinned draft afterwards and does not stand: the draft takes the local time before it converts the year, and the unit's first order is the delivered one.
The adversary's own report follows as it was given.

unit: datemeth
verdict: red
cases: executed 69→80, red 3
origin: introduced 2, pre-existing 0, undecided 0
wrote-outside-worktree: `<scratch>/wave4/datemeth/adversary-1/` (logs, mutant scripts, a copy of `date.rs`)
needs-coordinator: yes

`setYear` does its time-zone conversion before it converts the argument. B.2.3.2 does the opposite, and the brief's premise ("the local-time hooks are called before `ToNumber(year)`") has the order backwards.

**Finding 1: `setYear` calls `LocalTime` before `ToNumber(year)` (introduced).**
- **Specification:** B.2.3.2 steps 3 to 5 read `t`, then `ToNumber(year)`, then `LocalTime(t)`. The test262 cases `date-value-read-before-tonumber-when-date-is-valid.js` and `year-to-number-err.js` quote this order at the pinned commit. The crate's own `setFullYear` also converts `year` first.
- **Code:** `date.rs:937-942` takes `LocalTime` first, and the doc comment at 922 says "before `year` is read".
- **Measured:** `adversary_set_year_converts_the_year_before_it_takes_local_time` fails at `adversary_date_year.rs:72` (left `system_time_zone_identifier`, right `mark`).
- **Other cases:** the throwing-`valueOf` case and the BigInt/Symbol case each fail too. The unit spends 2 hook calls, one step charge per call, on an argument that then throws. The specification spends none.
- **Reached by:** any host that watches hook order or counts steps, through a `valueOf` with side effects or a throwing year. The 24 test262 cases do not pin it.
- **Fix:** moving the `ToNumber` line above the `time` binding (mutant m3) turns all 80 cases green.

**Finding 2: five mutants pass every test in the crate (introduced).**
- Neither the unit's tests nor any other crate test fails when I plant any of these. The unit planted no mutants.
- `- 1970.0` instead of `- 1900.0`: only `adversary_get_year_values_and_hooks` fails.
- `getYear` reading the UTC field: the same case fails.
- `setYear` without `make_full_year`: the table, invalid-Date, valueOf-time and the order cases fail.
- `setYear` with the store removed: the table, invalid-Date, TimeClip and valueOf-time cases fail.
- The `tv.is_nan()` branch calling `local_time_of(0.0)`: `adversary_set_year_of_an_invalid_date` fails (hook count 3 becomes 5).
- `toGMTString` as a new function object fails `builtins_symbol_values::the_realm_places_file_equals_the_walk`, so that mutant is caught by an existing test.
- `setYear` taking the local time after `ToNumber` (m3) fails nothing. As Finding 1 shows, that is the correct order, not a defect.
- Every mutant run also failed the 3 order cases of Finding 1, because they fail on the unmutated code too.

What held: UTC and local midnight results, MakeFullYear rows, hook counts for valid, invalid and NaN dates, TimeClip at both ends, non-Date `this`, the valueOf-time case, `getYear` against `getFullYear`, descriptors, `toGMTString` identity and a separate function object per realm. All of these passed.
- **`setYear` rows:** 14 MakeFullYear rows at 3 zone offsets (0, +1 h, −5.5 h), each with 10 hook calls.
- **Not-a-number years:** `undefined`, NaN, ±Infinity and `'x'` each leave the Date invalid after 2 hook calls.
- **Absolute values:** 915148800000 at +0 h and +1 h, 946684800000 at −5.5 h.
- **Invalid Date:** `new Date(NaN).setYear(99)` makes 3 hook calls and gives local midnight: 915148800000, 915145200000, 915168600000.
- **TimeClip:** years 275760 and −271821 store the limits and the next year stores NaN, at 3 zones.
- **Non-Date `this`:** a Proxy of a Date, `Date.prototype`, `{}`, primitives and `Object.create(date)` throw TypeError with no argument read and no hook call.
- **`getYear`:** years −1, −1900, −1901, 273860 and −273721 are right; the local year is used at the new-year boundary; step count and hook count equal `getFullYear`'s; an invalid Date makes no hook call.
- **Descriptors:** `getYear.length` 0, `setYear.length` 1, `toGMTString.name` `"toUTCString"`, no `prototype`, TypeError under `new`.
- **`toGMTString`:** `toGMTString === toUTCString`; writing or deleting one key leaves the other; a second realm has its own function object.
- **Own-key order:** `getYear` follows `getUTCSeconds`, `setYear` follows `setUTCSeconds`, and `toGMTString` follows `valueOf`. No existing test pins this order; `adversary_year_methods_descriptors_and_to_gmt_string` does.

**Cases added** (uncommitted): `crates/swell/tests/adversary_date_year.rs`, 11 cases.
- It is not listed in `crates/swell/tests/main.rs`, which I restored. Run `sh taskfiles/test-main.sh write` to include it.
- **Red on the unit as delivered (3):**
  - `adversary_set_year_converts_the_year_before_it_takes_local_time`
  - `adversary_set_year_with_a_throwing_value_of_makes_no_hook_call`
  - `adversary_set_year_with_a_big_int_or_a_symbol_makes_no_hook_call`
- **Green (8):**
  - `adversary_set_year_table_at_three_zones`
  - `adversary_set_year_of_an_invalid_date`
  - `adversary_set_year_time_clip_at_the_ends`
  - `adversary_set_year_and_get_year_on_a_this_that_is_not_a_date`
  - `adversary_set_year_uses_the_time_read_before_the_conversion`
  - `adversary_get_year_values_and_hooks`
  - `adversary_year_methods_descriptors_and_to_gmt_string`
  - `adversary_to_gmt_string_in_a_second_realm`
- **Cost:** the whole file runs in about 0.3 CPU seconds in the default mode. In collect mode the table case takes 1.89 s, close to the 2 s bound, and the file's sum is about 3.3 s.

**Commands:** each run was `cargo nextest run --locked -p swell --test main -E '<filter>'`, with `--features collect-every-safe-point` for the collect run. The filter was `test(/adversary_/) | test(/^date_/) | test(/^builtins_symbol_values::/)`.
- Default, unit's code: `Summary 78 tests run: 77 passed, 1 failed` (before I split the order case).
- Collect mode, unit's code: `Summary 79 tests run: 76 passed, 3 failed`.
- Mutants m1 to m7: `76 passed, 4 failed` (m1, m2, m7), `80 passed` (m3), `74 passed, 6 failed` (m4, m6), `73 passed, 7 failed` (m5). Each failure list is in `<work dir>/mN.log`.
- `git status --short` ends with `?? crates/swell/tests/adversary_date_year.rs` only. `date.rs` is byte-identical to the original.

**Not attacked:**
- The memory charge of the second key and its credit on collection (`task test-realm-sizes` is not allowed here).
- A Date whose time falls in a DST gap or overlap under `setYear`.
- The step count of `setYear` itself.
- `setYear(1e9)` made 3 hook calls where I expected 2; I did not check whether `setFullYear(1e9)` does the same.
- The test262 part run.

```findings
- file: crates/swell/src/builtins/date.rs
  line: 937
  category: contract-drift
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'setYear takes LocalTime (2 hook calls) before ToNumber(year), but B.2.3.2 steps 4 and 5 convert the year first, so a throwing valueOf, a BigInt or a Symbol year costs 2 hook calls and a valueOf runs after the identifier is read.'
- file: crates/swell/tests/adversary_date_year.rs
  line: 1
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'No test of the crate fails when getYear subtracts 1970 or reads the UTC field, or when setYear drops make_full_year, drops the store, or calls local_time_of on the NaN branch; the added adversary cases catch all five and must be wired into tests/main.rs.'
```
