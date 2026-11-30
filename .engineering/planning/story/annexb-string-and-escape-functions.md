---
format: aep.planning-md/3
id: story:annexb-string-and-escape-functions
kind: story
status: active
title: String HTML methods, substr, trimLeft, trimRight, escape and unescape
summary: builtins/string/html.rs (new), string/mod.rs, global.rs, realm places; order 1; 140 cases (all failing)
relations:
- decomposes: epic:slice-18-annex-b
scope:
- confidence: cited
  path: crates/swell/src/builtins/global.rs
- confidence: inferred
  path: crates/swell/src/builtins/string/html.rs
- confidence: cited
  path: crates/swell/src/builtins/string/mod.rs
- confidence: cited
  path: crates/swell/tests/builtins_string.rs
- confidence: cited
  path: crates/swell/tests/fixtures/realm_places.txt
revision: 7
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:41:17Z", actor: "human:operator", revision: 5, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:41:18Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
---
## Context

The string functions of Annex B (`#sec-additional-properties-of-the-string.prototype-object`, `#sec-additional-properties-of-the-global-object`): on `%String.prototype%` the thirteen HTML methods of CreateHTML (`anchor`, `big`, `blink`, `bold`, `fixed`, `fontcolor`, `fontsize`, `italics`, `link`, `small`, `strike`, `sub`, `sup`; `#sec-createhtml`), `substr ( start, length )` (B.2.2.1) and `trimLeft` and `trimRight`, which are the same function objects as `trimStart` and `trimEnd` (`String.prototype.trimLeft.name` is `"trimStart"`); on the global object `escape ( string )` and `unescape ( string )` (B.2.1.1 and B.2.1.2). None exists today: no file under `crates/swell/src/builtins/` defines `substr`, `anchor` or `unescape`.

The list of this story, `docs/plan/slice-18/story-string.cases.txt`, is the key `string` of `docs/plan/slice-18/scan.tsv`: 140 cases, all failing, first failure "threw Test262Error: ... should be an own property" or "TypeError: Cannot convert undefined or null to object" (82 of the 13 HTML methods, 15 of `substr`, 4 each of `trimLeft` and `trimRight`, 16 of `escape`, 19 of `unescape`). The 6 cases of `test/annexB/built-ins/String/prototype/{match,matchAll,replace,replaceAll,search,split}/` that use IsHTMLDDA are `story:annexb-html-dda`'s.

## Domain relations

- None new: these are functions of existing intrinsics; no heap record, no slot.

## Change

Failing tests first: the runner part below on the base, and the one test of the limit.

- `crates/swell/src/builtins/string/html.rs` (new): `HtmlBuiltin { Anchor, Big, Blink, Bold, Fixed, Fontcolor, Fontsize, Italics, Link, Small, Strike, Sub, Sup, Substr }`, `PROTOTYPE_METHODS` (the names and lengths: `anchor`, `fontcolor`, `fontsize` and `link` 1, `substr` 2, the other nine 0) and `CONSTRUCTOR_METHODS` (empty), and `Agent::run_string_html_builtin`, whose CreateHTML does RequireObjectCoercible, ToString, the attribute's ToString and the replacement of `"` by `&quot;`, and builds the result through the String charges the other string groups use (`crates/swell/src/builtins/string/transform.rs` `run_string_transform_builtin`, line 181, is the model), so that a result over the string-length limit is the `RangeError` the limit gives and a charge is made before the copy.
- `crates/swell/src/builtins/string/mod.rs`: `pub(crate) mod html;` after `pub(crate) mod access;` (line 34, the alphabetical place), `StringBuiltin::Html(html::HtmlBuiltin)` after the last group variant of the enum, and the group's `define_group_methods` call in the loop of lines 323 to 361 after the call of `pattern::` and its arm of the dispatch of `run_string_builtin` after the arm of `Pattern`; the list of the keys the second `group_methods` site (lines 594 to 620) reads gets `html::` after `pattern::`. The trimming aliases: `trimLeft` and `trimRight` are defined after the groups by `define` of the function objects of `trimStart` and `trimEnd` (the same value), in `string/mod.rs` after the loop at line 361, so `String.prototype.trimLeft === String.prototype.trimStart`.
- `crates/swell/src/builtins/global.rs`: `GlobalBuiltin::Escape` and `GlobalBuiltin::Unescape` after the last variant of the enum (line 65 on) with their entries in the list of the global functions, their arms in `run_global_builtin`, and the two functions that read the code units of the string and write the result (`escape` keeps `A-Za-z0-9@*_+-./`, writes `%XX` for a code unit below 256 and `%uXXXX` otherwise, in upper-case hex; `unescape` reads `%uXXXX` and `%XX` and leaves a malformed sequence as it is), each charging a step per code unit and the result before it is built.
- The walk of the realm: `slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected` writes `crates/swell/tests/fixtures/realm_places.txt` again with 16 new places (the thirteen HTML methods, `substr`, `global.escape`, `global.unescape`) and, if the walk lists a place per key and not per function, two more for `trimLeft` and `trimRight`; the task decides. The new lines are inserted where the walk puts them, so a story built at the same time that adds lines elsewhere does not conflict.
- Test (1 added, in `crates/swell/tests/builtins_string.rs` after its last test): `an_html_method_of_a_long_string_throws_the_limit_error_and_not_a_fault` (`"a".repeat(limit - 1).bold()` answers the `RangeError` of the string-length limit with memory unchanged afterwards, `escape` of a string of `limit / 2` characters above 255 likewise). test262 holds every other behaviour.

