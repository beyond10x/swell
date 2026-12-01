---
format: aep.planning-md/3
id: review-result:typedground-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit typedground after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:typed-array-ground
revision: 1
---
Coordinator's read of the unit `typedground` (`story:typed-array-ground`, wave big-4,
slice 13) after one adversary pass and one correction, 2026-11-30. Verdict: ready to merge
into the wave branch, first of the units of slice 13.

What the unit is. The typed array ground: the `%TypedArray%` intrinsic, the twelve
constructors and their prototypes, the integer-indexed internal methods, the witness of a
buffer's state, the helpers the method stories call (`create.rs`) and the stubs of the
method groups. Twelve units of slice 13 were cut on the unit's first head (`03990720`,
merged into the branch `base/typed` as `faebee43`). Commits after it: `45159d5e` (the
pass's files), `4726ec09` and `99651732` (merges of `base/typed` and of the wave branch),
`d8ee2ff1` (the correction), `79947dba` (the wave branch at `097447dd` taken) and
`06be606a` (one test's setup after that merge).

Pass 1 (on `03990720`): 16 cases, none red; 52 mutants, 18 of them passed the unit's
tests (17 failed a case of the pass, 1 is equivalent). Its notes beyond the mutants:

- the two element helpers of `create.rs` carried an unconditional `expect(dead_code)`;
- HOST-232: with a budget just under the need the buffer fits and the record does not,
  and the run ends in `Terminated(MemoryBudget)`; the text named the byte length only;
- the own keys of a typed array of 2^32 elements or more would have been a short list
  (`u32::try_from(length).unwrap_or(u32::MAX)`);
- older than the unit: the iterable form needs about 390 bytes of heap an element until
  the next collection, as `Array.from` and `new Set` do.

Found beside the pass, by the units built on the ground:

- `typed_array_set_element` made one BigInt record for each String or Boolean element
  written into a `BigInt64Array` or a `BigUint64Array`; a loop of a builtin reaches no
  safe point, so 65,536 such elements ended in the memory budget at 4 MiB above the
  arrays (the pass on the unit of `set`);
- `super_property::the_home_object_is_traced_and_its_cycle_freed` was red on the unit's
  head with a collection at every safe point.

Correction (`d8ee2ff1`), read in the diff of the four source files.

- The pass's 16 cases are the unit's tests, with a count for each mode. Each of the 17
  mutants fails a named test: 12 in the default mode, the five handle mutants with a
  collection at every safe point.
- `to_bigint_value` (`builtins/bigint.rs`) answers the record of a BigInt the script
  holds, or an owned value for a Boolean and a String; `set_bigint_value_in_buffer`
  (`typed_array/create.rs`) writes the owned value; `typed_array_set_element` uses both.
  `to_bigint` is unchanged. Five tests of 65,536 elements under 4 MiB of room hold it;
  the mutant that converts through a record again fails two of them.
- HOST-232 has both sides in its text and in its test: a byte length over the room is a
  `RangeError` with the agent alive; a byte length that fits while the engine's record
  does not ends in `Terminated(MemoryBudget)`. The room is read from the same agent.
- The own keys of a typed array of 2^32 elements or more end in
  `Terminated(EngineFault)` before anything is charged. The doc comment says that no
  limit of the engine keeps a length under 2^32.
- The home object test declares its globals before the base reading. Its two mutants
  (the home object not traced; a root kept) each fail a named assertion.
- At the merge of the wave branch two files clashed. `regexp_objects.rs`: the wave's
  probe form stays, and `var i = 0` joins the shared setup of one test, since the loop's
  `var i` grew the global object's table after the base reading. `collect-mode.yml`: the
  count is regenerated, 668.

Results the unit reports on `06be606a`: `--test main` in the default mode 2,819 passed;
the gate's collect step 668 passed, 0 failed; the unit's filter 123 passed in each mode;
the library tests of `typed_array` and `array_buffer` 18 passed; clippy, `cargo fmt`,
`test-main.sh check` and `gate-selftest-check` exit 0. CPU seconds of each test alone: at
most 0.54 in the default mode, at most 1.54 with a collection at every safe point (three
tests over 1 s; the bound is 2), at most 1.28 at the full counts. The part run reads
`passed 8991 bound 8991 B 8268 F 725 R 2`: the two cases left
(`TypedArrayConstructors/internals/HasProperty/inherited-property.js` and its BigInt
twin) read `subarray`, which another story of the slice provides.

Not done by the unit, and open.

- The 17 mutants ran before the last merge of the wave branch and were not planted
  again on `06be606a`; that merge changed two test files and no source file of the unit.
- `task test-realm-sizes` was not run after the correction (no place changed). The unit
  adds 22 places; the lane is run once after the units of the slice are merged.
- A typed array of 2^32 elements or more reaches an engine fault through its own keys on
  a host whose memory budget admits a buffer of 4 GiB. An index key is 32 bits wide in
  the engine; the limit is named in the story's section on what was delivered.
- The owned value `to_bigint_value` answers for a String is not charged to the memory
  budget between the conversion and the write of its low 64 bits; nothing allocates in
  between, and the String it was read from is charged.
- A sub-agent ran one version call of an interpreter the repository does not allow; it
  wrote no file with it.

Read by the coordinator: the reports, the pass, the diff of `builtins/bigint.rs`,
`typed_array/create.rs`, `object/typed_array.rs` and `ops/testing.rs` of the correction,
the last commit. Not run by the coordinator: the gate and the full run; the wave check
follows the merges of the slice.
