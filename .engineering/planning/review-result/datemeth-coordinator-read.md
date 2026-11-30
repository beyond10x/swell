---
format: aep.planning-md/3
id: review-result:datemeth-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit datemeth after one adversary pass and two corrections: ready to merge'
relations:
- reviews: story:annexb-date-methods
revision: 1
---
Coordinator's read of the unit `datemeth` (`story:annexb-date-methods`, wave big-4,
slice 18) after one adversary pass and two corrections, 2026-11-30. Verdict: ready to
merge into the wave branch.

What the unit is. `%Date.prototype%` gains the three methods of Annex B
(`#sec-additional-properties-of-the-date.prototype-object`): `getYear` (the local year
minus 1900, through the getter table as `Getter::Local(Field::YearSince1900)`),
`setYear` (its own function `date_prototype_set_year`) and `toGMTString`, whose value
is the function object of `toUTCString` read back from the prototype, so the two keys
share one object. Three commits on the base `c4a79e4a`: `d72ce466`, `cbac2fd7`
(correction 1) and `08c4fdda` (correction 2). 5 files; `crates/swell/src/builtins/date.rs`
gains 84 lines and changes 4; the tests are `crates/swell/tests/date_year.rs` (11 tests).

Pass 1 (on `d72ce466`): two findings.

- The order of `setYear`: the unit took LocalTime (two hook calls) before
  `ToNumber(year)`; the pass read the steps the test262 cases quote (conversion first)
  and asked for that order. Three of its cases were red on the unit for it.
- Five of seven mutants passed the unit's tests: `getYear` subtracting 1970, `getYear`
  reading the UTC field, `setYear` without `make_full_year`, `setYear` without the
  store, and the NaN branch calling `local_time_of`.
- What held: 14 MakeFullYear rows at three zone offsets, the years that are no number,
  TimeClip at both ends, a `this` that is no Date (no argument read, no hook call), the
  time read before the conversion, the descriptors, the key order, `toGMTString ===
  toUTCString` and a function object of its own in a second realm.

Correction 1 (`cbac2fd7`) took the pass's 11 cases as the unit's, showed each of the
five mutants failing a test, cut the table case to 7 rows and 2 years that are no
number per zone (1.89 s to 1.011 s unoptimised with a collection at every safe point),
and moved the conversion before LocalTime as the coordinator's correction asked. The
unit named the conflict in its report: the pinned draft's clause B.2.3.2 lists
LocalTime before `? ToNumber(year)`.

The coordinator's mistake and correction 2 (`08c4fdda`). The coordinator had taken the
order from the pass's reading without reading the pinned draft. The pinned clause
reads: the this value; RequireInternalSlot; `time` is [[DateValue]]; if `time` is NaN
it is +0, else LocalTime(time); then MakeFullYear(? ToNumber(year)). `setFullYear` of
the same draft converts first; the two clauses differ and each method follows its own.
The rule taken for the wave: the pinned draft decides the order of a builtin's steps;
where the steps a test262 case quotes differ and the case passes either way, the code
follows the pinned clause and its doc comment says so. Correction 2 puts the order
back, renames the three tests to what they now say
(`set_year_takes_the_local_time_before_it_converts_the_year`, a throwing year on a
valid Date makes the two calls of LocalTime only and leaves the Date unchanged, a
throwing year on an invalid Date makes no hook call), and plants the other order once:
2 of 68 tests fail, the first at `date_year.rs:75`.

Read by the coordinator on `08c4fdda`: the diff of `date.rs` (the two table rows, the
field, the function of `setYear` with its doc comment, the `toGMTString` key defined
from the value of `toUTCString`), the two generated lines (`realm_places.txt` plus two
places, the sizes line), the reports. `test(/^date_/) | test(/^builtins_symbol_values::/)`:
80 passed in the default mode, 79 with a collection at every safe point.

The part run of the story on `08c4fdda`: `test262-slice 18 24 48 0 0 24 24 0 0`,
`passed 24 bound 24 B 0 F 24 R 0`. Not run by the coordinator: the gate and the full
run. Not attacked by the pass: a Date in a DST gap or overlap under `setYear`, and the
memory charge of the second key. The unit names one older test red in
`task test-realm-sizes` (`classes::a_class_made_in_a_loop_is_charged_and_freed`, size
200, with a collection at every safe point); it is not edited by the unit.
