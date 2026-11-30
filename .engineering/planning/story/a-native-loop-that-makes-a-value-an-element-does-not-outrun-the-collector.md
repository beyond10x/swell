---
format: aep.planning-md/3
id: story:a-native-loop-that-makes-a-value-an-element-does-not-outrun-the-collector
kind: story
status: draft
title: A native loop that makes a value an element does not outrun the collector
summary: A loop of a builtin that makes one value an element and runs no call reaches no safe point; set of an Array of 65,536 Strings into a BigInt64Array ends in the memory budget at 4 MiB above the arrays.
revision: 1
---
## Context

Found by the adversary passes of three stories of slice 13 (wave big-4) on 2026-11-30:
`story:typed-array-sort-and-copies`, `story:typed-array-search-and-join` and
`story:typed-array-set`.

- A collection runs only at a safe point (`Agent::safe_point`), once the bytes allocated
  since the last collection pass the larger of `live_bytes()` and 1 MiB
  (`Heap::collection_due`). An allocation never collects. The safe points are the entry of
  a call and the dispatch loop; a loop of a builtin that runs no call has none.
- A loop of a builtin that makes one value an element is therefore garbage of the whole walk
  until it ends. Measured: `includes`, `indexOf`, `lastIndexOf`, `join`, `sort`, `toSorted`,
  `toReversed` and `with` of a BigInt typed array of 65,536 elements each ended in
  `Terminated(MemoryBudget)` under a memory budget of 4 MiB above the array (512 KiB).
- Those units were corrected at the cause: their loops compare and move bytes and make no
  BigInt.
- What stays, and is the subject of this draft: a loop that has to make a value. Measured:
  `new BigInt64Array(65536).set(Array(65536).fill('7'))` ends in
  `Terminated(MemoryBudget)` under 4 MiB above the arrays (ToBigInt of a String or a Boolean
  makes one BigInt an element in `typed_array_set_element`; the heap had risen by 2.36 MB).
  The same script loop in the interpreter answers, since its dispatch reaches safe points.
- Not measured: the other loops of builtins that make a value an element and run no call
  (`%TypedArray%.from` and `of` over primitives that convert to a BigInt, `Array.prototype.join`
  and `String` conversions of Number elements, `Array.from` of a String, `Object.keys` and its
  kin, `JSON.stringify` of an array of Numbers).

This draft is filed in the backlog. No wave takes it before the planned waves are delivered.

## Change

To be written when the story is planned. Two directions, to be chosen by a design decision
(`docs/design/engine.md`, the collector's section and decision 3 on what a builtin keeps):

- a safe point inside a long loop of a builtin, where everything the loop holds is on the kept
  stack or in the activation (the keeps of the builtins were written "for the day a safe point
  moves"; each loop that gains one needs a test with a collection at every safe point);
- or no value where bytes or bits do: ToBigInt of a primitive into the 64 bits of an element
  without a BigInt on the heap, the text of a Number written into the String being built.

The story starts with a list: every loop of a builtin that allocates each round and reaches
no safe point, found by reading and by a planted counter, each with what it makes.

## Acceptance

To be written when the story is planned. At least: for each loop of the list, a script over
65,536 elements answers under a memory budget of 4 MiB above its operands, or the design
names the loop with the reason it does not; `set` of an Array of 65,536 Strings into a
`BigInt64Array` is among them.
