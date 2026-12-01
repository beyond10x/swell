---
format: aep.planning-md/3
id: story:typed-arrays-in-other-builtins
kind: story
status: active
title: Typed arrays under the builtins and language paths written before them
summary: 176 cases; order 3; defect fixes in Array.prototype, Object.*, for-of, class paths found by the cases.
relations:
- decomposes: epic:slice-13-binary-data
- depends_on: story:typed-array-ground
- depends_on: story:data-view-ground
scope:
- confidence: inferred
  path: crates/swell/src/builtins/array
- confidence: inferred
  path: crates/swell/src/builtins/function.rs
- confidence: inferred
  path: crates/swell/src/builtins/object
- confidence: inferred
  path: crates/swell/src/interp
- confidence: inferred
  path: crates/swell/src/object/ordinary.rs
- confidence: inferred
  path: crates/swell/src/ops
revision: 9
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:39:27Z", actor: "human:operator", revision: 7, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:39:27Z", actor: "human:operator", revision: 8, executor: "agent:coordinator"}
---
## Context

A typed array is an object like any other to the rest of the engine, and 176 cases of slice 13 test that: they live in the directories of other builtins and of the language and read a typed array as a receiver, a prototype, a value of `for-of`, a target of `Object.seal` or the base of a class. They need no new builtin; they need the typed array ground to behave under code written before it existed.

Measured by the decomposition on `ce8b09cb`: they fail because no typed array can be made. The list of this story, `docs/plan/slice-13/story-typed-arrays-in-other-builtins.cases.txt`, holds the 176 cases (350 runs, all failing on the base) whose parts are the typed array ground, the ArrayBuffer and the DataView ground and no method of the ten method stories: `built-ins/Array/prototype/*` called on a typed array (85: the generic `Array.prototype` methods with a typed array as `this`; a call whose receiver is a plain array of the file or of a harness list names no typed array method and is not counted as one), `language/statements/for-of` (23), `language/statements/class` (20) and `language/expressions/class` (13) (`for-of` over typed arrays of resizable buffers, `class extends Int8Array` and the other subclass-builtins cases), `built-ins/Object/seal` (13), `defineProperty` (3), `freeze` (1) and `defineProperties` (1) (the integer-indexed `[[DefineOwnProperty]]` seen through `Object.*`), `built-ins/ArrayIteratorPrototype/next` (10: the Array Iterator over a detached or out-of-bounds typed array), `language/statements/with` (2), `for-in` (1), `destructuring/binding` (1), `built-ins/Function/prototype` (1), `Array.from` (1) and `Array.fromAsync` (1).

Line numbers are those of `ce8b09cb`; every anchor is found by its name.

## Domain relations

- None new.

## Change

Failing tests first: the part run fails on the base; the story adds no test of its own, since test262 holds the language.

- Run the list on the build that `story:typed-array-ground` and `story:data-view-ground` leave. Each case that still fails is a defect in a function that was written before typed arrays: the change is the smallest one in that function, found by the case's message (for example an `Array.prototype` method that reads `length` through an own-property shortcut, a `for-of` fast path that tests for an `Array`, a class construct path that assumes an ordinary prototype, `Object.freeze`'s test of an empty typed array). A fix is a change of one function, and the function and the file are named in the commit message. No new group, no new `BuiltinId` and no new intrinsic is added here. A fix that needs a hunk in `crates/swell/src/interp/dispatch.rs` (a hot file of other slices) is not made: the unit reports the case and the proposed hunk to the coordinator, who places it.
- Shared files: this story edits no file that another story of slice 13 writes. `builtins/typed_array/`, `builtins/data_view/`, `builtins/array_buffer/`, `object/typed_array.rs`, `object/data_view.rs`, `object/array_buffer.rs` and `ops/conversion.rs` are the ground stories' and are not touched here; a defect a case shows in them is reported to the coordinator with a failing script (the `.js` file and its run line), a unit of its own fixes it once on the wave branch, and this unit goes on with its other cases. The files this story may edit are those that hold the generic code: `builtins/array/`, `builtins/object/`, `builtins/function.rs`, `ops/` other than `ops/conversion.rs`, `interp/` other than `interp/dispatch.rs` (see above) and `object/ordinary.rs`. No story of slice 13 writes them, but stories of other slices do, each in the one function it changes: slice 15 (`iterator-constructor-helper-objects-and-from` in `object/ordinary.rs` and `ops/iteration.rs`; `resources-symbols-suppressed-error-and-disposal-core` in `ops/disposal.rs` and `ops/mod.rs`; `using-declarations-run` in `interp/dispatch.rs`, `frame.rs` and `mod.rs`, and its move of `builtins/iterator.rs` to `builtins/iterator/mod.rs` with `git mv`, which meets the ground's edit of the Array Iterator's `next` and which git follows), slice 17 (`tail-calls-replace-the-frame` in `interp/dispatch.rs`, `mod.rs`, `spread.rs` and `tail.rs`), slice 18 (`annexb-function-code-hoisting` and `annexb-for-in-initializer-and-call-targets` in `interp/`; `annexb-html-dda` in `ops/conversion.rs`, `operators.rs` and `testing.rs`; `annexb-object-proto-and-accessors` in `builtins/object/mod.rs`) and slice 19 (`optional-chain-evaluation-defect` in `interp/`). A single-function change merges with theirs; a clash the join resolves as it resolves every shared file.
- Steps and memory: a fix that adds a loop charges a step per iteration, and one that adds an allocation charges it before it is made.
- Standing rules, as in every story of the slice: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing, `core::` and `alloc::` paths; each changed builtin's comment cites its clause; a test at most 60 s, the gate's test steps at most 120 s, a pool job at most 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); no Python in anything committed; a script that only measures runs without `slot`; one integration-test binary per crate; an expensive product is made once, never per test.
- Order and parallel build: order 3, and in practice a lane of its own: it needs the part run of the ground first, and the other stories of order 3 do not wait for it. Its files are disjoint from theirs, as above. It needs `story:typed-array-ground` and `story:data-view-ground`. `story:slice-13-conformance-close` needs it.

