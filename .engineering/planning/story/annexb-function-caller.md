---
format: aep.planning-md/3
id: story:annexb-function-caller
kind: story
status: active
title: The caller property of non-strict functions
summary: end of instantiate_function in ecmascript_function.rs; order 1; 23 cases (all failing)
relations:
- decomposes: epic:slice-18-annex-b
scope:
- confidence: inferred
  path: crates/compiler/src/bytecode.rs
- confidence: cited
  path: crates/swell/src/object/ecmascript_function.rs
- confidence: cited
  path: crates/swell/tests/builtins_function.rs
revision: 7
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:41:11Z", actor: "human:operator", revision: 5, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:41:11Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
---
## Context

The feature `caller` (`conformance/test262/features.txt` line 114, `run caller`): test262 runs 23 cases that read the `caller` property of a non-strict function: the 21 of `test/built-ins/Function/15.3.5.4_2-*gs.js` (`gNonStrict.caller` read from a non-strict function that a strict function, a strict eval, `bind` or `call` reached) and the two of `test/language/arguments-object/10.6-13-a-{2,3}.js` (`arguments.callee.caller`, with the branch "if it is `undefined` the extension is not supported, fake it"). All 23 fail with "TypeError: 'caller', 'callee' and 'arguments' may not be accessed": the read finds `Function.prototype.caller`, the accessor of AddRestrictedFunctionProperties (`#sec-addrestrictedfunctionproperties`) whose getter is `%ThrowTypeError%`. The specification allows the extension and bounds it (`#sec-forbidden-extensions`): an implementation that gives a function an own `caller` must never let the value, as `[[Get]]` or `[[GetOwnProperty]]` sees it, be a strict function. The cases ask nothing more: they do not assert a value (`15.3.5.4_2-12gs.js` has no assertion at all: the read must not throw).

The design this story builds: an ordinary non-strict function made by a FunctionDeclaration, a FunctionExpression or `Function(...)` (not an arrow, a method, a getter, a setter, a generator, an async function or a class constructor) has an own data property `caller` with the value `undefined`, not writable, not enumerable, configurable; `Function.prototype.caller` and `%ThrowTypeError%` stay as they are (`test/built-ins/Function/prototype/caller/prop-desc.js` and the `throw-type-error` cases, which pass now, keep passing); the value is never a function, so never a strict one, and `arguments.callee.caller === undefined` takes the branch test262 gives it. Not built: the real caller (the nearest sloppy caller function, else `null`), which needs the frame stack's callee at the read and an exotic [[Get]]; no case of slice 18 or of an earlier slice asks for it, and 13 cases of slice 19 do (see Out of scope).

The list of this story, `docs/plan/slice-18/story-caller.cases.txt`, is the key `caller` of `docs/plan/slice-18/scan.tsv`: 23 cases, all failing.

## Domain relations

- A non-strict function object → its `caller` property: zero or one, owned by the function, a data property with a fixed value — inferable (inferred from `crates/swell/src/object/ecmascript_function.rs` lines 746 to 795, where `instantiate_function` adds `length`, `name` and `prototype` the same way; ECMA-262 `#sec-forbidden-extensions` allows it; no `ess/1` document declares it).

## Change

Failing tests first: the runner part below on the base, and the two tests of the charge.

- `crates/swell/src/object/ecmascript_function.rs`, `instantiate_function` (line 662): after the `prototype` of a constructor and the `prototype` of a generator (the end of the function, line 795) and before `Ok(function)`: when the template is not strict and is none of the kinds above, `self.add_property(function, caller_key, Property::data(Value::Undefined, false, false, true))` with the key from `self.name_key("caller")?`, through the same charge `add_property` makes for the three before it. The template's strictness and kind are read from the compiled function template the function already reads (`template.generator`, `template.asynchronous`; the unit finds the strict flag and the kind in `swell_compiler::bytecode::FunctionTemplate`, and adds a field there only if none holds the kind, in which case the story says so in its report because `bytecode.rs` is shared).
- `crates/swell/src/builtins/function.rs`: the function made by `Function(...)` and by the other dynamic constructors goes through `instantiate_function` (the unit checks); no hunk if it does.
- The tests of earlier slices that this turns red: every test that pins the own keys of a function object, its memory or the bytes of a realm (the unit searches `crates/swell/tests/` and `crates/swell/src/` for `ownKeys` of a function, `realm_padding.rs`, `budgets.rs`, `collect.rs` and the realm-size tasks) is named in the report with the one-line change that keeps its subject; none changes in kind. test262 cases that read the own keys of a function (`built-ins/Function/`, `built-ins/Object/getOwnPropertyNames/`) are in `docs/plan/slice-18/guard-functions.cases.txt` (the 871 passing cases of `built-ins/Function/`, of `built-ins/Object/{getOwnPropertyNames,getOwnPropertyDescriptors,keys}/` and of `language/arguments-object/`, and `built-ins/Object/internals/DefineOwnProperty/consistent-value-function-caller.js`, which reads `caller` of a non-strict function and keeps passing with the constant `undefined`) and must go on passing.
- Tests (2 added, in `crates/swell/tests/builtins_function.rs` after its last test): `a_sloppy_function_has_an_own_undefined_caller_and_a_strict_one_has_none` (declaration, expression and `Function(...)` have it with the descriptor above; an arrow, a method, a generator, an async function, a class constructor and a strict function have none; `Function.prototype.caller` is still the poisoned accessor) and `a_function_with_caller_charges_the_property` (the memory charge of a function object grows by one property and a collection credits it).

