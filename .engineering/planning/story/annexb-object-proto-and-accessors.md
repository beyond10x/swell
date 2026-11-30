---
format: aep.planning-md/3
id: story:annexb-object-proto-and-accessors
kind: story
status: active
title: Object.prototype __proto__, __defineGetter__, __defineSetter__, __lookupGetter__ and __lookupSetter__
summary: builtins/object/legacy.rs (new), object/mod.rs, realm places; order 1; 76 cases (73 failing, 3 passing)
relations:
- decomposes: epic:slice-18-annex-b
scope:
- confidence: inferred
  path: crates/swell/src/builtins/mod.rs
- confidence: inferred
  path: crates/swell/src/builtins/object/legacy.rs
- confidence: cited
  path: crates/swell/src/builtins/object/mod.rs
- confidence: inferred
  path: crates/swell/src/builtins/regexp/mod.rs
- confidence: cited
  path: crates/swell/tests/builtins_object.rs
- confidence: cited
  path: crates/swell/tests/fixtures/realm_places.txt
revision: 7
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:41:15Z", actor: "human:operator", revision: 5, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:41:16Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
---
## Context

Five properties of `%Object.prototype%` in Annex B (`#sec-additional-properties-of-the-object.prototype-object`): the accessor `__proto__` (B.2.2.1: the getter is `ToObject(this).[[GetPrototypeOf]]()`; the setter does RequireObjectCoercible, answers undefined unless the value is an Object or null and `this` is an Object, and throws a `TypeError` when `[[SetPrototypeOf]]` answers false) and the four methods `__defineGetter__ ( P, getter )`, `__defineSetter__ ( P, setter )` (B.2.2.2, B.2.2.3: length 2; ToObject, a `TypeError` unless the function is callable, DefinePropertyOrThrow of an enumerable, configurable accessor) and `__lookupGetter__ ( P )`, `__lookupSetter__ ( P )` (B.2.2.4, B.2.2.5: length 1; ToObject, ToPropertyKey, then up the prototype chain to the first own property: its getter or setter if it is an accessor, else undefined). None exists: `grep -rn '"__proto__"' crates/swell/src` finds only the object literal and JSON code. The object literal form `{ __proto__: v }` (compiler, delivered) is a different thing and stays.

The list of this story, `docs/plan/slice-18/story-proto.cases.txt`, is the key `proto` of `docs/plan/slice-18/scan.tsv`: 76 cases, 73 failing and 3 passing: `test/built-ins/Object/prototype/{__defineGetter__ 11, __defineSetter__ 11, __lookupGetter__ 16, __lookupSetter__ 16, __proto__ 15}` (69, all failing), the four cases of `language/{expressions,statements}/class/elements/private-{getter,setter}-is-not-a-own-property.js` (failing with "the value is not a function": they call `this.__lookupGetter__("#m")`), and the three that pass now and must go on passing: `language/expressions/object/__proto__-permitted-dup.js`, `language/expressions/class/poisoned-underscore-proto.js` and `built-ins/Proxy/set/call-parameters-prototype-dunder-proto.js`.

## Domain relations

- None new: the methods use the object internal methods and DefinePropertyOrThrow that exist.

## Change

Failing tests first: the runner part below on the base, and the one test of the charge.