## Requirements

No host requirement. No public name of the host interface changes.

Writes: inferred, the functions the cases show, in the files named above (`builtins/array/`, `builtins/object/`, `builtins/function.rs`, `ops/` but `ops/conversion.rs`, `interp/` but `interp/dispatch.rs`, `object/ordinary.rs`); none of the files of the other stories of the slice. No generated file changes unless a fix adds a function to the realm (then `realm_places.txt` and the sizes of `builtins_symbol_values.rs` are written again, generated, and regenerated at every merge).

## Acceptance

The runner passes every run, in every mode, of the 176 cases of the list, with the four guard lists as the part's other cases (8,268 cases that pass on the base and are outside slice 13; the change touches generic paths, so all four guards are in the part). The part: `LC_ALL=C sort -u docs/plan/slice-13/story-typed-arrays-in-other-builtins.cases.txt docs/plan/slice-13/guard-objects.cases.txt docs/plan/slice-13/guard-arrays.cases.txt docs/plan/slice-13/guard-numbers.cases.txt docs/plan/slice-13/guard-realm.cases.txt > .out/part.cases.txt`, `sh docs/plan/slice-13/part.sh .cache/test262/<commit of conformance/test262/PIN> .out/test262-part .out/part.cases.txt`, then, in the background and as one pool job, `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part/runs.tsv > .out/test262-part/lines.txt` (a part that does not end in the job is split by halves of `.out/part.cases.txt`, and the halves' run files are joined by `cat`). Before the change, with `awk -F'\t' 'NR == FNR { w[$1] = 1; next } ($3 in w)' .out/part.cases.txt .out/test262-base/runs.tsv > .out/before.tsv`, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/before.tsv` prints 350 lines `failing` and exits 1. After it, `sh docs/plan/slice-13/check.sh .out/part.cases.txt .out/test262-base/runs.tsv .out/test262-part/runs.tsv` prints `passed 8444 bound 8444 B 8268 F 176 R 0` and no line `failing`, `regressed` or `missing`, and exits 0.

## Out of scope

New builtins and any file of the ground stories or of the method stories; cases that read a method of a method story (`close-joint.cases.txt`); `SharedArrayBuffer`-backed arrays (slice 14); the design text (the coordinator's).

## As delivered

Delivered on 2026-11-30 by the unit `taother` with no change of a file, read by the
coordinator.

- The story's change (a fix in a generic function per failing case) is empty: all 176
  cases of the list pass on the typed array ground (`story:typed-array-ground`) with no
  edit. No file of the tree changed; there is no commit and no branch to merge.
- The story expects 176 cases failing before; 7 of them (the `ArrayBuffer` cases) passed
  on the base run already, so the part run reads `passed 8444 bound 8444 B 8275 F 169 R
  0`.
- `built-ins/Object/seal/seal-dataview.js` passed before `story:data-view-ground` merged.
- On the full run of the join after the last unit of the slice the 176 cases pass in
  their 350 runs.
- No new test, no new place of the realm, no adversary pass.