Insertion points in shared files. `crates/swell/src/builtins/string/mod.rs` and `crates/swell/src/builtins/global.rs`: as named. `crates/swell/src/object/builtin_function.rs`: no hunk (the ids are inside `StringBuiltin` and `GlobalBuiltin`, which `run_builtin_part_a` and `part_b` route by their outer variant). `crates/swell/tests/fixtures/realm_places.txt`: the new lines only. `crates/swell/tests/main.rs`: no line (the test goes in an existing file).

## Documentation text

One paragraph for `for-coordinator.md`: "String and global functions of Annex B", the aliases and the charge rule above.


## Requirements

No host requirement. No public name of the host interface changes.

Writes: `crates/swell/src/builtins/string/html.rs` (new), `crates/swell/src/builtins/string/mod.rs` (the `mod` line, the enum variant, the two group sites, the aliases), `crates/swell/src/builtins/global.rs` (two variants, two list entries, two arms, two functions), `crates/swell/tests/builtins_string.rs` (one test), `crates/swell/tests/fixtures/realm_places.txt` (regenerated). Design text: `for-coordinator.md`. Order 1; builds at the same time as every other story of order 1.

## Acceptance

`String.prototype` has the thirteen HTML methods, `substr`, `trimLeft` and `trimRight`, the global object has `escape` and `unescape`, as Annex B defines them, and the 140 cases of `docs/plan/slice-18/story-string.cases.txt` pass in every mode with no run that passed in the base run failing.

Commands: `cargo nextest run --locked -p swell --test main -E 'test(/^builtins_string::/) | test(/^builtins_global::/) | test(/^builtins_symbol_values::/)'` passes and `builtins_string::` counts one test more than on the base; then `slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-18/run-part.sh docs/plan/slice-18/story-string.cases.txt docs/plan/slice-18/guard-builtins.cases.txt` and `sh docs/plan/slice-18/check.sh docs/plan/slice-18/story-string.cases.txt .out/test262-base/runs.tsv .out/test262-result/runs.tsv` prints `passed 140 bound 140 B 0 F 140 R 0` and exits 0 (the script counts the 140 cases of the list only, not those of the guard list). Pre-state: with a copy of the base run as the third argument the same command prints `passed 0 bound 0 B 0 F 140 R 140` and 140 lines `failing`.

## Out of scope

The six IsHTMLDDA cases under `test/annexB/built-ins/String/prototype/` (`story:annexb-html-dda`); `RegExp.escape`; `String.prototype.trimStart` and `trimEnd` themselves.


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

Delivered on 2026-11-30 by the unit `strescape` (`impl/strescape`, two commits `37d6ba63`
and `8b6746c3` on the base `c4a79e4a`), read by one adversary pass and by the
coordinator.

- `crates/swell/src/builtins/string/html.rs` (new): `HtmlBuiltin` with 14 variants, the
  thirteen HTML methods and `Substr`; `StringBuiltin::Html` carries it and
  `Agent::run_string_html_builtin` runs it. Nothing in `run_builtin` or in
  `object/builtin_function.rs` changes.
- `Agent::exact_builder(length)` is a new `pub(crate)` helper the story does not list: it
  throws a `RangeError` past `string_length` and ends in a memory-budget termination
  before a unit is copied. CreateHTML and `escape` use it.
- `crates/swell/src/builtins/global.rs`: `GlobalBuiltin::Escape` and `Unescape`.
  `%escape%` and `%unescape%` are two `Intrinsic` variants after `BigIntPrototype`, held
  as two fields of `UriFunctions`, so `Intrinsics` has no new field.
- Key order of `String.prototype`: the older groups, then `substr`, the thirteen HTML
  methods in clause order, then `trimLeft` and `trimRight`, which are the function
  objects of `trimStart` and `trimEnd`.
- Steps: a code unit that `escape`, `unescape` and the attribute value of CreateHTML read
  is charged before the copy; every unit written is charged by the builder.
- The realm gains 16 places. `trimLeft` and `trimRight` are no place of their own: the
  walk lists a function once.
- Tests: the story counts 1; the unit has 27 in `crates/swell/tests/builtins_string.rs`
  (2 of its own for the limit and the step charge, 25 from the adversary's cases, which
  pin the text of every new function against models written from the clauses) and the
  library test of the group modules, which takes `html::` in.
- The story's line numbers had moved; every anchor was found by name.
- The pre-state of `check.sh` over a copy of the base run prints 280 `failing` lines (one
  per run, two modes), where the story says 140.
- The part run of the story, on `8b6746c3`: `test262-slice 18 140 280 0 0 140 140 0 0`,
  `passed 140 bound 140 B 0 F 140 R 0`.
