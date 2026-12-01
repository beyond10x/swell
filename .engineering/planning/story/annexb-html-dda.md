---
format: aep.planning-md/3
id: story:annexb-html-dda
kind: story
status: active
title: 'The IsHTMLDDA slot: typeof, ToBoolean and loose equality, and $262.IsHTMLDDA'
summary: host_object.rs, host/mod.rs, builtin_function.rs, ops, runner host.rs; new_html_dda_function and a flag on HostObject; closes HOST-115, takes HOST-320; order 1; 34 cases (24 failing, 10 passing)
relations:
- decomposes: epic:slice-18-annex-b
scope:
- confidence: cited
  path: conformance/host/requirements.txt
- confidence: cited
  path: conformance/host/surface.txt
- confidence: cited
  path: crates/swell/src/host/host_object.rs
- confidence: cited
  path: crates/swell/src/host/mod.rs
- confidence: cited
  path: crates/swell/src/object/builtin_function.rs
- confidence: cited
  path: crates/swell/src/object/keyed_entries.rs
- confidence: cited
  path: crates/swell/src/object/promise.rs
- confidence: cited
  path: crates/swell/src/ops/conversion.rs
- confidence: cited
  path: crates/swell/src/ops/operators.rs
- confidence: cited
  path: crates/swell/src/ops/testing.rs
- confidence: cited
  path: crates/swell/src/realm/mod.rs
- confidence: cited
  path: crates/swell/src/script.rs
- confidence: cited
  path: crates/swell/tests/host_objects.rs
- confidence: cited
  path: crates/test262/src/host.rs
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:41:13Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:41:13Z", actor: "human:operator", revision: 7, executor: "agent:coordinator"}
---
## Context

[[IsHTMLDDA]] (`#sec-IsHTMLDDA-internal-slot`, B.3.6): an object with the slot is an object for every operation of the language but three, which treat it as `undefined`: `typeof` answers `"undefined"` (`#sec-typeof-operator-runtime-semantics-evaluation`, a note of B.3.6.1), ToBoolean answers `false` (B.3.6.2) and IsLooselyEqual with `null` or `undefined` answers `true` (B.3.6.3, in either order; `==` between two such objects stays identity). `===`, `Object.is`, `??`, `?.`, default parameters, GetMethod and every `x === undefined` see the object. test262 reaches it through `$262.IsHTMLDDA`, a callable object that answers `null` when called with no argument or with `""` (`harness/` of the pinned checkout: `INTERPRETING.md`, "Host-Defined Functions"; cases call it as `IsHTMLDDA()` or `IsHTMLDDA("")`).

Today nothing exists: `grep -rn "html_dda\|IsHTMLDDA" crates` finds one comment (`crates/swell/src/host/host_object.rs` line 12: "`is_html_dda` (slice 18) is added to [`HostObjectSpec`] by the slice of its requirement") and the runner's header (`crates/test262/src/host.rs` line 4). `docs/design/host-interface.md` has the field `is_html_dda: bool` in `HostObjectSpec` (line 1920) and HOST-115 (line 1993; `conformance/host/requirements.txt` line 115, `HOST-115 pending slice 18`). A host function is made by `Cx::new_host_function(realm, name, length, steps, constructor, data)` (`crates/swell/src/host/mod.rs` line 938): an `ObjectKind::BuiltinFunction` whose `Behaviour::Host { steps, data: Option<HostObject> }` (`crates/swell/src/object/builtin_function.rs`, `create_host_function` line 570) wraps its data in a `HostObject { brand: Brand(0), .. }`. A `HostObject` is not callable (`Overrides` has no [[Call]] and a `KindTag::Host` object has no `has_call`), so the callable `$262.IsHTMLDDA` is a host function, and the slot sits on the `HostObject` record that a host function and a host object both carry.

