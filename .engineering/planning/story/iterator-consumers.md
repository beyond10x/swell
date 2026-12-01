---
format: aep.planning-md/3
id: story:iterator-consumers
kind: story
status: active
title: Iterator.prototype reduce, toArray, forEach, some, every, find and includes
summary: The seven consuming methods in consumers.rs; 224 cases; order 2.
relations:
- decomposes: epic:slice-15-iterator-helpers-and-resources
- depends_on: story:iterator-constructor-helper-objects-and-from
scope:
- confidence: inferred
  path: crates/swell/src/builtins/iterator/consumers.rs
- confidence: inferred
  path: crates/swell/tests/builtins_iterator_consumers.rs
revision: 7
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:34:55Z", actor: "human:operator", revision: 5, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:34:55Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
---
## Context

Slice 15 brings the Iterator helpers (`epic:slice-15-iterator-helpers-and-resources`; the methods of `Iterator.prototype`). This story brings the seven methods that read an iterator to its end or to the first decisive value and make no helper object: `Iterator.prototype.reduce` (`#sec-iteratorprototype.reduce`), `toArray`, `forEach`, `some`, `every`, `find` and `includes` (the last from the `iterator-includes` feature of the pinned draft: `includes ( searchElement [ , skippedElements ] )`, SameValueZero over the values after `skippedElements` skipped ones, with its validation of `skippedElements`). Each has the clause's validation order (a `TypeError` for a this that is not an Object and for a non-callable argument, GetIteratorDirect, `reduce`'s empty-iterator `TypeError` without an initial value, `some`, `every` and `find` closing the underlying iterator on the first decisive value and on an abrupt callback, `forEach` and `toArray` and `reduce` closing it on an abrupt callback only). It lands in the file `crates/swell/src/builtins/iterator/consumers.rs` that `story:iterator-constructor-helper-objects-and-from` laid empty, and writes no other engine file.

