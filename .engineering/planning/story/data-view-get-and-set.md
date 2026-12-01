---
format: aep.planning-md/3
id: story:data-view-get-and-set
kind: story
status: active
title: DataView get and set methods for the eleven element types
summary: 458 cases; order 3; the 22 get and set methods over the byte pair of the typed array ground.
relations:
- decomposes: epic:slice-13-binary-data
- depends_on: story:data-view-ground
- depends_on: story:typed-array-ground
- depends_on: story:float16-and-element-codecs
scope:
- confidence: cited
  path: crates/swell/src/builtins/data_view/get_set.rs
revision: 9
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:39:18Z", actor: "human:operator", revision: 7, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:39:18Z", actor: "human:operator", revision: 8, executor: "agent:coordinator"}
---
## Context

The twenty-two get and set methods of `%DataView.prototype%` (ECMA-262 25.3.4: `getInt8`, `getUint8`, `getInt16`, `getUint16`, `getInt32`, `getUint32`, `getFloat16`, `getFloat32`, `getFloat64`, `getBigInt64`, `getBigUint64` and the eleven `set` methods), all through GetViewValue and SetViewValue (`#sec-getviewvalue`, `#sec-setviewvalue`): ToIndex of the request index, ToBoolean of `littleEndian`, ToNumber or ToBigInt of the value, then the detached check and the out-of-bounds check in the order the clauses give, then the bytes through `get_value_from_buffer` and `set_value_in_buffer` of `story:typed-array-ground` (built on the codecs of `story:float16-and-element-codecs`).

Measured by the decomposition on `ce8b09cb`: none of the methods exists. The list of this story, `docs/plan/slice-13/story-data-view-get-and-set.cases.txt`, holds the 458 cases (916 runs, all failing on the base) whose parts are the DataView ground and the get and set methods, with the cases that also make a typed array (a buffer shared with a view, `Uint8Array` writes read back by `getUint8`): 443 of `built-ins/DataView/` (`prototype/get*/` and `set*/`: the argument order, `ToIndex` before the detached check, `return-values`, `toindex-byteoffset`, `resizable-buffer`, `detached-buffer-after-toindex-byteoffset`, `negative-byteoffset-throws`, `index-is-out-of-range`, `set-values-return-undefined`, `to-boolean-littleendian`, and the files of the directory that call a method) and 15 cases of `built-ins/ArrayBuffer/`, `built-ins/TypedArray/prototype/` that give an accessor a DataView receiver or a typed array receiver (`this-has-no-arraybufferdata-internal`, `this-has-no-typedarrayname-internal`, `this-is-not-typedarray-instance`): they read a DataView and a typed array together, and this is the first story of the slice that holds both grounds. Of the 458, 44 read a typed array too (`docs/plan/slice-13/scan.tsv`, parts with `ta`); this story depends on `story:typed-array-ground` for them and for the byte pair.

Line numbers are those of `ce8b09cb`; every anchor is found by its name.

## Domain relations

- None new: it reads the DataView and ArrayBuffer records of `story:data-view-ground` and `story:array-buffer`.

## Change

Failing tests first: the part run fails on the base (no method); the story adds no test of its own (the clauses and the order of the checks are held by the 458 cases; each method touches at most 8 bytes, so no loop needs a budget).

