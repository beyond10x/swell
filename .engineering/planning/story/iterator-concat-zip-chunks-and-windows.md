---
format: aep.planning-md/3
id: story:iterator-concat-zip-chunks-and-windows
kind: story
status: active
title: Iterator.concat, zip, zipKeyed, chunks and windows
summary: The five helpers that are not a one-iterator map, in statics.rs; 203 cases; order 2.
relations:
- decomposes: epic:slice-15-iterator-helpers-and-resources
- depends_on: story:iterator-constructor-helper-objects-and-from
scope:
- confidence: inferred
  path: crates/swell/src/builtins/iterator/statics.rs
- confidence: inferred
  path: crates/swell/tests/builtins_iterator_statics.rs
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:34:54Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:34:54Z", actor: "human:operator", revision: 7, executor: "agent:coordinator"}
---
## Context

Slice 15 brings the Iterator helpers (`epic:slice-15-iterator-helpers-and-resources`). This story brings the five helpers that are not a one-iterator lazy map: `Iterator.concat ( ...items )` (the `iterator-sequencing` feature: each item must be an Object with an `@@iterator` method, opened one at a time, a String is refused), `Iterator.zip ( iterables [ , options ] )` and `Iterator.zipKeyed ( iterables [ , options ] )` (the `joint-iteration` feature: the `mode` option `"shortest"`, `"longest"` or `"strict"`, the `padding` option, GetIteratorFlattenable over each iterable, the result Array or the result object with null prototype of the values, every underlying iterator closed in reverse on an error by IteratorCloseAll, the `TypeError` of a strict zip whose iterators end at different times), and `Iterator.prototype.chunks ( chunkSize )` and `Iterator.prototype.windows ( windowSize [ , options ] )` (the `iterator-chunking` feature: the buffer, the `RangeError` outside 1 to 2^32 − 1, the `undersized` option `"only-full"` or `"allow-partial"` of `windows`). Each makes an Iterator Helper object of the seam of `story:iterator-constructor-helper-objects-and-from`, in the file `crates/swell/src/builtins/iterator/statics.rs` that story laid empty, and writes no other engine file.