Measured by the decomposition (the coordinator's figures) on `ce8b09cb` with the full run of that commit (`test262-slice 15 1094 2170 0 0 1094 87 1007 0`): `Iterator` does not exist, so every case fails but four. The list of this story, `docs/plan/slice-15/story-iterator-consumers.cases.txt`, holds the 224 cases of the key `consumers` of `docs/plan/slice-15/scan.tsv` (448 runs), 220 of the cases failing (440 runs): 280 runs fail on "Iterator is not defined", 106 on "the value is not a function", 54 on an expected `TypeError` that is a `ReferenceError`. By directory: `built-ins/Iterator/prototype/includes` 44, `some` 34, `every` 34, `find` 33, `reduce` 32, `forEach` 28, `toArray` 19. The four that pass today are the `non-callable-predicate.js` cases of `every`, `find`, `forEach` and `some`.

Line numbers are not quoted: every anchor is found by its name.

## Domain relations

- Consumer call → the iterator it reads: one call reads one underlying iterator record, which the call owns for its duration and drops at its end; nothing outlives the call except `toArray`'s result Array — inferable (inferred from `crates/swell/src/ops/iteration.rs`, `IteratorRecord` and its users, such as `crates/swell/src/builtins/set/methods.rs`, which read a record to its end inside one builtin call; no ess/1 document declares it).

## Change

Failing tests first: the tests below are written before the code and fail on the base (the methods are not defined).

- `crates/swell/src/builtins/iterator/consumers.rs` (the file of the seam): `ConsumerBuiltin` gets the variants `Reduce`, `ToArray`, `ForEach`, `Some`, `Every`, `Find`, `Includes` (each with its clause in the comment); `METHODS` gets the seven entries with their `length` (`reduce` 1, `toArray` 0, `forEach` 1, `some` 1, `every` 1, `find` 1, `includes` 1) and their names; `run_consumer_builtin` (declared by the seam of `story:iterator-constructor-helper-objects-and-from` with its signature; this story writes its body, no helper object is made) runs the steps of the clause in its order, each callback call through the agent's call path, each value read by `iterator_step_value` of `ops/iteration.rs`, closing through `iterator_close` with the completion the clause passes. Every loop charges one step before each round. `toArray` builds its Array with CreateDataPropertyOrThrow in the engine's array-building path and charges the memory budget per element before it grows, so an endless iterator ends in the memory budget and not in an allocation failure; `includes` computes `skippedElements` as the draft says (an undefined value is 0, `+Infinity` is a count that ends the walk after the iterator is closed, anything else that is not an integral Number is the error the clause names) and reads each skipped value through the same step charge.
- The walk of the realm: `slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected` writes `crates/swell/tests/fixtures/realm_places.txt` again with the 7 places of this story, and `the_partition_of_the_file_agrees_with_an_fnv_computed_apart` in `crates/swell/tests/builtins_symbol_values.rs` gets the part sizes the run prints (`AGENTS.md`, the walk of the realm).
- Tests, in `crates/swell/tests/builtins_iterator_consumers.rs` (new, a module of `main.rs`), each in both collection modes: `a_consumer_over_an_endless_iterator_ends_in_the_step_budget` (`find`, `some`, `forEach` and `reduce` over `{ next() { return { done: false, value: 0 } } }` with a callback that never decides: each ends in `StepBudget`, in one function with no loop over 10,000 iterations); `to_array_of_an_endless_iterator_ends_in_the_memory_budget` (the run ends in `MemoryBudget` and the agent is usable for the next entry); `includes_with_skipped_elements_reads_and_closes_as_the_draft_says` (`skippedElements` `+Infinity` closes the iterator after exhausting nothing it should not read, counted by a global; the control: the same iterator with `skippedElements` 2 reads two values more). That is 3 tests, none on the base. The behaviour of the clauses is held by test262.
- Bounds. Steps: one before each callback call and each round of a loop; memory: `toArray`'s elements as every array element is charged, nothing else grows; depth: calls go through the agent's call path; termination: a termination out of a callback or of the underlying iterator's `next` propagates at once and runs no `return` (the rule of HOST-280, held by `story:iterator-lazy-helpers`; the consumers follow the same rule and the second test above and the first one check it for their own calls).

## Requirements

No host requirement closed here (HOST-280 is `story:iterator-lazy-helpers`'s). No public name of the host interface changes.

Writes: `crates/swell/src/builtins/iterator/consumers.rs`, `crates/swell/tests/builtins_iterator_consumers.rs` (new), `crates/swell/tests/main.rs` (one line, by `sh taskfiles/test-main.sh write`), `crates/swell/tests/builtins_symbol_values.rs` (the part sizes), `crates/swell/tests/fixtures/realm_places.txt` (written by `task realm-places-expected`). Order 2, built at the same time as `story:iterator-lazy-helpers`, `story:iterator-concat-zip-chunks-and-windows`, `story:disposable-stack`, `story:async-disposable-stack` and `story:using-declarations-run`. It shares with the two other Iterator stories and the two stack stories the files `realm_places.txt`, the part sizes of `builtins_symbol_values.rs` and `tests/main.rs` (all three are written again by their tasks after a merge, and a conflict in them is resolved by taking either side and running the task); it shares no source file with any story of its order: `iterator/consumers.rs` is its own. Depends on `story:iterator-constructor-helper-objects-and-from`. Not written: `crates/swell/src/builtins/iterator/mod.rs`, `helper.rs`, `lazy.rs`, `statics.rs`, `crates/swell/src/object/`, `crates/swell/src/realm/`, `crates/swell/src/ops/`, `crates/syntax/`, `crates/compiler/`, `conformance/`, `docs/design/`, `CHANGELOG.md`, `AGENTS.md`, `README.md`. A unit that meets a file outside this line that its change cannot compile or pass without makes the smallest change there and reports it.

## Acceptance

The tests named in Change pass in both collection modes, run by the binaries of this change and not as a whole step: `cargo nextest run --locked -p swell --test main -E 'test(/^builtins_iterator_consumers::/) | test(/^builtins_iterator_ground::/) | test(/^builtins_symbol_values::/) | test(/^budgets::/) | test(/^collect::/)'` and the same with `--features collect-every-safe-point` (3 tests under `builtins_iterator_consumers::`, none on the base: the file is new); `cargo nextest run --locked -p swell --lib` and the same with `--features collect-every-safe-point`; each exits 0. `slot task clippy` and `slot task forbid-unsafe-check` exit 0; `slot --timeout 30m task test-realm-sizes` and `slot --timeout 30m task test-stack-profiles` exit 0; `sh taskfiles/test-main.sh check` exits 0. `grep -c '^global\.Iterator\.prototype\.\(reduce\|toArray\|forEach\|some\|every\|find\|includes\)$' crates/swell/tests/fixtures/realm_places.txt` prints `7` (`0` on the base). The report gives each new test's CPU seconds in both modes.

test262, with the list as committed (224 cases, 448 runs, 220 cases failing on the base) and the guard `docs/plan/slice-15/guard-builtins.cases.txt` (503 cases): `slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-15/run-part.sh docs/plan/slice-15/story-iterator-consumers.cases.txt docs/plan/slice-15/guard-builtins.cases.txt`, with the base run the coordinator made on the join copied to `.out/test262-base/runs.tsv`, then `sh docs/plan/slice-15/check.sh docs/plan/slice-15/story-iterator-consumers.cases.txt .out/test262-base/runs.tsv .out/test262-result/runs.tsv` exits 0, prints no line `failing`, `regressed` or `missing` and ends in `passed 727` (727 = 503 + 224; the bound it prints is at most 727; over the decomposition's own base run restricted to the same part it exits 1, prints 440 lines `failing` and `passed 507 bound 507 B 507 F 220 R 220`); `awk -F'\t' '$6 ~ /Iterator is not defined/' .out/test262-result/runs.tsv | wc -l` prints `0` (280 over the base run, restricted to the part). The part is about 2 percent of the 85,556 runs of the base run file; the unit names the part run's wall seconds in its report, and a part that does not end in its job is split by halves of its list. On the join, the coordinator's full run passes the same check over the whole run.

## Out of scope

The five lazy helpers (`story:iterator-lazy-helpers`); `Iterator.concat`, `Iterator.zip`, `Iterator.zipKeyed`, `chunks` and `windows` (`story:iterator-concat-zip-chunks-and-windows`); the constructor, `Iterator.from` and the generic helper object (`story:iterator-constructor-helper-objects-and-from`); `Iterator.prototype.join` (excluded as stage 3 until the pinned draft has it).


## Rules every story carries

- Time ("Tests stay fast", the `AGENTS.md` of the folder that holds the repository, and `AGENTS.md`, "Commands and the gate"): a test is terminated at 60 s and counts as failed, and the gate fails when the wall time of its test steps passes 120 s. A test stays under 1.5 CPU seconds alone in the default mode and under 2 with a collection at every safe point, measured as `AGENTS.md` says (the test binary run with `--exact <name> --test-threads 1` in a pool job, user plus system); the unit times each test before it adds it and names each one over 1 CPU second; no loop of a test runs more than 10,000 iterations. A product several tests share is built once inside one test function or is a committed file, never in a `static`; no network request or model call; the unit runs the test binaries of its own change, never the whole gate and never a whole-workspace test run.
- Pool: builds and tests go through the pool (`cargo` is the shim of the pool, anything else that compiles or tests is prefixed `slot`); a pool job ends after 10 minutes unless it names its time (`slot --timeout 30m` or `SLOT_TIMEOUT=30m`, at most 30 minutes); a script that only measures, probes or waits runs without the prefix. One integration-test binary per crate (`crates/swell/tests/main.rs` is generated: a new test file is a module that `sh taskfiles/test-main.sh write` lists, and a unit that meets a conflict in `main.rs` takes either side and writes it again).
- Code: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing; a builtin's module and comments cite its clause; every loop the story adds is charged a step before each round and every allocation to the memory budget. No Python in any tool, test, script or command that stays in the repository (intermediate probes in the scratch directory only). Intermediate files go to the scratch directory, never `/tmp`.
- Case lists: the lists of `docs/plan/slice-15/` are the decomposition's; a unit reads them and does not change them. A case that the unit finds to need another story is reported with its first failing line, and the coordinator moves it by a commit that names the reason.
- Counting: `check.sh` prints `passed P bound B+F-R` over everything in the part run, the story's list and the guard's list together; an acceptance line `passed N bound N B x F y R 0` states those whole-run numbers, and a story that states numbers of its list alone changes the script and says so. Figures over the decomposition's base run (`ce8b09cb`, the line `test262-slice 15 1094 2170 0 0 1094 87 1007 0`) are the coordinator's measurements: the unit recounts on its own base before it quotes one.
- Shared lists (the `BuiltinId` enum, the `run_builtin` dispatch line and its fault lists, `realm/intrinsics.rs`, `realm/global_object.rs`, `ObjectKind` and `KindTag`, `holds_indices_in_its_list` in `object/array.rs`): an addition goes after the last entry of its group on the base, each such file is in the story's writes, a clash keeps both sides, and the generated fixtures (`realm_places.txt`, the sizes line of `builtins_symbol_values.rs`, `main.rs`) are regenerated at a merge, never chosen by text. A part of `run_builtin` holds at most nine groups: an arm joins another as an or-pattern, else the part with the fewest groups takes it, else a part is added and the report says so.

## As delivered

Delivered on 2026-11-30 by the unit `itercons` (`impl/itercons`: `ee3309f5`, the correction
`56dfc36d` and the wave branch taken in `63d8d17a`, on the base `22d28595`), read by one
adversary pass and by the coordinator.

- `METHODS` lists the seven entries in the order of the clauses of the pinned draft (every,
  find, forEach, includes, reduce, some, toArray), not in the story's order. The order shows
  only in the order of the own keys of `%Iterator.prototype%`.
- `includes` with `+Infinity` as `skippedElements` reads the iterator to its end and answers
  false with no call of `return`, as the pinned clause and the case
  `includes/skipped-elements-positive-infinity.js` have it. The story's sentence says the walk
  ends "after the iterator is closed".
- `toArray` builds the Array while it reads, one CreateDataPropertyOrThrow for each value, and
  not a List with CreateArrayFromList at the end. No code of the script sees the Array before
  it is answered. An endless iterator ends in `Terminated(MemoryBudget)`.
- Each loop charges one step a round beside the steps of the calls of `next` and of the
  callback. The tests pin it as a difference against the Array method of the same name: 1 step
  an element for five loops, 2 for the first read of `reduce` with no initial value.
- [[Iterator]] of the record is not kept: the activation of the call holds the this value.
  [[NextMethod]] is kept until the call returns, and the value `find` answers is kept while
  `return` runs.
- The tests: 27 in `builtins_iterator_consumers.rs` and `builtins_iterator_consumers_draft.rs`.
  The second file runs a reference written in script from the pinned draft beside each method
  and compares the log of reads and calls.
- The walk of the realm has 440 places with the unit (seven more).
- `builtins_iterator_statics::a_chunk_buffer_is_charged_to_the_memory_budget` is red with the
  unit in the mode with a collection at every safe point: its room of 8 KiB is fitted to the
  realm's size. It is the work of
  `story:the-tests-that-read-the-realms-room-hold-at-every-size-of-the-realm`.
- Not run by the unit after its correction: `task test-realm-sizes`, the gate and a full run of
  test262.
