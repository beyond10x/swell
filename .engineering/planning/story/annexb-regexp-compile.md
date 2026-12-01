---
format: aep.planning-md/3
id: story:annexb-regexp-compile
kind: story
status: active
title: RegExp.prototype.compile with the realm and legacy-features slots
summary: object/regexp.rs, builtins/regexp/mod.rs, realm places; order 1; 24 cases (all failing)
relations:
- decomposes: epic:slice-18-annex-b
scope:
- confidence: cited
  path: crates/swell/src/builtins/regexp/mod.rs
- confidence: cited
  path: crates/swell/src/object/regexp.rs
- confidence: cited
  path: crates/swell/tests/fixtures/realm_places.txt
- confidence: cited
  path: crates/swell/tests/regexp_objects.rs
revision: 6
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:41:16Z", actor: "human:operator", revision: 4, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:41:17Z", actor: "human:operator", revision: 5, executor: "agent:coordinator"}
---
## Context

`RegExp.prototype.compile ( pattern, flags )` (B.2.4.1, `#sec-regexp.prototype.compile`, length 2): RegExpInitialize on an object that already exists. Steps 3 and 4 read two slots of RegExpAlloc (`#sec-regexpalloc`): a `TypeError` when the realm of the receiver is not the current realm (the cross-realm case), and a `TypeError` when [[LegacyFeaturesEnabled]] is false, which RegExpAlloc sets to true only when `newTarget` is the current realm's `%RegExp%` (the subclass case). Steps 5 to 8: when `pattern` is a RegExp, `flags` must be undefined (else `TypeError`) and the pattern and flags are that object's [[OriginalSource]] and [[OriginalFlags]]; otherwise they are `pattern` and `flags`. Then RegExpInitialize, which sets `lastIndex` to 0 with a strict `Set` (a non-writable `lastIndex` throws). The answer is the receiver.

The design says what the story builds and what it keeps out: `docs/design/engine.md` item 4 at line 3430 ("What `RegExp.prototype.compile` needs": the three slots of the record are replaced in place, the new program charged before it is made and the old one credited when it is replaced, with the bytes the record owns changed by the difference), and `crates/swell/src/object/regexp.rs` lines 11 to 14 ("Not kept: [[LegacyFeaturesEnabled]] and the [[Realm]] of RegExpAlloc, which only `RegExp.prototype.compile` (slice 18) and the legacy static properties read"). The epic keeps `legacy-regexp` (the statics `RegExp.$1`, `RegExp.lastMatch`, `conformance/test262/features.txt` line 162) out of scope; the slot [[LegacyFeaturesEnabled]] itself is one boolean that `compile` needs, and this story keeps it (the statics read the same slot later).

The list of this story, `docs/plan/slice-18/story-regexp.cases.txt`, is the key `regexp` of `docs/plan/slice-18/scan.tsv`: 24 cases, all failing: the 21 of `test/annexB/built-ins/RegExp/prototype/compile/`, `.../flags/order-after-compile.js` and the two of `.../Symbol.split/` (`Symbol.match-getter-recompiles-source.js`, `toint32-limit-recompiles-source.js`), which call `compile` from inside a getter or a conversion while a `split` runs.

## Domain relations

- A RegExp object → its [[Realm]] and [[LegacyFeaturesEnabled]]: one to one each, owned by the object, set once by RegExpAlloc and never changed — inferable (inferred from ECMA-262 `#sec-regexpalloc` and `crates/swell/src/object/regexp.rs` lines 11 to 14, which name them as not kept until this slice; no `ess/1` document declares it).
- A RegExp object → its program: one to one, owned by the object, replaced in place by `compile`; the bytes the record owns follow the program — inferable (inferred from `docs/design/engine.md` line 3426 to 3433).

## Change

Failing tests first: the runner part below on the base, and the three tests below.

- `crates/swell/src/object/regexp.rs`: `RegExpObject` gets two fields after `program` (line 36): `realm: RealmRef` and `legacy_features: bool`, and a method `replace(&mut self, source, flags, program) -> (old program bytes)` that stores the three slots at once; the module comment (lines 11 to 14) is rewritten to say they are kept. `RegExpObject::trace` is unchanged (a realm handle is no heap value; the unit checks whether `RealmRef` needs marking and follows the other kinds that hold one).
- `crates/swell/src/builtins/regexp/mod.rs`: `RegExpBuiltin::Compile` after the last variant of the enum (line 67 on); `PrototypeProperty::Method("compile", 2, RegExpBuiltin::Compile)` as the first entry of `PROTOTYPE_PROPERTIES` (line 155, before `exec`), whose array length 18 becomes 19; the arm in the function that runs the builtins (`run_regexp_builtin`) after the arm of `Exec`; RegExpAlloc (find `regexp_initialize` at line 492 and its callers, `regexp_create` at line 484 and the constructor) records the realm and sets `legacy_features` as the specification does; `compile` itself in the same file after `regexp_initialize_kept` (line 505): the program is compiled and charged before the old one is credited, so a refusal of the budget (the pattern too large) leaves the object as it was and throws; `lastIndex` is set with the strict `Set`.
- The walk of the realm: `slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected` writes `crates/swell/tests/fixtures/realm_places.txt` again with the one place `global.RegExp.prototype.compile`.
- Tests (3 added, in `crates/swell/tests/regexp_objects.rs` after its last test): `compile_replaces_the_program_and_moves_the_bytes_by_the_difference` (a literal of a short pattern, `compile` to a long one: the bytes the record owns grow by the difference and shrink back on a second `compile`; a collection at the end frees the record and credits all of it) and `a_compile_the_budget_refuses_leaves_the_object_as_it_was` (a pattern whose program the memory budget refuses: `compile` throws the budget's error, `source` and `flags` and `exec` behave as before) and `compile_throws_a_type_error_on_a_subclass_instance_and_on_an_instance_of_another_realm` (steps 3 and 4 of `#sec-regexp.prototype.compile` with [[Realm]] and [[LegacyFeaturesEnabled]]: `class R extends RegExp {}`, `RegExp.prototype.compile.call(new R("a"))` throws a `TypeError`, a plain `RegExp` object made in the other realm that `an_invalid_pattern_or_flags_throw_a_syntax_error_of_the_realm` of the same file already creates with `support::host::realm(&mut agent)` throws a `TypeError` when this realm's `compile` is called on it, and a plain instance of this realm does not throw). The two test262 cases of these throws (`compile/this-subclass-instance.js`, `compile/this-cross-realm-instance.js`) carry the feature `legacy-regexp`, which `conformance/test262/features.txt` excludes, so this test is their only check. test262 holds the rest.

