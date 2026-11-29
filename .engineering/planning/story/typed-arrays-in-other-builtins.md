---
format: aep.planning-md/3
id: story:typed-arrays-in-other-builtins
kind: story
status: draft
title: Typed arrays under the builtins and language paths written before them
summary: 173 cases; order 3; defect fixes in Array.prototype, Object.*, for-of, class paths found by the cases.
relations:
- decomposes: epic:slice-13-binary-data
- depends_on: story:typed-array-ground
- depends_on: story:data-view-ground
scope:
- confidence: inferred
  path: crates/swell/src/builtins/array
- confidence: inferred
  path: crates/swell/src/builtins/object
- confidence: inferred
  path: crates/swell/src/interp
- confidence: inferred
  path: crates/swell/src/object/ordinary.rs
- confidence: inferred
  path: crates/swell/src/ops
revision: 3
---
## Context

A typed array is an object like any other to the rest of the engine, and 173 cases of slice 13 test that: they live in the directories of other builtins and of the language and read a typed array as a receiver, a prototype, a value of `for-of`, a target of `Object.seal` or the base of a class. They need no new builtin; they need the typed array ground to behave under code written before it existed.

Measured by the decomposition on `ce8b09cb`: they fail because no typed array can be made. The list of this story, `docs/plan/slice-13/story-typed-arrays-in-other-builtins.cases.txt`, holds the 173 cases whose parts are the typed array ground, the ArrayBuffer and the DataView ground and no method of the ten method stories: `built-ins/Array/prototype/*` called on a typed array (83: the generic `Array.prototype` methods with a typed array as `this`), `language/statements/for-of` and `language/expressions/class` and `language/statements/class` (55: `for-of` over typed arrays of resizable buffers, `class extends Int8Array` and the other subclass-builtins cases), `built-ins/Object/seal`, `freeze`, `defineProperty` and `defineProperties` (18: the integer-indexed `[[DefineOwnProperty]]` seen through `Object.*`), `built-ins/ArrayIteratorPrototype/next` (10: the Array Iterator over a detached or out-of-bounds typed array), `language/statements/with`, `for-in`, `destructuring`, `Function/prototype` and `Array.from` and `fromAsync`.

Line numbers are those of `ce8b09cb`; every anchor is found by its name.

## Domain relations

- None new.

## Change

Failing tests first: the part run fails on the base; the story adds no test of its own, since test262 holds the language.

- Run the list on the build that `story:typed-array-ground` and `story:data-view-ground` leave. Each case that still fails is a defect in a function that was written before typed arrays: the change is the smallest one in that function, found by the case's message (for example an `Array.prototype` method that reads `length` through an own-property shortcut, a `for-of` fast path that tests for an `Array`, a class construct path that assumes an ordinary prototype, `Object.freeze`'s test of an empty typed array). The function and the file are named in the commit message. No new group, no new `BuiltinId` and no new intrinsic is added here.
- Shared files: this story edits no file that another story of the slice writes (`builtins/typed_array/`, `builtins/data_view/`, `builtins/array_buffer/`, `object/typed_array.rs` and `object/data_view.rs` are the ground stories' and are not touched here; a defect that a case shows in them goes back to the ground story that wrote the function, named in the report). It may edit `builtins/array/`, `builtins/object/`, `ops/`, `interp/` and `object/ordinary.rs`, which no story of slice 13 writes (the other slices of the wave may; the join resolves those as it resolves every shared file).
- Steps and memory: a fix that adds a loop charges a step per iteration, and one that adds an allocation charges it before it is made.
- Standing rules, as in every story of the slice: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing, `core::` and `alloc::` paths; each changed builtin's comment cites its clause; a test at most 60 s, the gate's test steps at most 120 s, a pool job at most 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); no Python in anything committed; a script that only measures runs without `slot`; one integration-test binary per crate; an expensive product is made once, never per test.
- Order and parallel build: order 3, built at the same time as the eleven other stories of order 3; its files are disjoint from theirs, as above. It needs `story:typed-array-ground` and `story:data-view-ground`. `story:slice-13-conformance-close` needs it.

## Requirements

No host requirement. No public name of the host interface changes.

Writes: inferred, the functions the cases show; none of the files of the other stories of the slice. No generated file changes unless a fix adds a function to the realm (then `realm_places.txt` and the sizes of `builtins_symbol_values.rs` are written again, generated).

## Acceptance

The runner passes every run, in every mode, of the 173 cases of the list (`sh docs/plan/slice-13/part.sh .cache/test262/<commit of conformance/test262/PIN> .out/part-other-builtins docs/plan/slice-13/story-typed-arrays-in-other-builtins.cases.txt`, then `sh docs/plan/slice-13/check.sh docs/plan/slice-13/story-typed-arrays-in-other-builtins.cases.txt .out/test262-base/runs.tsv <runs after>` printing `passed P bound B+F-R` with `P` at least the bound and no line `failing`, `regressed` or `missing`), and the same check over each `guard-*.cases.txt` prints no `regressed` (the change touches generic paths, so all four guards are run). One pool job named with `slot --timeout 30m`.

## Out of scope

New builtins and any file of the ground stories or of the method stories; cases that read a method of a method story (`close-joint.cases.txt`); `SharedArrayBuffer`-backed arrays (slice 14); the design text (the coordinator's).