The design this story builds: the flag `is_html_dda: bool` is a field of `HostObject` (after `error_kind`, `crates/swell/src/host/host_object.rs` line 191), and the slot is given to a host function by one new method of `Cx`, `new_html_dda_function(realm, name, length, steps, data)`: it makes the function through the existing `create_host_function`, whose signature does not change, and then sets the flag on the function's record (making the record when `data` is `None`). `HostObjectSpec` gets no field: its 59 literals do not change, and a host object cannot have the slot after this story; HOST-115 (a host object with the slot) is closed through the host function, and the field `HostObjectSpec.is_html_dda` of the design is the coordinator's to reword in `for-coordinator.md`. One helper `Agent::is_html_dda(object)` reads both places, `ObjectKind::Host(h)` and `Behaviour::Host { data: Some(h) }` of a `BuiltinFunction`, so a flag set on either kind is seen. The new public name is HOST-320 in the range the coordinator gave slice 18: "a host function made by `new_html_dda_function` answers `typeof` `"undefined"`, ToBoolean `false` and `== null` true, is callable, and is an ordinary function in every other operation". The alternative (a host function never carries the slot; `$262.IsHTMLDDA` is a host object with an override table that implements [[Call]]) needs a new call kind in the host interface and is not built.

The list of this story, `docs/plan/slice-18/story-htmldda.cases.txt`, is the key `htmldda` of `docs/plan/slice-18/scan.tsv`: 34 cases whose text names `IsHTMLDDA`, 24 failing and 10 passing. They pass now because `$262.IsHTMLDDA` is undefined and `undefined` behaves as the slot does; they must pass when the object exists (the 10: `annexB/language/expressions/{conditional,does-not-equals,equals,logical-and,logical-not,logical-or,typeof}/emulates-undefined.js`, `logical-assignment/emulates-undefined-{and,or}.js`, `annexB/language/statements/if/emulated-undefined.js`). The 24 failing show the semantics around the three: `typeof`, `===`/`!==`/`Object.is` (`strict-equals`, `strict-does-not-equals`, `Object/is`), the switch, destructuring and `const` patterns and default parameters (`statements/function/default-parameters-emulates-undefined.js`: the object is not `undefined`), `??` (`coalesce`, `logical-assignment-coalesce`: first failure "unresolved is not defined"), `yield*` and `for-of` iterator closing, `class extends` of it, `Array.from`, and the six `String.prototype` calls with a custom matcher or replacer (`match`, `matchAll`, `replace`, `replaceAll`, `search`, `split`: GetMethod answers the object, which is called, answers `null` and ends in the `TypeError`s the cases assert). The one case of `test/annexB/built-ins/TypedArrayConstructors/from/` needs the typed arrays of slice 13 as well as this story's `$262.IsHTMLDDA`: it stays in slice 18 as a case that `story:slice-18-conformance-close` checks (`docs/plan/slice-18/close-later.tsv`), not here. Seven more cases of slice 19 (`staging/sm/`) name `IsHTMLDDA` and need this story; they are slice 19's and go to `for-coordinator.md`.

## Domain relations

- A host function (or host object) → its [[IsHTMLDDA]] slot: zero or one, owned by the object, fixed at creation, read by three operations — inferable (inferred from `docs/design/host-interface.md` line 1920 and `crates/swell/src/object/builtin_function.rs` line 570 on; no `ess/1` document declares it).

## Change

Failing tests first: the runner part below on the base (the 24 cases are the failing tests), and the tests of HOST-115 and HOST-320, red because the method does not exist.