- `crates/swell/src/builtins/data_view/get_set.rs` (the stub of `story:data-view-ground` is filled, the file this story owns whole): `GetSetBuiltin { Get(ElementType), Set(ElementType) }` (the stub's empty enum becomes this one and loses its `expect(dead_code)`), `Agent::run_get_set_builtin`, the free functions `get_view_value` and `set_view_value` of the file (each takes `&mut Agent<H>` first, with the view, the request index, the value for `set`, `little_endian` and the `ElementType`; a helper outside the contract is a free `fn`, never a method of `Agent`), and `install(agent, prototype)` defining the twenty-two functions, each with the name and length `#sec-properties-of-the-dataview-prototype-object` gives (`get*` length 1, `set*` length 2), in the order of the clause. The bytes are read and written by the one pair `get_value_from_buffer` and `set_value_in_buffer` of `builtins/typed_array/create.rs` with the byte order the call names; no other byte decoding is written. Decision carried here: the order of the checks follows the clause (ToIndex, then ToBoolean, then the value conversion, then `IsViewOutOfBounds`, then the range), because the cases that detach or resize the buffer from a `valueOf` observe it.
- Shared files: none but the generated ones. `builtins/data_view/mod.rs` already forwards `GetSet` and calls `get_set::install`, and is not edited; `create.rs` and `object/array_buffer.rs` are read and not changed. A defect found in `create.rs`, `object/data_view.rs`, `object/typed_array.rs` or `object/array_buffer.rs` is not fixed here: the unit reports it to the coordinator with a failing script (the `.js` file and its run line), a unit of its own fixes it once on the wave branch, and this unit goes on with its other cases.
- The walk of the realm and the generated files: `realm_places.txt`, the sizes line of `builtins_symbol_values.rs` and `crates/swell/tests/main.rs` are generated and are written again at every merge of the wave (`slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected`, then the test `the_partition_of_the_file_agrees_with_an_fnv_computed_apart` and the sizes it prints, and `sh taskfiles/test-main.sh write`); a clash in them is never settled by a text pick. This story writes `realm_places.txt` and the sizes again for its own tree, with the twenty-two places (after the three accessors of `story:data-view-ground`, in the order of `install`). `crates/swell/tests/main.rs` is not in this story's writes (it adds no test module).
- Steps: each method charges one step. Memory: nothing is allocated but the BigInt a `getBigInt64` or `getBigUint64` returns (`Agent::new_bigint`, charged as it is).
- Standing rules, as in every story of the slice: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing in byte access, `core::` and `alloc::` paths; each builtin's module and comments cite its clause; a test at most 60 s, the gate's test steps at most 120 s, a pool job at most 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); no Python in anything committed; a script that only measures runs without `slot`; one integration-test binary per crate; an expensive product is made once, never per test.
- Order and parallel build: order 3, built at the same time as the ten other stories of order 3; it writes `get_set.rs` and the generated files only. It needs `story:data-view-ground`, `story:typed-array-ground` and `story:float16-and-element-codecs`. `story:slice-13-conformance-close` needs it.

## Requirements

No host requirement. No public name of the host interface changes.

Writes: `crates/swell/src/builtins/data_view/get_set.rs`, and the generated `crates/swell/tests/fixtures/realm_places.txt` and `crates/swell/tests/builtins_symbol_values.rs` (generated numbers).

## Acceptance

`the_realm_places_file_equals_the_walk` passes and `slot task clippy` exits 0.

The runner passes every run, in every mode, of the 458 cases of the list, with `guard-numbers.cases.txt` as the part's other cases (739 cases that pass on the base and are outside slice 13). The part: `LC_ALL=C sort -u docs/plan/slice-13/story-data-view-get-and-set.cases.txt docs/plan/slice-13/guard-numbers.cases.txt > .out/part.cases.txt`, `sh docs/plan/slice-13/part.sh .cache/test262/<commit of conformance/test262/PIN> .out/test262-part .out/part.cases.txt`, then, in the background and as one pool job, `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part/runs.tsv > .out/test262-part/lines.txt` (a part that does not end in the job is split by halves of `.out/part.cases.txt`, and the halves' run files are joined by `cat`). Before the change, with `awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w)' .out/part.cases.txt .out/test262-base/runs.tsv > .out/before.tsv`, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/before.tsv` prints 916 lines `failing` and exits 1. After it, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/test262-part/runs.tsv` prints `passed 1197 bound 1197 B 739 F 458 R 0` and no line `failing`, `regressed` or `missing`, and exits 0.

## Out of scope

The constructor and the three accessors (`story:data-view-ground`); typed arrays (their stories); `Atomics` (slice 14); the design text (the coordinator's).

## As delivered

Delivered on 2026-11-30 by the unit `dvgetset` (`impl/dvgetset`: `bc6a3357`, the
correction `87b629ec` and the corrected ground taken in `ff16133f`, on the base `faebee43`),
read by one adversary pass and by the coordinator.

- The story's order "ToIndex, ToBoolean, then the value" holds for `get` only: the pinned
  clause of SetViewValue converts the value before `ToBoolean(isLittleEndian)`. The code
  follows the clause; the difference cannot be seen from script.
- `GetSetBuiltin` has the variants `Get(ElementType)` and `Set(ElementType)`; `METHODS`
  holds the 22 entries in the clause's order. `get_view_value` and `set_view_value` take
  the view and `littleEndian` as values and do RequireInternalSlot and ToBoolean inside.
- A call that succeeds allocates nothing but the BigInt of a BigInt `get`: the method's
  name is built where an error is thrown. The `RangeError` of an index past the end names
  the method.
- Each call charges one step.
- The story adds no test. The unit has 14 library tests in `get_set.rs` (two of its own,
  the adversary's twelve adopted in the correction); the collect rule keeps five of them.
- Two orders no test holds, since no script can see them: the bounds of `get` read before
  or after `ToBoolean`; `littleEndian` of a one-byte type.
- The realm gains 22 places.
- The part run of the story: all 458 cases of the list pass.
