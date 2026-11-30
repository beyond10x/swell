---
format: aep.planning-md/3
id: story:annexb-date-methods
kind: story
status: active
title: Date.prototype getYear, setYear and toGMTString
summary: builtins/date.rs only, realm places; order 1; 24 cases (all failing)
relations:
- decomposes: epic:slice-18-annex-b
scope:
- confidence: cited
  path: crates/swell/src/builtins/date.rs
- confidence: cited
  path: crates/swell/tests/fixtures/realm_places.txt
revision: 6
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:41:09Z", actor: "human:operator", revision: 4, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:41:09Z", actor: "human:operator", revision: 5, executor: "agent:coordinator"}
---
## Context

Three methods of `%Date.prototype%` in Annex B (`#sec-date.prototype.getyear`, `#sec-date.prototype.setyear`, `#sec-date.prototype.togmtstring`): `getYear ( )` answers YearFromTime(LocalTime(t)) minus 1900 (NaN for an invalid date); `setYear ( year )` reads `t` (+0 when it is NaN, else LocalTime), converts `year` with ToNumber and MakeFullYear (NaN gives an invalid date), sets the time value to TimeClip(UTC(MakeDate(MakeDay(yyyy, MonthFromTime(t), DateFromTime(t)), TimeWithinDay(t)))) and answers it; `toGMTString` is the same function object as `toUTCString` (`Date.prototype.toGMTString === Date.prototype.toUTCString`, its name `"toUTCString"`). The table of the group is `PROTOTYPE_METHODS` of `crates/swell/src/builtins/date.rs` (line 187, 43 entries, the last `("valueOf", 0, DateBuiltin::ValueOf)` at line 232); the time arithmetic is `swell_num::date` (`make_day` line 60, `make_full_year` line 293, `local_time` line 395, `utc_from_local` line 429), which this story reads and does not change.

The list of this story, `docs/plan/slice-18/story-date.cases.txt`, is the key `date` of `docs/plan/slice-18/scan.tsv`: 24 cases, all failing (7 of `getYear`, 14 of `setYear`, 3 of `toGMTString`; first failure "getYear should be an own property" or "Cannot convert undefined or null to object").

## Domain relations

- None new: the methods read and write the [[DateValue]] slot that exists.

## Change

Failing tests first: the runner part below on the base (the test262 cases are the failing tests; this story adds no test of its own).

- `crates/swell/src/builtins/date.rs`: `DateBuiltin::GetYear` and `DateBuiltin::SetYear` after the last variant of the enum (line 76 on) with their doc comments; `("getYear", 0, DateBuiltin::GetYear)` placed in the alphabetical place among the `get` entries of `PROTOTYPE_METHODS` and `("setYear", 1, DateBuiltin::SetYear)` among the `set` entries, so the array's length 43 becomes 45; the arms in `run_date_builtin` (line 523) after the arms of `GetFullYear` and `SetFullYear`; `toGMTString` is defined in `create_date_constructor` (line 487) right after the call at line 501 (`define_group_methods(making, prototype, &PROTOTYPE_METHODS, ...)`) as a property of the prototype whose value is the function object of `toUTCString` (writable, not enumerable, configurable), read back from the prototype by its key, so the two keys share one object.
- The walk of the realm: `slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected` writes `crates/swell/tests/fixtures/realm_places.txt` again with the 2 places `global.Date.prototype.getYear` and `global.Date.prototype.setYear`, each placed where the walk puts it; `toGMTString` is a second key of one function and adds a line only if the walk lists a place per key (the task decides).
- No other file. In particular `crates/num/src/date.rs` is not changed: every function the three methods need exists.

Insertion points in shared files. `crates/swell/src/builtins/date.rs`: as named, in this file only. `crates/swell/src/object/builtin_function.rs`: no hunk (`BuiltinId::Date` exists). `crates/swell/tests/fixtures/realm_places.txt`: the new lines only. `crates/swell/tests/main.rs`: no line (no test file is added).

## Documentation text

One sentence for `for-coordinator.md`: the three methods of Annex B on `Date.prototype`, `toGMTString` the function object of `toUTCString`.


## Requirements

No host requirement. No public name of the host interface changes.

Writes: `crates/swell/src/builtins/date.rs`, `crates/swell/tests/fixtures/realm_places.txt` (regenerated, the new lines only). Design text: `for-coordinator.md`. Order 1; builds at the same time as every other story of order 1.

## Acceptance

`Date.prototype` has `getYear`, `setYear` and `toGMTString` as Annex B defines them, and the 24 cases of `docs/plan/slice-18/story-date.cases.txt` pass in every mode with no run that passed in the base run failing.

Commands: `cargo nextest run --locked -p swell --test main -E 'test(/^date_/) | test(/^builtins_symbol_values::/)'` passes (the walk of the realm with the regenerated file); then `slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-18/run-part.sh docs/plan/slice-18/story-date.cases.txt docs/plan/slice-18/guard-builtins.cases.txt` and `sh docs/plan/slice-18/check.sh docs/plan/slice-18/story-date.cases.txt .out/test262-base/runs.tsv .out/test262-result/runs.tsv` prints `passed 24 bound 24 B 0 F 24 R 0` and exits 0 (the script counts the 24 cases of the list only, not those of the guard list). Pre-state: with a copy of the base run as the third argument the same command prints `passed 0 bound 0 B 0 F 24 R 24` and 24 lines `failing`.

## Out of scope

`Date.prototype.toString` and the other methods of the group; `Intl` and ECMA-402; `swell_num::date`.


## Rules every story carries