- `crates/swell/src/host/host_object.rs`: `HostObject.is_html_dda: bool` after `error_kind` (line 191); the module comment at line 12 is rewritten. A `HostObject` is built by name in seven places, each gets `is_html_dda: false`, the one change of those hunks: `crates/swell/src/host/host_object.rs` (`for_test`, line 253), `crates/swell/src/host/mod.rs` (line 305, `new_host_object`), `crates/swell/src/object/builtin_function.rs` (line 587, in `create_host_function`), `crates/swell/src/object/promise.rs` (line 126), `crates/swell/src/object/keyed_entries.rs` (line 1048), `crates/swell/src/realm/mod.rs` (line 353) and `crates/swell/src/script.rs` (line 109, a hunk far from the instantiation that the global story edits). The join adds `is_html_dda: false` to every literal that a story of another slice adds on its own base; it does not change a signature.
- `crates/swell/src/host/mod.rs`: `Cx::new_html_dda_function` directly after `new_host_function` (line 938 on): it calls `create_host_function` (unchanged) and then sets the flag on the record in the function's `Behaviour::Host { data }`, making the record (`brand: Brand(0)`, no data) when `data` was `None`; the record sits inline in the `Behaviour`, so the byte charge of the function does not change. `crates/swell/src/object/builtin_function.rs`: the function that reads and sets the record of a host function (a `pub(crate)` setter beside `create_host_function`); no change to the signature of `create_host_function`.
- The three operations, each one hunk and no more, all through one new `Agent::is_html_dda(object) -> Completion<bool>` in `crates/swell/src/ops/testing.rs` (after `is_loosely_equal`, line 165 on), which reads `ObjectKind::Host(h)` and `Behaviour::Host { data: Some(h) }`: `type_of` in `crates/swell/src/ops/operators.rs` (line 172, the `Value::Object` arm: `"undefined"` before the `has_call` test), `to_boolean` in `crates/swell/src/ops/conversion.rs` (line 157: `Value::Object(object)` answers `!self.is_html_dda(object)?`, `Value::Symbol(_)` stays true), `is_loosely_equal` in `crates/swell/src/ops/testing.rs` (a new arm before the `Undefined | Null` pair arm: an Object with the slot and `null` or `undefined` on the other side, in both orders, answers true). `crates/swell/src/interp/dispatch.rs` has no hunk: `typeof_value`, `typeof_global`, `typeof_name`, `not`, `jump_if` and `loose_equality` already call these functions; the other callers of `to_boolean` (`Boolean(x)`, the proxy traps, `array_patterns.rs`, `iteration.rs`) inherit the flag, which is what B.3.6.2 asks. The unit checks every other `Value::Object(_) => true` it finds with `grep -rn "Object(_) => true" crates/swell/src/ops crates/swell/src/interp` and changes only a ToBoolean.
- `crates/test262/src/host.rs`: `$262.IsHTMLDDA`, made in each realm with `new_html_dda_function` after the `eval_script` function (line 405) and listed as the entry `(dollar, "IsHTMLDDA", Value::Object(..))` directly after the entry `(dollar, "evalScript", ..)` of the list at line 411 on, whose steps answer `null` for every call; the header (lines 3 to 5) drops `IsHTMLDDA` from the list of members that come later. Slices 13, 14 and 16 write the same list and the same function (slice 16 adds `gc` beside `createRealm` and `evalScript`): each adds its own entry and the later merge keeps all of them.
- HOST-115 and HOST-320: `conformance/host/requirements.txt` line 115 becomes `HOST-115 test swell::host_objects::host_115_a_host_function_with_is_html_dda_is_undefined_to_typeof_false_to_not_and_equal_to_null`, and the line `HOST-320 test swell::host_objects::host_320_a_host_function_made_as_html_dda_is_callable_and_undefined_to_typeof` is added in the sort order of the file; `conformance/host/surface.txt` gets the hash lines by the task that writes it (`slot task host-surface`). The text of both requirements goes to `for-coordinator.md`, and these two files change only once the coordinator has put it into `docs/design/host-interface.md`: the acceptance does not need them in the unit's commit, the coordinator runs `host-requirements-check` after the merge.
- Tests (3 added, in `crates/swell/tests/host_objects.rs` after its last test): the two named above and `a_host_function_with_the_slot_is_charged_like_one_without_and_collected` (the byte charge of the function with the slot equals that of the same function without it, since the record is inline; a collection frees it and credits all of it). test262 holds the rest.

Insertion points in shared files. `crates/swell/src/object/builtin_function.rs`: the setter beside `create_host_function` and the literal at line 587 only; no `BuiltinId`, no `run_builtin` hunk and no part is added. `crates/swell/src/host/mod.rs`: after `new_host_function` and the literal at line 305. `crates/swell/src/interp/dispatch.rs`: none. `conformance/host/surface.txt`: the new hash lines only. `crates/swell/tests/main.rs`: no line.

## Documentation text