Insertion points in shared files. `crates/swell/src/object/ecmascript_function.rs`: the end of `instantiate_function` only. `crates/compiler/src/bytecode.rs`: none, unless the template lacks the kind (see above), then one field at the end of `FunctionTemplate`. `crates/swell/tests/main.rs`: no line.

## Documentation text

For `for-coordinator.md`: the paragraph "The `caller` property of a function", as the decision above, with the reason ("no case asks for a value; the real caller is not built").

## Requirements

No host requirement. No public name of the host interface changes.

Writes: `crates/swell/src/object/ecmascript_function.rs`, `crates/swell/tests/builtins_function.rs`, and the tests of earlier slices named above. Order 1; builds at the same time as every other story of order 1.

## Acceptance

A non-strict ordinary function has an own `caller` that reads `undefined` and never throws, and the 23 cases of `docs/plan/slice-18/story-caller.cases.txt` pass in every mode with no run that passed in the base run failing.

Commands: `cargo nextest run --locked -p swell --test main -E 'test(/^builtins_function::/) | test(/^collect::/) | test(/^budgets::/) | test(/^realm_padding::/)'` passes and `builtins_function::` counts two tests more than on the base; then `slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-18/run-part.sh docs/plan/slice-18/story-caller.cases.txt docs/plan/slice-18/guard-functions.cases.txt` and `sh docs/plan/slice-18/check.sh docs/plan/slice-18/story-caller.cases.txt .out/test262-base/runs.tsv .out/test262-result/runs.tsv` prints `passed 23 bound 23 B 0 F 23 R 0` and exits 0 (the script counts the 23 cases of the list only, not those of the guard list). Pre-state: with a copy of the base run as the third argument the same command prints `passed 0 bound 0 B 0 F 23 R 23` and 23 lines `failing`.

## Out of scope

A real caller (`f.caller` answering the calling function): it is not built, and 13 cases of slice 19 that fail at the base with "'caller', 'callee' and 'arguments' may not be accessed" need one or `null` (they stay slice 19's; their paths are in `for-coordinator.md`, and the close names them); `arguments.caller`; the `caller` and `arguments` accessors of `Function.prototype` (unchanged).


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

Delivered on 2026-11-30 by the unit `fncaller` (`impl/fncaller`, two commits `572cd63f`
and `9762b9f3` on the base `c4a79e4a`), read by one adversary pass and by the
coordinator.

- `crates/swell/src/object/ecmascript_function.rs`: at the end of
  `instantiate_function`, a function that is a constructor and not strict gets the own
  data property `caller` (`undefined`, not writable, not enumerable, configurable)
  through `add_property`, after `length`, `name` and `prototype`. No other source file
  changes.
- Every other function finds the accessor of `%Function.prototype%`, unchanged.
- The value is `undefined` at every read; the real caller is not built. Thirteen cases
  that assert a value stay out of the run by name.
- A for-in over a function with a named key spends one more step (the key is visited
  and not enumerable): the pin of `proxy_shape_traps.rs` moves from 69 to 70.
- Two older tests (`classes.rs`, `computed_names_and_object_spread.rs`) compare the
  whole key list of a function, with `,caller` in non-strict code.
- Tests: `crates/swell/tests/builtins_function.rs` gains 359 lines, five tests from the
  pass among them.
- `heap_bytes()` after a run that ended in the memory budget stays above its reading
  before the run by the capacity the arenas grew; `live_bytes()` comes back. The same
  holds without the property.
- The part run of the story: `passed 23 bound 23 B 0 F 23 R 0`.