- No `unsafe` (every crate forbids it), no third-party crate, no panic in library code (no `unwrap`, `expect`, unchecked index or arithmetic that can overflow; an error is a completion or a `Result`). The engine crates are `#![no_std]` with `extern crate alloc`: `core::` and `alloc::` paths, float functions from `swell_num`, `task libm-check` holds this.
- The failing test is written first and its red output kept for the report. A test of the story's own is added only for what test262 does not hold (a host requirement, a limit or budget, a charge of steps or bytes, a fault the engine must not raise); each is under 1.5 CPU seconds alone, one over 5 s is named with its time in the report, and the story says how many it adds.
- Time: a test runs at most 60 s, the gate's test steps end within 120 s, a pool job ends within 10 minutes unless it names its time with `slot --timeout` (30 minutes at most; `SLOT_TIMEOUT=30m cargo ...` for a call the shim wraps). A job that ended with exit 124 is not started again unchanged. A `timeout` wrapped around a command extends nothing.
- No Python in anything committed (Rust, POSIX sh, awk). A script that only measures, probes, watches or waits starts without the `slot` prefix; a build or a test takes it (`slot task check`, `cargo` through the shim).
- One integration-test binary per crate: a new test file goes under `crates/<crate>/tests/` and `sh taskfiles/test-main.sh write` regenerates `tests/main.rs`, which a unit that meets a conflict in it regenerates, taking either side. No debug info in test builds. An expensive product is made once, never per test.
- No person's name, login, employer name, home path or private host name, no decision number of a session, no time estimate and no effort size in any file of the repository or in a commit message.
- Public names of the host interface (`conformance/host/surface.txt`, compared by the gate) change only where the story says so. The files that are the coordinator's are not edited: `CHANGELOG.md`, `AGENTS.md`, `README.md`, `Cargo.lock`, `conformance/test262/expected.txt`, `conformance/test262/expected.digest`, `conformance/slices-delivered.txt`, `website/data/status.json`, `docs/plan/waves.md`, `docs/plan/slice-18/` and everything under `.engineering/`; the text a story would put there goes into `<scratch>/for-coordinator.md` and the report says so.
- A story that adds a function to the realm regenerates `crates/swell/tests/fixtures/realm_places.txt` with `slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected`. The generated fixtures (`realm_places.txt`, the sizes line of `crates/swell/tests/builtins_symbol_values.rs`, `crates/swell/tests/main.rs`) are regenerated at a merge and never picked by text: `task realm-places-expected`, then the test `the_partition_of_the_file_agrees_with_an_fnv_computed_apart` and the sizes it prints, then `sh taskfiles/test-main.sh write`.
- The shared lists of the library (the `BuiltinId` enum, the dispatch line of `run_builtin`, the fault lists of its parts, `crates/swell/src/realm/intrinsics.rs`, `crates/swell/src/realm/global_object.rs`, `ObjectKind` and `KindTag`, `holds_indices_in_its_list` of `crates/swell/src/object/array.rs`) are written by units of other slices at the same time: a story that adds to one adds after the last entry of its group on its base, lists the file in its writes, and says "the same line" where two stories of the slice edit one line. The parts of `run_builtin` hold nine groups at most: a story that adds a group to a part counts the groups of the part on its base. The stories of this slice that add no `BuiltinId`, no arm of `run_builtin` and no part say so in their insertion points.
- `docs/plan/slice-18/check.sh` counts `passed`, `bound`, `B`, `F` and `R` over the cases of the story's list only, never over a guard case, and prints a line `regressed` for a guard case or a case of the list whose run passed before and does not pass after; the acceptance line of each story is what it prints over the part run of the story's list and its guard list. The script is the decomposition's and a unit does not change it.
- The unit runs the runner on a part of the checkout, never the full run, and never `slot task check` (the coordinator runs the whole gate once on the wave branch). Edit no file while a job of the unit runs.

## As delivered

Delivered on 2026-11-30 by the unit `datemeth` (`impl/datemeth`, three commits
`d72ce466`, `cbac2fd7` and `08c4fdda` on the base `c4a79e4a`), read by one adversary
pass and by the coordinator.

- `crates/swell/src/builtins/date.rs`: `getYear` and `setYear` are rows of the method
  table of `%Date.prototype%` (45 rows), after `getUTCSeconds` and `setUTCSeconds`.
  `getYear` is `Getter::Local(Field::YearSince1900)`: the same steps and hook calls as
  `getFullYear`, minus 1900.
- `setYear` follows the pinned draft's clause in its order: [[DateValue]] is read, the
  local time is taken (two hook calls; +0 for NaN, no hook call), then the year is
  converted, then MakeFullYear, MakeDay, MakeDate, TimeClip(UTC(date)) and the store.
  A year whose conversion throws leaves the Date unchanged after the two calls of
  LocalTime. The test262 cases of the clause quote an older text with the conversion
  first and pass with either order.
- `toGMTString` is defined after the table from the value of the own property
  `toUTCString`: one function object under two keys, named `toUTCString`, a function
  object of its own per realm. Its key follows `valueOf`.
- The walk of the realm lists a function once, under its first key:
  `realm_places.txt` gains `global.Date.prototype.getYear` and
  `global.Date.prototype.setYear`.
- Tests: `crates/swell/tests/date_year.rs`, 11 tests from the pass, three of them
  rewritten for the draft's order. Seven mutants each fail a test.
- The part run of the story: `passed 24 bound 24 B 0 F 24 R 0` (24 cases, 48 runs).
- Not tested: a Date in a DST gap or overlap under `setYear`.
