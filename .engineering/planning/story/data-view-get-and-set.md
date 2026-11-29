---
format: aep.planning-md/3
id: story:data-view-get-and-set
kind: story
status: draft
title: DataView get and set methods for the eleven element types
summary: 448 cases; order 3; the 22 get and set methods through the element codecs.
relations:
- decomposes: epic:slice-13-binary-data
- depends_on: story:data-view-ground
- depends_on: story:typed-array-ground
- depends_on: story:float16-and-element-codecs
scope:
- confidence: cited
  path: crates/swell/src/builtins/data_view/get_set.rs
revision: 4
---
## Context

The twenty-two get and set methods of `%DataView.prototype%` (ECMA-262 25.3.4: `getInt8`, `getUint8`, `getInt16`, `getUint16`, `getInt32`, `getUint32`, `getFloat16`, `getFloat32`, `getFloat64`, `getBigInt64`, `getBigUint64` and the eleven `set` methods), all through GetViewValue and SetViewValue (`#sec-getviewvalue`, `#sec-setviewvalue`): ToIndex of the request index, ToBoolean of `littleEndian`, ToNumber or ToBigInt of the value, then the detached check and the out-of-bounds check in the order the clauses give, then the bytes through the codecs of `story:float16-and-element-codecs`.

Measured by the decomposition on `ce8b09cb`: none of the methods exists. The list of this story, `docs/plan/slice-13/story-data-view-get-and-set.cases.txt`, holds the 448 cases whose parts are the DataView ground and the get and set methods, with the cases that also make a typed array (a buffer shared with a view, `Uint8Array` writes read back by `getUint8`): `built-ins/DataView/prototype/get*/` and `set*/` (the argument order, `ToIndex` before the detached check, `return-values`, `toindex-byteoffset`, `resizable-buffer`, `detached-buffer-after-toindex-byteoffset`, `negative-byteoffset-throws`, `index-is-out-of-range`, `set-values-return-undefined`, `to-boolean-littleendian`). Of the 448, 43 read a typed array too (`docs/plan/slice-13/scan.tsv`, parts with `ta`; 18 of them are cases of the DataView ground that make a typed array); this story depends on `story:typed-array-ground` for them.

Line numbers are those of `ce8b09cb`; every anchor is found by its name.

## Domain relations

- None new: it reads the DataView and ArrayBuffer records of `story:data-view-ground` and `story:array-buffer`.

## Change

Failing tests first: the part run fails on the base (no method); the story adds no test of its own (the clauses and the order of the checks are held by the 448 cases; the loops are one element wide).

- `crates/swell/src/builtins/data_view/get_set.rs` (the stub of `story:data-view-ground` is filled, the file this story owns whole): `GetSetBuiltin { Get(ElementType), Set(ElementType) }` (the stub's empty enum becomes this one and loses its `expect(dead_code)`), `Agent::run_get_set_builtin`, `Agent::get_view_value(view, request_index, little_endian, ElementType)` and `Agent::set_view_value(view, request_index, value, little_endian, ElementType)`, and `install(agent, prototype)` defining the twenty-two functions, each with the name and length `#sec-properties-of-the-dataview-prototype-object` gives (`get*` length 1, `set*` length 2), in the order of the clause. Decision carried here: the order of the checks follows the clause (ToIndex, then ToBoolean, then the value conversion, then `IsViewOutOfBounds`, then the range), because the cases that detach or resize the buffer from a `valueOf` observe it.
- A typed array method story does not need this one and this one does not need theirs: the shared bytes are `read_bytes` and `write_bytes` of `story:array-buffer`. No file shared with another story of the slice is written: `builtins/data_view/mod.rs` already forwards `GetSet` and calls `get_set::install`.
- The walk of the realm: `slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected` writes `realm_places.txt` again with the twenty-two places (after the three accessors of `story:data-view-ground`, in the order of `install`), and the two sizes of the partition test in `builtins_symbol_values.rs` are written again for the unit's own tree; both are generated, the coordinator regenerates them on the join, and a conflict in them takes either side. `crates/swell/tests/main.rs` is not in this story's writes (it adds no test module).
- Steps: each method charges one step. Memory: nothing is allocated but the BigInt a `getBigInt64` returns (`Agent::new_bigint`, charged as it is).
- Standing rules, as in every story of the slice: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing in byte access, `core::` and `alloc::` paths; each builtin's module and comments cite its clause; a test at most 60 s, the gate's test steps at most 120 s, a pool job at most 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); no Python in anything committed; a script that only measures runs without `slot`; one integration-test binary per crate; an expensive product is made once, never per test.
- Order and parallel build: order 3, built at the same time as the eleven other stories of order 3; it writes `get_set.rs` and the generated files only. It needs `story:data-view-ground`, `story:typed-array-ground` and `story:float16-and-element-codecs`.

## Requirements

No host requirement. No public name of the host interface changes.

Writes: `crates/swell/src/builtins/data_view/get_set.rs`, `crates/swell/tests/fixtures/realm_places.txt` and `crates/swell/tests/builtins_symbol_values.rs` (generated numbers).

## Acceptance

The runner passes every run, in every mode, of the 448 cases of the list (`sh docs/plan/slice-13/part.sh .cache/test262/<commit of conformance/test262/PIN> .out/part-data-view-get-and-set docs/plan/slice-13/story-data-view-get-and-set.cases.txt`, then `sh docs/plan/slice-13/check.sh docs/plan/slice-13/story-data-view-get-and-set.cases.txt .out/test262-base/runs.tsv <runs after>` printing `passed P bound B+F-R` with `P` at least the bound and no line `failing`, `regressed` or `missing`), the same check over `guard-numbers.cases.txt` prints no `regressed`, and `the_realm_places_file_equals_the_walk` passes. The part is run in pool jobs named `slot --timeout 30m`, split by directory (`get*` and `set*`) if one job would pass 10 minutes.

## Out of scope

The constructor and the three accessors (`story:data-view-ground`); typed arrays (their stories); `Atomics` (slice 14); the design text (the coordinator's).