Insertion points in shared files. `crates/swell/src/builtins/regexp/mod.rs`: as named, in this file and `object/regexp.rs` only. `crates/swell/src/object/builtin_function.rs`: no hunk (`BuiltinId::RegExp` exists). `crates/swell/tests/fixtures/realm_places.txt`: the one new line. `crates/swell/tests/main.rs`: no line. `crates/swell/src/builtins/regexp/mod.rs` is also the file that holds the accessor helper (line 140) that `story:annexb-object-proto-and-accessors` may move out to `builtins/mod.rs`: the hunks of the two stories are apart (this one at lines 67, 155 and 492 to 505, that one at line 140 and its call site), and the later merge keeps both. No `BuiltinId`, no arm of `run_builtin` and no part is added (the variant is inside `RegExpBuiltin`).

## Documentation text

For `for-coordinator.md`: item 4 of the RegExp paragraph (line 3430) adds that [[Realm]] and [[LegacyFeaturesEnabled]] are kept by this story; `legacy-regexp` stays excluded.

## Requirements

No host requirement. No public name of the host interface changes.

Writes: `crates/swell/src/object/regexp.rs`, `crates/swell/src/builtins/regexp/mod.rs`, `crates/swell/tests/regexp_objects.rs`, `crates/swell/tests/fixtures/realm_places.txt` (regenerated). Order 1; builds at the same time as every other story of order 1.

## Acceptance

`RegExp.prototype.compile` re-initializes a RegExp object in place with the program's bytes charged and credited by the difference, and the 24 cases of `docs/plan/slice-18/story-regexp.cases.txt` pass in every mode with no run that passed in the base run failing.

Commands: `cargo nextest run --locked -p swell --test main -E 'test(/^regexp_objects::/) | test(/^regexp_symbol_methods::/) | test(/^regexp_refusals::/) | test(/^builtins_symbol_values::/)'` passes and `regexp_objects::` counts three tests more than on the base; then `slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-18/run-part.sh docs/plan/slice-18/story-regexp.cases.txt docs/plan/slice-18/guard-builtins.cases.txt` and `sh docs/plan/slice-18/check.sh docs/plan/slice-18/story-regexp.cases.txt .out/test262-base/runs.tsv .out/test262-result/runs.tsv` prints `passed 24 bound 24 B 0 F 24 R 0` and exits 0 (the script counts the 24 cases of the list only, not those of the guard list). Pre-state: with a copy of the base run as the third argument the same command prints `passed 0 bound 0 B 0 F 24 R 24` and twenty-four lines `failing`.

## Out of scope

The statics of `legacy-regexp` (`RegExp.$1`, `RegExp.input`, `RegExp.lastMatch` and the rest) and the `RegExp.prototype.compile` of any other feature; the Annex B pattern grammar of B.1.2 (delivered in slice 5).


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

Delivered on 2026-11-30 by the unit `recompile` (`impl/recompile`, two commits `cf164d0a`
and `de4319e9` on the base `c4a79e4a`), read by one adversary pass and by the
coordinator.

- `RegExp.prototype.compile` is the first property of `PROTOTYPE_PROPERTIES`, as the story
  says.
- `RegExpObject.realm` is an `Option<Handle>` (the engine's handle type, as a builtin
  function and a script function hold their [[Realm]]), where the story names a
  `RealmRef`. It is `None` only in `RegExpObject::for_test`. The record does not trace it:
  `compile` compares it with the current realm's handle and never dereferences it, and a
  handle carries the generation of its slot. A RegExp does not keep its realm alive.
- `crates/swell/src/heap/arena.rs` gains `Arena::set_owned`, outside the story's writes:
  the owned bytes of a slot must change when `compile` replaces the program, and no method
  wrote them.
- The pinned draft's B.2.4.1 has no steps 3 and 4 (the realm and the legacy slot); the
  story orders them from the legacy RegExp features. The two cases of test262 for them
  carry the feature `legacy-regexp` and do not run; the unit's tests are their check.
- The realm gains one place.
- Tests: 39 in the filter `regexp_objects::` (the story counts 3; 16 come from the
  adversary's cases, one is new for the collected realm).
- The part run of the story, on `de4319e9`: `passed 24 bound 24 B 0 F 24 R 0`.
