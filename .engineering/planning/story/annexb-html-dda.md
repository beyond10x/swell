---
format: aep.planning-md/3
id: story:annexb-html-dda
kind: story
status: draft
title: 'The IsHTMLDDA slot: typeof, ToBoolean and loose equality, and $262.IsHTMLDDA'
summary: host_object.rs, host/mod.rs, builtin_function.rs, ops, runner host.rs; closes HOST-115, takes HOST-320; order 1; 34 cases (24 failing, 10 passing)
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
  path: crates/swell/src/ops/conversion.rs
- confidence: cited
  path: crates/swell/src/ops/operators.rs
- confidence: cited
  path: crates/swell/src/ops/testing.rs
- confidence: cited
  path: crates/swell/tests/host_objects.rs
- confidence: cited
  path: crates/test262/src/host.rs
revision: 2
---
## Context

[[IsHTMLDDA]] (`#sec-IsHTMLDDA-internal-slot`, B.3.6): an object with the slot is an object for every operation of the language but three, which treat it as `undefined`: `typeof` answers `"undefined"` (`#sec-typeof-operator-runtime-semantics-evaluation`, a note of B.3.6.1), ToBoolean answers `false` (B.3.6.2) and IsLooselyEqual with `null` or `undefined` answers `true` (B.3.6.3, in either order; `==` between two such objects stays identity). `===`, `Object.is`, `??`, `?.`, default parameters, GetMethod and every `x === undefined` see the object. test262 reaches it through `$262.IsHTMLDDA`, a callable object that answers `null` when called with no argument or with `""` (`harness/` of the pinned checkout: `INTERPRETING.md`, "Host-Defined Functions"; cases call it as `IsHTMLDDA()` or `IsHTMLDDA("")`).

Today nothing exists: `grep -rn "html_dda\|IsHTMLDDA" crates` finds one comment (`crates/swell/src/host/host_object.rs` line 12: "`is_html_dda` (slice 18) is added to [`HostObjectSpec`] by the slice of its requirement") and the runner's header (`crates/test262/src/host.rs` line 4). `docs/design/host-interface.md` has the field `is_html_dda: bool` in `HostObjectSpec` (line 1920) and HOST-115 (line 1993; `conformance/host/requirements.txt` line 115, `HOST-115 pending slice 18`). A host function is made by `Cx::new_host_function(realm, name, length, steps, constructor, data)` (`crates/swell/src/host/mod.rs` line 938), whose `data` is the only host record a function can carry (`Behaviour::Host { steps, data: Option<HostObject> }` in `crates/swell/src/object/builtin_function.rs`, `create_host_function` line 570), and the design has no way to give a function the slot.