- `crates/swell/src/builtins/object/legacy.rs` (new), the fourth group of `builtins/object/` after `integrity.rs`, `enumeration.rs` and `from_entries.rs`: `LegacyBuiltin { GetProto, SetProto, DefineGetter, DefineSetter, LookupGetter, LookupSetter }`, `PROTOTYPE_METHODS` with the four methods (names, lengths 2, 2, 1, 1), `CONSTRUCTOR_METHODS` empty, the accessor `__proto__` defined by the helper that defines a getter and a setter with the names `get __proto__` and `set __proto__` (the one RegExp's `PrototypeProperty::Getter` uses, `crates/swell/src/builtins/regexp/mod.rs` line 140 on; if it is private to that file the unit moves it to `crates/swell/src/builtins/mod.rs` beside `define_group_methods`, line 103, and has both call it), and `Agent::run_object_legacy_builtin`. `__lookupGetter__` and `__lookupSetter__` charge a step per prototype hop (the walk may run a Proxy's `getPrototypeOf` and `getOwnPropertyDescriptor` traps, so it runs for the script through the same re-entry protocol as `Object.getPrototypeOf`).
- `crates/swell/src/builtins/object/mod.rs`: `pub(crate) mod legacy;` after `pub(crate) mod integrity;` (line 31), `ObjectBuiltin::Legacy(legacy::LegacyBuiltin)` after `Enumeration` (line 71), the group's `define_group_methods` call after the one of `enumeration::` in the loop at lines 122 to 147, the accessor defined after `define_symbol_data` at line 150, the arm of the dispatch after the arm of `Enumeration`, and the unit test `every_group_module_installs_and_runs_through_its_constructor` (line 596 on) gets the group's methods in its list of expected keys (the keys of the group `legacy` after those of `enumeration`; `__proto__` is an accessor and is checked by its own assertion).
- The walk of the realm: `slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected` writes `crates/swell/tests/fixtures/realm_places.txt` again with the 6 places (the four methods and the getter and the setter of `__proto__`).
- Test (1 added, in `crates/swell/tests/builtins_object.rs` after its last test): `a_lookup_of_a_long_prototype_chain_charges_a_step_per_hop` (a chain of `limit` objects: `__lookupGetter__` of an absent key ends with the step budget's termination and not with a fault or a hang). test262 holds the rest.

Insertion points in shared files. `crates/swell/src/builtins/object/mod.rs`: as named. `crates/swell/src/builtins/mod.rs`: only if the accessor helper moves (a new function after `define_group_methods`). `crates/swell/src/object/builtin_function.rs`: no hunk (`BuiltinId::Object` exists and routes by its outer variant). `crates/swell/tests/fixtures/realm_places.txt`: the new lines only. `crates/swell/tests/main.rs`: no line. The accessor helper lives in `crates/swell/src/builtins/regexp/mod.rs` (line 140), a file `story:annexb-regexp-compile` also edits (its hunks are at lines 67, 155 and 492 to 505, apart from this one, and the later merge keeps both). No `BuiltinId`, no arm of `run_builtin` and no part is added (the variant is inside `ObjectBuiltin`).

## Documentation text

For `for-coordinator.md`: one paragraph "Annex B `Object.prototype` properties": the group `legacy` and the accessor `__proto__`.

## Requirements

No host requirement. No public name of the host interface changes.

Writes: `crates/swell/src/builtins/object/legacy.rs` (new), `crates/swell/src/builtins/object/mod.rs`, `crates/swell/src/builtins/mod.rs` (only if the helper moves), `crates/swell/src/builtins/regexp/mod.rs` (only if the helper moves out of it: its call site), `crates/swell/tests/builtins_object.rs` (one test), `crates/swell/tests/fixtures/realm_places.txt` (regenerated). Order 1; builds at the same time as every other story of order 1.

## Acceptance

`Object.prototype` has `__proto__`, `__defineGetter__`, `__defineSetter__`, `__lookupGetter__` and `__lookupSetter__` as Annex B defines them, and the 76 cases of `docs/plan/slice-18/story-proto.cases.txt` pass in every mode with no run that passed in the base run failing.

Commands: `cargo nextest run --locked -p swell --lib -E 'test(/^builtins::object::/)'` and `cargo nextest run --locked -p swell --test main -E 'test(/^builtins_object::/) | test(/^builtins_symbol_values::/)'` pass and `builtins_object::` counts one test more than on the base; then `slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-18/run-part.sh docs/plan/slice-18/story-proto.cases.txt docs/plan/slice-18/guard-builtins.cases.txt` and `sh docs/plan/slice-18/check.sh docs/plan/slice-18/story-proto.cases.txt .out/test262-base/runs.tsv .out/test262-result/runs.tsv` prints `passed 76 bound 76 B 3 F 73 R 0` and exits 0 (the script counts the 76 cases of the list only, not those of the guard list). Pre-state: with a copy of the base run as the third argument the same command prints `passed 3 bound 3 B 3 F 73 R 73` and 73 lines `failing`.

## Out of scope

The `__proto__` of object literals (delivered); `Object.setPrototypeOf` and `Reflect.setPrototypeOf` (delivered); the Annex B `Function.prototype.caller` (`story:annexb-function-caller`).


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

Delivered on 2026-11-30 by the unit `objproto` (`impl/objproto`, two commits `c97074c3`
and `7d39d61c` on the base `c4a79e4a`), read by one adversary pass and by the
coordinator.

- `crates/swell/src/builtins/object/legacy.rs`: the group `legacy` with
  `LegacyBuiltin::{GetProto, SetProto, DefineGetter, DefineSetter, LookupGetter,
  LookupSetter}`. Its four methods follow those of `enumeration` on
  `%Object.prototype%`; it defines nothing on `%Object%`.
- The accessor `__proto__` is made by `Agent::define_object_proto_accessor` with
  `create_builtin` and `add_property` (RegExp's helper makes a getter only and is not
  moved). Its key follows `toString`, before the keys of the groups: the test helper
  `check_group_keys` compares the whole list of String keys with the base plus the
  groups.
- `__lookupGetter__` and `__lookupSetter__` charge a step per object of the walk and
  hold the current object in one slot of the kept stack, overwritten at each hop
  (`set_kept` of `builtins/array/iteration.rs` is `pub(crate)` for it).
- A change of behaviour: `Object.assign` and every other Set of the key `__proto__` on
  an ordinary object calls the setter (the prototype changes, no own property is made),
  where the base made an own data property. `JSON.parse`, the spread and a literal's
  computed key are unchanged.
- `realm_places.txt` gains six places (`__proto__ get`, `__proto__ set` and the four
  methods under `global.[[Prototype]]`).
- Two for-in tests of `crates/swell/tests/proxy_shape_traps.rs` pin 5 more steps each:
  a for-in spends a step per own key of each object of the chain. A unit that adds a
  key to `%Object.prototype%` adds its count to the same constants.
- Tests: 16 more in `crates/swell/tests/builtins_object.rs` (15 from the pass), one
  unit test of the kept slot and the group's lines in the key-order test of
  `builtins/object/mod.rs`.
- The part run of the story: `passed 76 bound 76 B 3 F 73 R 0` (76 cases, 152 runs).