Measured by the decomposition (the coordinator's figures) on `ce8b09cb` with the full run of that commit (`test262-slice 15 1094 2170 0 0 1094 87 1007 0`): `Iterator` does not exist, so every case fails but five. The list of this story, `docs/plan/slice-15/story-iterator-concat-zip-chunks-and-windows.cases.txt`, holds the 203 cases of the key `statics` of `docs/plan/slice-15/scan.tsv` (406 runs), 198 of the cases failing (396 runs): 300 runs fail on "Iterator is not defined", 38 on "the value is not a function", the rest on an expected error (`TypeError`, `RangeError` or another kind) that is a `ReferenceError` or a `TypeError`. By directory: `built-ins/Iterator/zipKeyed` 44, `built-ins/Iterator/prototype/windows` 42, `built-ins/Iterator/prototype/chunks` 40, `built-ins/Iterator/concat` 39, `built-ins/Iterator/zip` 38. The five that pass today are argument-type cases of `chunks` and `windows` (`chunkSize-no-coercion.js`, `chunkSize-not-a-number.js`, `windowSize-no-coercion.js`, `windowSize-not-a-number.js`, `undersized-invalid.js`), whose expected `TypeError` the missing method gives.

Line numbers are not quoted: every anchor is found by its name.

## Domain relations

- Zip helper → its underlying iterator records and its padding list: one to many (N records, N paddings in `longest` mode), owned by the helper's state (`StaticsState`), kept alive by `trace`, each record dropped as its iterator finishes and all of them when the helper completes — inferable (inferred from `crates/swell/src/builtins/async_iteration.rs`, `AsyncFromSyncIterator`, and the multi-value state of `crates/swell/src/object/async_builtin.rs`, `FromAsync`; no ess/1 document declares it).
- Chunks or windows helper → its buffer: one to one, owned, charged to the memory budget as it grows, emptied at each yield (`chunks`) or advanced by one value (`windows`) — inferable (inferred from ECMA-262's [[Buffer]] List in the pinned draft and from `crates/swell/src/builtins/set/methods.rs`, which charges the table it builds; no ess/1 document declares it).
- Concat helper → its list of iterables and its current inner iterator: one to many and one to zero or one, owned, the inner closed when the helper is closed — inferable (inferred from the same pinned draft and from the `flatMap` form of `story:iterator-lazy-helpers`; no ess/1 document declares it).

## Change

Failing tests first: the tests below are written before the code and fail on the base (the methods are not defined).

- `crates/swell/src/builtins/iterator/statics.rs` (the file of the seam): `StaticsBuiltin` gets the variants `Concat`, `Zip`, `ZipKeyed`, `Chunks`, `Windows`; `StaticsState` gets one variant per helper (`Concat { items, index, inner }`, `Zip { iterators, padding, mode, open }`, `ZipKeyed { keys, iterators, padding, mode, open }`, `Chunks { iterated, size, buffer }`, `Windows { iterated, size, buffer, undersized }`); `STATICS` (the methods of `%Iterator%`) gets `concat` (`length` 0), `zip` (1) and `zipKeyed` (1) and `METHODS` (the methods of `%Iterator.prototype%`) gets `chunks` (1) and `windows` (1); `run_statics_builtin` (declared by the seam with its signature; this story writes its body and its `step`, `close` and `trace`) makes the helper through `Agent::make_iterator_helper(HelperKind::Statics(state))` with the validation in the order of the clause (the options reading, `mode`, `padding`, GetIteratorFlattenable with `reject-primitives`, the keys of `zipKeyed` from OwnPropertyKeys filtered by [[Enumerable]], closing every iterator already opened when a later step throws); `step` runs the closure to its next Yield or its end; `close` is IteratorCloseAll in reverse order for the zips and the clause's IteratorClose for the others; `trace` marks every value of the state. Every loop charges one step before each round, and `zip` charges one step per underlying iterator per round. The buffers and lists are `Vec`s reserved through the agent's fallible reservation and charged to the memory budget per element before they grow: `chunks(4294967295)` over an endless iterator ends in the memory budget, not in an allocation failure. The result of a `zip` round is an Array (or, for `zipKeyed`, an ordinary object with a null prototype) made with CreateDataPropertyOrThrow in the engine's building paths.
- The other files of the seam (`iterator/mod.rs`, `helper.rs`, the object kind) are not written: the seam of `story:iterator-constructor-helper-objects-and-from` declares the run function, `step`, `close`, `trace` and the constructor of the helper with their signatures, and if a case still needs a change there the unit reports it with the case and makes the smallest change.
- One case that was on this list is on none: `built-ins/Iterator/concat/result-is-iterator-helper.js` calls `Iterator.prototype.map` on the result of `concat`, so it passes only with `story:iterator-lazy-helpers` too; it is a line of `docs/plan/slice-15/close-later.tsv` that `story:slice-15-conformance-close` checks once both have landed.
- The walk of the realm: `slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected` writes `crates/swell/tests/fixtures/realm_places.txt` again with the 5 places of this story, and `the_partition_of_the_file_agrees_with_an_fnv_computed_apart` in `crates/swell/tests/builtins_symbol_values.rs` gets the part sizes the run prints (`AGENTS.md`, the walk of the realm).
- Tests, in `crates/swell/tests/builtins_iterator_statics.rs` (new, a module of `main.rs`), each in both collection modes: `a_chunk_buffer_is_charged_to_the_memory_budget` (`chunks(4294967295)` and `windows(4294967295)` over an endless iterator end in `MemoryBudget` and the agent is usable for the next entry); `zip_charges_a_step_per_iterator_and_closes_all_in_reverse_on_an_error` (a zip of 200 iterables, the 150th throwing from `next`: the steps of the entry are within a stated bound, and a global log reads the `return` calls of the 149 opened iterators in reverse order); `a_termination_in_a_zip_round_runs_no_return` (the budget stop inside the third iterator's `next` leaves every `return` counter at 0, the rule of HOST-280). That is 3 tests, none on the base. The behaviour of the clauses is held by test262.
- Bounds. Steps: one before each underlying call, each round and each buffer element; memory: as above; depth: calls go through the agent's call path; termination: a termination runs no `return` (HOST-280, held by `story:iterator-lazy-helpers`; the third test checks it for these helpers).

## Requirements

No host requirement closed here (HOST-280 is `story:iterator-lazy-helpers`'s). No public name of the host interface changes.

Writes: `crates/swell/src/builtins/iterator/statics.rs`, `crates/swell/tests/builtins_iterator_statics.rs` (new), `crates/swell/tests/main.rs` (one line, by `sh taskfiles/test-main.sh write`), `crates/swell/tests/builtins_symbol_values.rs` (the part sizes), `crates/swell/tests/fixtures/realm_places.txt` (written by `task realm-places-expected`). Order 2, built at the same time as `story:iterator-lazy-helpers`, `story:iterator-consumers`, `story:disposable-stack`, `story:async-disposable-stack` and `story:using-declarations-run`. It shares with the two other Iterator stories and the two stack stories the files `realm_places.txt`, the part sizes of `builtins_symbol_values.rs` and `tests/main.rs` (all three are written again by their tasks after a merge, and a conflict in them is resolved by taking either side and running the task); it shares no source file with any story of its order: `iterator/statics.rs` is its own. Depends on `story:iterator-constructor-helper-objects-and-from`. Not written: `crates/swell/src/builtins/iterator/mod.rs`, `helper.rs`, `lazy.rs`, `consumers.rs`, `crates/swell/src/object/`, `crates/swell/src/realm/`, `crates/swell/src/ops/`, `crates/syntax/`, `crates/compiler/`, `conformance/`, `docs/design/`, `CHANGELOG.md`, `AGENTS.md`, `README.md`. A unit that meets a file outside this line that its change cannot compile or pass without makes the smallest change there and reports it.

## Acceptance

The tests named in Change pass in both collection modes, run by the binaries of this change and not as a whole step: `cargo nextest run --locked -p swell --test main -E 'test(/^builtins_iterator_statics::/) | test(/^builtins_iterator_ground::/) | test(/^builtins_symbol_values::/) | test(/^budgets::/) | test(/^collect::/)'` and the same with `--features collect-every-safe-point` (3 tests under `builtins_iterator_statics::`, none on the base: the file is new); `cargo nextest run --locked -p swell --lib` and the same with `--features collect-every-safe-point`; each exits 0. `slot task clippy` and `slot task forbid-unsafe-check` exit 0; `slot --timeout 30m task test-realm-sizes` and `slot --timeout 30m task test-stack-profiles` exit 0; `sh taskfiles/test-main.sh check` exits 0. `grep -c '^global\.Iterator\.\(concat\|zip\|zipKeyed\|prototype\.chunks\|prototype\.windows\)$' crates/swell/tests/fixtures/realm_places.txt` prints `5` (`0` on the base). The report gives each new test's CPU seconds in both modes.

test262, with the list as committed (203 cases, 406 runs, 198 cases failing on the base) and the guard `docs/plan/slice-15/guard-builtins.cases.txt` (503 cases): `slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-15/run-part.sh docs/plan/slice-15/story-iterator-concat-zip-chunks-and-windows.cases.txt docs/plan/slice-15/guard-builtins.cases.txt`, with the base run the coordinator made on the join copied to `.out/test262-base/runs.tsv`, then `sh docs/plan/slice-15/check.sh docs/plan/slice-15/story-iterator-concat-zip-chunks-and-windows.cases.txt .out/test262-base/runs.tsv .out/test262-result/runs.tsv` exits 0, prints no line `failing`, `regressed` or `missing` and ends in `passed 706` (706 = 503 + 203; the bound it prints is at most 706; over the decomposition's own base run restricted to the same part it exits 1, prints 396 lines `failing` and `passed 508 bound 508 B 508 F 198 R 198`); `awk -F'\t' '$6 ~ /Iterator is not defined/' .out/test262-result/runs.tsv | wc -l` prints `0` (300 over the base run, restricted to the part). The part is about 2 percent of the 85,556 runs of the base run file; the unit names the part run's wall seconds in its report, and a part that does not end in its job is split by halves of its list. On the join, the coordinator's full run passes the same check over the whole run.

## Out of scope

The lazy helpers and the consumers (`story:iterator-lazy-helpers`, `story:iterator-consumers`); the constructor, `Iterator.from` and the generic helper object (`story:iterator-constructor-helper-objects-and-from`); `Iterator.prototype.join` (excluded as stage 3 until the pinned draft has it).


## Rules every story carries

- Time ("Tests stay fast", the `AGENTS.md` of the folder that holds the repository, and `AGENTS.md`, "Commands and the gate"): a test is terminated at 60 s and counts as failed, and the gate fails when the wall time of its test steps passes 120 s. A test stays under 1.5 CPU seconds alone in the default mode and under 2 with a collection at every safe point, measured as `AGENTS.md` says (the test binary run with `--exact <name> --test-threads 1` in a pool job, user plus system); the unit times each test before it adds it and names each one over 1 CPU second; no loop of a test runs more than 10,000 iterations. A product several tests share is built once inside one test function or is a committed file, never in a `static`; no network request or model call; the unit runs the test binaries of its own change, never the whole gate and never a whole-workspace test run.
- Pool: builds and tests go through the pool (`cargo` is the shim of the pool, anything else that compiles or tests is prefixed `slot`); a pool job ends after 10 minutes unless it names its time (`slot --timeout 30m` or `SLOT_TIMEOUT=30m`, at most 30 minutes); a script that only measures, probes or waits runs without the prefix. One integration-test binary per crate (`crates/swell/tests/main.rs` is generated: a new test file is a module that `sh taskfiles/test-main.sh write` lists, and a unit that meets a conflict in `main.rs` takes either side and writes it again).
- Code: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing; a builtin's module and comments cite its clause; every loop the story adds is charged a step before each round and every allocation to the memory budget. No Python in any tool, test, script or command that stays in the repository (intermediate probes in the scratch directory only). Intermediate files go to the scratch directory, never `/tmp`.
- Case lists: the lists of `docs/plan/slice-15/` are the decomposition's; a unit reads them and does not change them. A case that the unit finds to need another story is reported with its first failing line, and the coordinator moves it by a commit that names the reason.
- Counting: `check.sh` prints `passed P bound B+F-R` over everything in the part run, the story's list and the guard's list together; an acceptance line `passed N bound N B x F y R 0` states those whole-run numbers, and a story that states numbers of its list alone changes the script and says so. Figures over the decomposition's base run (`ce8b09cb`, the line `test262-slice 15 1094 2170 0 0 1094 87 1007 0`) are the coordinator's measurements: the unit recounts on its own base before it quotes one.
- Shared lists (the `BuiltinId` enum, the `run_builtin` dispatch line and its fault lists, `realm/intrinsics.rs`, `realm/global_object.rs`, `ObjectKind` and `KindTag`, `holds_indices_in_its_list` in `object/array.rs`): an addition goes after the last entry of its group on the base, each such file is in the story's writes, a clash keeps both sides, and the generated fixtures (`realm_places.txt`, the sizes line of `builtins_symbol_values.rs`, `main.rs`) are regenerated at a merge, never chosen by text. A part of `run_builtin` holds at most nine groups: an arm joins another as an or-pattern, else the part with the fewest groups takes it, else a part is added and the report says so.

## As delivered

Delivered on 2026-11-30 by the unit `iterzip` (`impl/iterzip`: `1f138825`, the correction
`33005a8d` and the wave branch taken in `f27d3095`, on the base `2c23fbee`), read by one
adversary pass and by the coordinator.

- The story says `windows` takes an options object; the pinned draft and test262 give
  `windows(windowSize [, undersized])` with a String `"only-full"` or `"allow-partial"`.
  Built to the draft.
- The story says the closure of `concat` keeps its inner iterator in
  [[UnderlyingIterators]]; the draft's list is empty for `concat`. A `return` on a concat
  that did not start closes nothing.
- A zip closes every iterator still open, not only those stepped in the round: the story's
  test that counted 149 closes counts 199.
- `zip` and `zipKeyed` read `options` as an object or undefined (GetOptionsObject); any
  other value is a TypeError.
- The state of the five helpers is `StaticsState` in the helper's record, traced by the
  collector; each list of it is a `ChargedVec`. `chunks` and `windows` take a size up to
  2^32 - 1 and their buffer grows to that size and no further.
- The termination guard at the top of `close_all` is redundant with `iterator_close` for
  the calls and stays for the step charge of the loop under it.
- `helper.rs`: the `expect(dead_code)` on `make_iterator_helper` is removed.
- Step pins: 0 steps beyond a loop in script for a round of `zip`, `zipKeyed`, `chunks`
  and `windows`, 3 for an empty iterable of `concat`; each pin is a difference of two
  sizes against the same difference of the loop.
- Tests: 15 in `crates/swell/tests/builtins_iterator_statics.rs` (the story's and the
  adversary's cases, adopted in the correction); five draft cases are ignored with a
  collection at every safe point.
- The realm gains 5 places; `%Iterator.prototype%` gains 2 keys.
- The part run of the story: 201 of 203 cases pass; the two `result-is-iterator.js` cases
  of `zip` and `zipKeyed` need `drop` of `story:iterator-lazy-helpers`.