The decision this story carries (the report's question 3, default A): `HostObjectSpec.is_html_dda` is honoured for a host object as the design says, and a host function gets the slot by one new method of `Cx`, `new_html_dda_function(realm, name, length, steps, data)` (the same as `new_host_function` with the slot set; no parameter is added to the existing method, so its callers and `conformance/host/surface.txt` for it do not change). The new public name is HOST-320 in the range the coordinator gave slice 18: "a host function made by `new_html_dda_function` answers `typeof` `"undefined"`, ToBoolean `false` and `== null` true, is callable, and is an ordinary function in every other operation". Alternative B (a host function never carries the slot; `$262.IsHTMLDDA` is a host object with an override table that implements [[Call]]) is possible only if `Overrides` can give [[Call]], which the design's `Overrides` does not list.

The list of this story, `docs/plan/slice-18/story-htmldda.cases.txt`, is the key `htmldda` of `docs/plan/slice-18/scan.tsv`: 34 cases whose text names `IsHTMLDDA`, 24 failing and 10 passing. They pass now because `$262.IsHTMLDDA` is undefined and `undefined` behaves as the slot does; they must pass when the object exists (the 10: `annexB/language/expressions/{conditional,does-not-equals,equals,logical-and,logical-not,logical-or,typeof}/emulates-undefined.js`, `logical-assignment/emulates-undefined-{and,or}.js`, `annexB/language/statements/if/emulated-undefined.js`). The 24 failing show the semantics around the three: `typeof`, `===`/`!==`/`Object.is` (`strict-equals`, `strict-does-not-equals`, `Object/is`), the switch, destructuring and `const` patterns and default parameters (`statements/function/default-parameters-emulates-undefined.js`: the object is not `undefined`), `??` (`coalesce`, `logical-assignment-coalesce`: first failure "unresolved is not defined"), `yield*` and `for-of` iterator closing, `class extends` of it, `Array.from`, and the six `String.prototype` calls with a custom matcher or replacer (`match`, `matchAll`, `replace`, `replaceAll`, `search`, `split`: GetMethod answers the object, which is called, answers `null` and ends in the `TypeError`s the cases assert). The one case of `test/annexB/built-ins/TypedArrayConstructors/from/` needs binary data and is in `docs/plan/slice-18/close-later.tsv` for slice 13, not here.

## Domain relations

- A host function (or host object) → its [[IsHTMLDDA]] slot: zero or one, owned by the object, fixed at creation, read by three operations — inferable (inferred from `docs/design/host-interface.md` line 1920, `HostObjectSpec.is_html_dda`, and `crates/swell/src/object/builtin_function.rs` line 570 on; no `ess/1` document declares it).

## Change

Failing tests first: the runner part below on the base (the 24 cases are the failing tests), and the tests of HOST-115 and HOST-320, red because the field and the method do not exist.

- `crates/swell/src/host/host_object.rs`: `HostObjectSpec.is_html_dda: bool` after `overrides` (line 183), and `HostObject.is_html_dda: bool` after `error_kind` (line 191), set by `new_host_object` (`crates/swell/src/host/mod.rs` line 688); the module comment at line 12 is rewritten. A `HostObjectSpec` is built by name in the tests and by the runner (find with `grep -rn "HostObjectSpec {" crates`): each literal gets `is_html_dda: false`, the one change of those files.
- `crates/swell/src/host/mod.rs`: `Cx::new_html_dda_function` directly after `new_host_function` (line 938 on): the same body, with `create_host_function` taking the flag. `crates/swell/src/object/builtin_function.rs`: `create_host_function` (line 570) takes `is_html_dda: bool` and stores it in the `HostObject` of the `Behaviour::Host` data (a record is made when `data` is Some or the flag is set; the byte charge counts it).
- The three operations, each one hunk and no more, all through one new `Agent::is_html_dda(object) -> Completion<bool>` in `crates/swell/src/ops/testing.rs` (after `is_loosely_equal`, line 165 on): `type_of` in `crates/swell/src/ops/operators.rs` (line 172, the `Value::Object` arm: `"undefined"` before the `has_call` test), `to_boolean` in `crates/swell/src/ops/conversion.rs` (line 157: `Value::Object(object)` answers `!self.is_html_dda(object)?`, `Value::Symbol(_)` stays true), `is_loosely_equal` in `crates/swell/src/ops/testing.rs` (a new arm before the `Undefined | Null` pair arm: an Object with the slot and `null` or `undefined` on the other side, in both orders, answers true). `crates/swell/src/interp/dispatch.rs` has no hunk: `typeof_value`, `typeof_global`, `typeof_name`, `jump_if` and `loose_equality` already call these functions; the unit checks every other `Value::Object(_) => true` it finds with `grep -rn "Object(_) => true" crates/swell/src/ops crates/swell/src/interp` and changes only a ToBoolean.
- `crates/test262/src/host.rs`: `$262.IsHTMLDDA`, made in each realm with `new_html_dda_function` after `evalScript` (line 405, and its entry in the list of members at line 411 on), whose steps answer `null` for every call; the header (lines 3 to 5) drops `IsHTMLDDA` from the list of members that come later.
- HOST-115 and HOST-320: `conformance/host/requirements.txt` line 115 becomes `HOST-115 test swell::host_objects::host_115_a_host_object_with_is_html_dda_is_undefined_to_typeof_false_to_not_and_equal_to_null`, and the line `HOST-320 test swell::host_objects::host_320_a_host_function_made_as_html_dda_is_callable_and_undefined_to_typeof` is added in the sort order of the file; `conformance/host/surface.txt` gets the hash lines by the task that writes it (`slot task host-surface`). The text of both requirements goes to `for-coordinator.md` (ruling 2), and these two files change only once the coordinator has put it into `docs/design/host-interface.md`: the acceptance does not need them in the unit's commit, the coordinator runs `host-requirements-check` after the merge.
- Tests (3 added, in `crates/swell/tests/host_objects.rs` after its last test): the two named above and `a_host_function_with_the_slot_is_collected_and_charged_like_one_without` (the byte charge of the function with the slot equals the other's plus the flag's record; a collection frees it). test262 holds the rest.

Insertion points in shared files. `crates/swell/src/object/builtin_function.rs`: the signature and body of `create_host_function` (line 570) only; no `BuiltinId` and no `run_builtin` hunk. `crates/swell/src/host/mod.rs`: after `new_host_function`. `crates/swell/src/interp/dispatch.rs`: none. `conformance/host/surface.txt`: the new hash lines only. `crates/swell/tests/main.rs`: no line.

## Documentation text

For `for-coordinator.md`: the paragraph "[[IsHTMLDDA]]" for `docs/design/engine.md` (the three operations, the exclusions above, the runner's object), the field and the method for `docs/design/host-interface.md` (the section of host objects and functions, near line 1920), HOST-115 reworded to say "host object or function" and HOST-320 in full.

## Requirements

Closes HOST-115 (`pending slice 18` becomes a test) and takes HOST-320 (new, range 320 to 339 of slice 18). The public surface of the host interface changes by `HostObjectSpec.is_html_dda` (already in the design) and `Cx::new_html_dda_function` (new).

Writes: `crates/swell/src/host/host_object.rs`, `crates/swell/src/host/mod.rs`, `crates/swell/src/object/builtin_function.rs`, `crates/swell/src/ops/operators.rs`, `crates/swell/src/ops/conversion.rs`, `crates/swell/src/ops/testing.rs`, `crates/test262/src/host.rs`, every literal of `HostObjectSpec` in `crates/` (one field each), `crates/swell/tests/host_objects.rs`, `conformance/host/requirements.txt`, `conformance/host/surface.txt`. Order 1; builds at the same time as every other story of order 1.

## Acceptance

A host object or host function with the slot answers `"undefined"` to `typeof`, `false` to ToBoolean and true to `== null` and `== undefined`, is called as the function it is, and the 34 cases of `docs/plan/slice-18/story-htmldda.cases.txt` pass in every mode with no run that passed in the base run failing.

Commands: `cargo nextest run --locked -p swell --test main -E 'test(/^host_objects::/) | test(/^host_overrides::/)'` passes and `host_objects::` counts three tests more than on the base; `cargo nextest run --locked -p swell-test262` passes; then `slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-18/run-part.sh docs/plan/slice-18/story-htmldda.cases.txt docs/plan/slice-18/guard-statements.cases.txt` and `sh docs/plan/slice-18/check.sh docs/plan/slice-18/story-htmldda.cases.txt .out/test262-base/runs.tsv .out/test262-result/runs.tsv` prints `passed 34 bound 34 B 10 F 24 R 0` and exits 0.

## Out of scope

`document.all` and any DOM object (`epic:slice-18-annex-b`, out of scope); the TypedArray case of `test/annexB/built-ins/TypedArrayConstructors/` (slice 13); `[[IsHTMLDDA]]` of a Proxy or of a bound function.


## Rules every story carries

- No `unsafe` (every crate forbids it), no third-party crate, no panic in library code (no `unwrap`, `expect`, unchecked index or arithmetic that can overflow; an error is a completion or a `Result`). The engine crates are `#![no_std]` with `extern crate alloc`: `core::` and `alloc::` paths, float functions from `swell_num`, `task libm-check` holds this.
- The failing test is written first and its red output kept for the report. A test of the story's own is added only for what test262 does not hold (a host requirement, a limit or budget, a charge of steps or bytes, a fault the engine must not raise); each is under 1.5 CPU seconds alone, one over 5 s is named with its time in the report, and the story says how many it adds.
- Time: a test runs at most 60 s, the gate's test steps end within 120 s, a pool job ends within 10 minutes unless it names its time with `slot --timeout` (30 minutes at most; `SLOT_TIMEOUT=30m cargo ...` for a call the shim wraps). A job that ended with exit 124 is not started again unchanged. A `timeout` wrapped around a command extends nothing.
- No Python in anything committed (Rust, POSIX sh, awk). A script that only measures, probes, watches or waits starts without the `slot` prefix; a build or a test takes it (`slot task check`, `cargo` through the shim).
- One integration-test binary per crate: a new test file goes under `crates/<crate>/tests/` and `sh taskfiles/test-main.sh write` regenerates `tests/main.rs`, which a unit that meets a conflict in it regenerates, taking either side. No debug info in test builds. An expensive product is made once, never per test.
- No person's name, login, employer name, home path or private host name, no decision number of a session, no time estimate and no effort size in any file of the repository or in a commit message.
- Public names of the host interface (`conformance/host/surface.txt`, compared by the gate) change only where the story says so. The files that are the coordinator's are not edited: `CHANGELOG.md`, `AGENTS.md`, `README.md`, `Cargo.lock`, `conformance/test262/expected.txt`, `conformance/test262/expected.digest`, `conformance/slices-delivered.txt`, `website/data/status.json`, `docs/plan/waves.md`, `docs/plan/slice-18/` and everything under `.engineering/`; the text a story would put there goes into `<scratch>/for-coordinator.md` and the report says so.
- A story that adds a function to the realm regenerates `crates/swell/tests/fixtures/realm_places.txt` with `slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected`; a conflict in that file is resolved by running the task again, taking either side first.
- The unit runs the runner on a part of the checkout, never the full run, and never `slot task check` (the coordinator runs the whole gate once on the wave branch). Edit no file while a job of the unit runs.