For `for-coordinator.md`: the paragraph "[[IsHTMLDDA]]" for `docs/design/engine.md` (the three operations, the exclusions above, the runner's object), the method for `docs/design/host-interface.md` (the section of host objects and functions) with the field `HostObjectSpec.is_html_dda` of line 1920 reworded, HOST-115 reworded to say "host function" and HOST-320 in full.

## Requirements

Closes HOST-115 (`pending slice 18` becomes a test) and takes HOST-320 (new, range 320 to 339 of slice 18). The public surface of the host interface changes by `Cx::new_html_dda_function` (new) and nothing else.

Writes: `crates/swell/src/host/host_object.rs`, `crates/swell/src/host/mod.rs`, `crates/swell/src/object/builtin_function.rs`, `crates/swell/src/object/promise.rs`, `crates/swell/src/object/keyed_entries.rs`, `crates/swell/src/realm/mod.rs`, `crates/swell/src/script.rs` (the one literal), `crates/swell/src/ops/operators.rs`, `crates/swell/src/ops/conversion.rs`, `crates/swell/src/ops/testing.rs`, `crates/test262/src/host.rs`, `crates/swell/tests/host_objects.rs`, `conformance/host/requirements.txt`, `conformance/host/surface.txt`. Order 1; builds at the same time as every other story of order 1.

## Acceptance

A host function with the slot answers `"undefined"` to `typeof`, `false` to ToBoolean and true to `== null` and `== undefined`, is called as the function it is, and the 34 cases of `docs/plan/slice-18/story-htmldda.cases.txt` pass in every mode with no run that passed in the base run failing.

Commands: `cargo nextest run --locked -p swell --test main -E 'test(/^host_objects::/) | test(/^host_overrides::/)'` passes and `host_objects::` counts three tests more than on the base; `cargo nextest run --locked -p swell-test262` passes; `git grep -n "HostObjectSpec" crates/swell/src/host/host_object.rs | grep is_html_dda` prints nothing; then `slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-18/run-part.sh docs/plan/slice-18/story-htmldda.cases.txt docs/plan/slice-18/guard-statements.cases.txt` and `sh docs/plan/slice-18/check.sh docs/plan/slice-18/story-htmldda.cases.txt .out/test262-base/runs.tsv .out/test262-result/runs.tsv` prints `passed 34 bound 34 B 10 F 24 R 0` and exits 0 (the script counts the 34 cases of the list only, not those of the guard list). Pre-state: with a copy of the base run as the third argument the same command prints `passed 10 bound 10 B 10 F 24 R 24` and 24 lines `failing`.

## Out of scope

`document.all` and any DOM object (`epic:slice-18-annex-b`, out of scope); a host object with the slot (`HostObjectSpec` has no field); the TypedArray case of `test/annexB/built-ins/TypedArrayConstructors/` (checked by the close once slice 13 is in); `[[IsHTMLDDA]]` of a Proxy or of a bound function.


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

Delivered on 2026-11-30 by the unit `htmldda` (`impl/htmldda`, the commits `19252c8b`,
`d407d538` and `db186ebf` on the base `c4a79e4a`, with the wave branch merged at
`6a4326e2`), read by one adversary pass and by the coordinator.

- `crates/swell/src/host/mod.rs`, `host/host_object.rs`, `object/builtin_function.rs`:
  `Cx::new_html_dda_function`, a host function with the [[IsHTMLDDA]] flag in its
  behaviour record. A host object never has the flag.
- `crates/swell/src/ops/testing.rs`: `is_html_dda`, read by `typeof`, ToBoolean and
  IsLooselyEqual and nowhere else. `==` with `null` or `undefined` is `true` in both
  orders; `==` between two such objects stays identity.
- `crates/compiler/src/bytecode.rs`, `expression.rs`, `lib.rs`, `disasm.rs` and
  `crates/swell/src/interp/`: the instruction `JumpIfNullish(t)`, used by `a ?? b`,
  `a ??= b` and each `?.`. It tests for `undefined` and `null` strictly and reads no
  slot. Steps per turn: `o ?? 0` 22 (24 before the unit), `o?.a?.b` 25 (31),
  `o?.a?.b ?? 0` 27 (35).
- `crates/test262/src/host.rs`: `$262.IsHTMLDDA`, which answers `null` to every call.
- Tests: `crates/swell/tests/host_objects.rs` (1,034 added lines; HOST-115 and HOST-320
  each have a test there), six regenerated goldens under `crates/compiler/tests/sources/`.
- The part run of the story: `passed 34 bound 34 B 10 F 24 R 0`.
- Not edited by the unit: `conformance/host/requirements.txt` and the design documents;
  the coordinator writes them at the merge.
