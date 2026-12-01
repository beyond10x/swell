---
format: aep.planning-md/3
id: story:iterator-lazy-helpers
kind: story
status: active
title: Iterator.prototype map, filter, take, drop and flatMap
summary: The five lazy helpers as native state machines in lazy.rs, with HOST-280; 195 cases; order 2.
relations:
- decomposes: epic:slice-15-iterator-helpers-and-resources
- depends_on: story:iterator-constructor-helper-objects-and-from
scope:
- confidence: inferred
  path: crates/swell/src/builtins/iterator/lazy.rs
- confidence: inferred
  path: crates/swell/tests/builtins_iterator_lazy.rs
revision: 7
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:34:56Z", actor: "human:operator", revision: 5, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:34:56Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
---
## Context

Slice 15 brings the Iterator helpers (`epic:slice-15-iterator-helpers-and-resources`; ECMA-262, the Iterator Helper objects and the methods of `Iterator.prototype`). This story brings the five helpers that make an Iterator Helper object and read one underlying iterator lazily: `Iterator.prototype.map` (`#sec-iteratorprototype.map`), `filter`, `take`, `drop` and `flatMap` (`#sec-iteratorprototype.filter`, `.take`, `.drop` and `.flatmap`), each with its argument validation (a `TypeError` for a this that is not an Object, for a non-callable argument, a `RangeError` for a negative or NaN limit of `take` and `drop`, the ToNumber and ToIntegerOrInfinity of the limit, GetIteratorDirect), the closure that the clause describes as a state machine (a counter, the mapper or predicate, an inner iterator for `flatMap` made by GetIteratorFlattenable with `reject-primitives`), and the closing of the underlying iterator on every early exit the clauses name (an abrupt callback, a `return` of the helper, an inner iterator that throws). It lands in the file `crates/swell/src/builtins/iterator/lazy.rs` that `story:iterator-constructor-helper-objects-and-from` laid empty, and writes no other engine file: that story's seam (the boxed helper object, `%IteratorHelperPrototype%` with `next` and `return` over the per-kind `step`, `close` and `trace`) is where this story's state plugs in.

Measured by the decomposition (the coordinator's figures) on `ce8b09cb` with the full run of that commit (`test262-slice 15 1094 2170 0 0 1094 87 1007 0`): `Iterator` does not exist, so every case fails but three. The list of this story, `docs/plan/slice-15/story-iterator-lazy-helpers.cases.txt`, holds the 195 cases of the key `lazy` of `docs/plan/slice-15/scan.tsv` (390 runs), 192 of the cases failing (384 runs): 248 runs fail on "Iterator is not defined", 106 on "the value is not a function", 26 on an expected `TypeError` that is a `ReferenceError`, 4 on an assertion about an error. By directory: `built-ins/Iterator/prototype/flatMap` 47, `filter` 39, `map` 38, `drop` 36, `take` 35. The three that pass today (`non-callable-predicate.js` of `filter`, `non-callable-mapper.js` of `flatMap` and of `map`) pass because the missing method throws a `TypeError` that the case expects.

Line numbers are not quoted: every anchor is found by its name.

## Domain relations

- Lazy helper → its underlying iterator record and its callback: one to one each, owned by the helper's state (`LazyState`), kept alive by `trace`, dropped when the helper completes or is closed — inferable (inferred from `crates/swell/src/builtins/async_iteration.rs`, `AsyncFromSyncIterator`, and `crates/swell/src/builtins/set/methods.rs`, which holds a record across calls into script; no ess/1 document declares it).
- `flatMap` helper → its current inner iterator: one to zero or one, owned, replaced at each outer value, closed before the outer iterator is when the helper is closed — inferable (inferred from ECMA-262 `#sec-iteratorprototype.flatmap`, step "innerAlive"; no ess/1 document declares it).

## Change

Failing tests first: the tests below are written before the code and fail on the base (the helpers are not defined).

- `crates/swell/src/builtins/iterator/lazy.rs` (the file of the seam): `LazyBuiltin` gets the variants `Map`, `Filter`, `Take`, `Drop`, `FlatMap` (each with its clause in the comment); `LazyState` gets one variant per helper (`Map { iterated, mapper, counter }`, `Filter { .. }`, `Take { iterated, remaining }`, `Drop { iterated, remaining }`, `FlatMap { iterated, mapper, counter, inner: Option<IteratorRecord> }`; `remaining` is a Number that may be `+Infinity`, kept as an `f64`); `METHODS` gets the five entries with their `length` (1 each) and their names; `run_lazy_builtin` (declared by the seam with its signature; this story writes its body, and the bodies of `step`, `close` and `trace`) makes the helper: the validation in the order of the clause (and, where the pinned draft closes the underlying iterator when the argument validation fails, as the pinned test262 cases `argument-validation-failure-closes-underlying*` read, that closing), GetIteratorDirect through the `pub(crate)` function of `ops/iteration.rs`, then the helper object through `Agent::make_iterator_helper(HelperKind::Lazy(state))` of the seam, with the state that stays in the heap object while a callback runs (the rooting rule of the seam: short borrows, nothing moved out); `step` runs the closure up to its next Yield or its end, one callback call at a time, each call through the agent's call path; `close` is the clause's IteratorClose of the underlying iterator (and of the inner one first for `flatMap`) with the completion the helper was closed with; `trace` marks every value of the state. Every loop of a step (the skip loop of `drop`, the search loop of `filter`, the inner loop of `flatMap`) charges one step before each round. `take` with a limit of 0 closes the underlying iterator at the first `next` as the clause says. A `RangeError` for the limit of `take` and `drop` is raised after the ToNumber of the argument and before GetIteratorDirect, as the clause orders it.
- The three other files of the seam, `iterator/mod.rs`, `iterator/helper.rs` and the object kind, are not written: the seam declares the run function, `step`, `close`, `trace` and the constructor of the helper with their signatures, and if a case still needs a change there the unit reports it with the case and makes the smallest change.
- The walk of the realm: `slot --timeout 30m --fetch crates/swell/tests/fixtures task realm-places-expected` writes `crates/swell/tests/fixtures/realm_places.txt` again with the 5 places of this story, and `the_partition_of_the_file_agrees_with_an_fnv_computed_apart` in `crates/swell/tests/builtins_symbol_values.rs` gets the part sizes the run prints (`AGENTS.md`, the walk of the realm).
- Host requirement HOST-280, the first number of this slice's range (the coordinator's ruling): in `conformance/host/requirements.txt` the line `HOST-280 test swell::builtins_iterator_lazy::host_280_a_termination_in_a_helpers_next_runs_no_return`, appended after the last line of the file in numeric order. Its text, for `docs/design/host-interface.md` (written by the coordinator after the merge from this story's `for-coordinator.md`): `**HOST-280** (swell:D6) A termination (step budget, memory budget, depth or interrupt) that ends a call to an Iterator helper's \`next\` or \`return\`, or the call into the underlying iterator or callback that the helper made, runs no \`return\` method of any underlying iterator and no other script; \`state()\` then reads what any other termination leaves. [slice 15]`
- Tests, in `crates/swell/tests/builtins_iterator_lazy.rs` (new, a module of `main.rs`), each in both collection modes: `host_280_a_termination_in_a_helpers_next_runs_no_return` (a script makes `Iterator.prototype.map.call(it, f)` over an iterator whose `return` bumps a global; `f` loops forever; with `step_budget` set so that the loop exhausts it the run ends in `StepBudget`, a second entry reads the counter and finds it 0, and `state()` is `Terminated`; the same with a `memory_budget` stop and with an interrupt set in a host function called from `f`); `take_and_drop_charge_a_step_per_skipped_value` (`drop(1e9)` over an endless iterator ends in `StepBudget` and not in a hang, and `last_entry_steps()` reads within a stated bound of the budget); `a_collection_inside_a_map_callback_keeps_the_helper_state` (the mapper of a `map` helper calls `collect()` between two reads of a value that only the helper holds, and the helper is still correct on the next `next()`; the seam story cannot run a callback, so this is the callback form of its lib test); `a_helper_keeps_its_iterators_across_collect` (a `flatMap` helper suspended inside an inner iterator with the script's other references dropped, `collect()`, then `next()` continues the inner iterator and `return()` closes both, read through counters). That is 4 tests (the first runs three variants inside one function: no loop of a test runs more than 10,000 iterations), none on the base. The behaviour of the clauses is held by test262.
- Bounds. Steps: one before each callback call and each round of a loop; memory: the helper's state is a fixed size, the inner record is held by the state; depth: calls go through the agent's call path; termination: as HOST-280.

## Requirements

Closes HOST-280 (above). No public name of the host interface changes.

Design text, for the coordinator (the unit writes it into `for-coordinator.md` in its scratch directory; the acceptance does not read it): the HOST-280 paragraph above for section 4 of `docs/design/host-interface.md`, in the form of HOST-222.

Writes: `crates/swell/src/builtins/iterator/lazy.rs`, `crates/swell/tests/builtins_iterator_lazy.rs` (new), `crates/swell/tests/main.rs` (one line, by `sh taskfiles/test-main.sh write`), `crates/swell/tests/builtins_symbol_values.rs` (the part sizes), `crates/swell/tests/fixtures/realm_places.txt` (written by `task realm-places-expected`), `conformance/host/requirements.txt` (one line, appended at the end), and, for the coordinator, `docs/design/host-interface.md`. Order 2, built at the same time as `story:iterator-consumers`, `story:iterator-concat-zip-chunks-and-windows`, `story:disposable-stack`, `story:async-disposable-stack` and `story:using-declarations-run`. It shares with the other two Iterator stories and the two stack stories the files `realm_places.txt`, the part sizes of `builtins_symbol_values.rs` and `tests/main.rs` (all three are written again by their tasks after a merge, and a conflict in them is resolved by taking either side and running the task); it shares `conformance/host/requirements.txt` with `story:disposable-stack`, `story:async-disposable-stack` and `story:using-declarations-run`, each of which appends one line (HOST-281, HOST-282, HOST-283) at the end: the lines are in numeric order, so a conflict is resolved by keeping all of them in that order. It shares no source file with any story of its order: `iterator/lazy.rs` is its own. Depends on `story:iterator-constructor-helper-objects-and-from`. Not written: `crates/swell/src/builtins/iterator/mod.rs`, `helper.rs`, `consumers.rs`, `statics.rs`, `crates/swell/src/object/`, `crates/swell/src/realm/`, `crates/swell/src/ops/`, `crates/syntax/`, `crates/compiler/`, `docs/design/` in the unit's own commit, `CHANGELOG.md`, `AGENTS.md`, `README.md`. A unit that meets a file outside this line that its change cannot compile or pass without makes the smallest change there and reports it.

## Acceptance

The tests named in Change pass in both collection modes, run by the binaries of this change and not as a whole step: `cargo nextest run --locked -p swell --test main -E 'test(/^builtins_iterator_lazy::/) | test(/^builtins_iterator_ground::/) | test(/^builtins_symbol_values::/) | test(/^budgets::/) | test(/^interrupt::/) | test(/^collect::/)'` and the same with `--features collect-every-safe-point` (4 tests under `builtins_iterator_lazy::`, none on the base: the file is new); `cargo nextest run --locked -p swell --lib` and the same with `--features collect-every-safe-point`; each exits 0. `slot task clippy` and `slot task forbid-unsafe-check` exit 0; `slot --timeout 30m task test-realm-sizes` and `slot --timeout 30m task test-stack-profiles` exit 0; `sh taskfiles/test-main.sh check` exits 0. `grep -c '^global\.Iterator\.prototype\.\(map\|filter\|take\|drop\|flatMap\)$' crates/swell/tests/fixtures/realm_places.txt` prints `5` (`0` on the base). `grep -c '^HOST-280 test ' conformance/host/requirements.txt` prints `1`. The coordinator, after the merge, runs `slot --timeout 30m task -d . -t taskfiles/host-requirements.yml host-requirements-check` and expects exit 0 with the HOST-280 paragraph in place. The report gives each new test's CPU seconds in both modes.

test262, with the list as committed (195 cases, 390 runs, 192 cases failing on the base) and the guard `docs/plan/slice-15/guard-builtins.cases.txt` (503 cases): `slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-15/run-part.sh docs/plan/slice-15/story-iterator-lazy-helpers.cases.txt docs/plan/slice-15/guard-builtins.cases.txt`, with the base run the coordinator made on the join copied to `.out/test262-base/runs.tsv`, then `sh docs/plan/slice-15/check.sh docs/plan/slice-15/story-iterator-lazy-helpers.cases.txt .out/test262-base/runs.tsv .out/test262-result/runs.tsv` exits 0, prints no line `failing`, `regressed` or `missing` and ends in `passed 698` (698 = 503 + 195; the bound it prints is at most 698; over the decomposition's own base run restricted to the same part it exits 1, prints 384 lines `failing` and `passed 506 bound 506 B 506 F 192 R 192`); `awk -F'\t' '$6 ~ /Iterator is not defined/' .out/test262-result/runs.tsv | wc -l` prints `0` (248 over the base run, restricted to the part). The part is about 2 percent of the 85,556 runs of the base run file; the unit names the part run's wall seconds in its report, and a part that does not end in its job is split by halves of its list. On the join, the coordinator's full run passes the same check over the whole run.

## Out of scope

The consumers (`story:iterator-consumers`); `Iterator.concat`, `Iterator.zip`, `Iterator.zipKeyed`, `chunks` and `windows` (`story:iterator-concat-zip-chunks-and-windows`); the constructor, `Iterator.from` and the generic helper object (`story:iterator-constructor-helper-objects-and-from`); `Iterator.prototype.join` (excluded as stage 3 until the pinned draft has it).


## Rules every story carries

- Time ("Tests stay fast", the `AGENTS.md` of the folder that holds the repository, and `AGENTS.md`, "Commands and the gate"): a test is terminated at 60 s and counts as failed, and the gate fails when the wall time of its test steps passes 120 s. A test stays under 1.5 CPU seconds alone in the default mode and under 2 with a collection at every safe point, measured as `AGENTS.md` says (the test binary run with `--exact <name> --test-threads 1` in a pool job, user plus system); the unit times each test before it adds it and names each one over 1 CPU second; no loop of a test runs more than 10,000 iterations. A product several tests share is built once inside one test function or is a committed file, never in a `static`; no network request or model call; the unit runs the test binaries of its own change, never the whole gate and never a whole-workspace test run.
- Pool: builds and tests go through the pool (`cargo` is the shim of the pool, anything else that compiles or tests is prefixed `slot`); a pool job ends after 10 minutes unless it names its time (`slot --timeout 30m` or `SLOT_TIMEOUT=30m`, at most 30 minutes); a script that only measures, probes or waits runs without the prefix. One integration-test binary per crate (`crates/swell/tests/main.rs` is generated: a new test file is a module that `sh taskfiles/test-main.sh write` lists, and a unit that meets a conflict in `main.rs` takes either side and writes it again).
- Code: no `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing; a builtin's module and comments cite its clause; every loop the story adds is charged a step before each round and every allocation to the memory budget. No Python in any tool, test, script or command that stays in the repository (intermediate probes in the scratch directory only). Intermediate files go to the scratch directory, never `/tmp`.
- Case lists: the lists of `docs/plan/slice-15/` are the decomposition's; a unit reads them and does not change them. A case that the unit finds to need another story is reported with its first failing line, and the coordinator moves it by a commit that names the reason.
- Counting: `check.sh` prints `passed P bound B+F-R` over everything in the part run, the story's list and the guard's list together; an acceptance line `passed N bound N B x F y R 0` states those whole-run numbers, and a story that states numbers of its list alone changes the script and says so. Figures over the decomposition's base run (`ce8b09cb`, the line `test262-slice 15 1094 2170 0 0 1094 87 1007 0`) are the coordinator's measurements: the unit recounts on its own base before it quotes one.
- Shared lists (the `BuiltinId` enum, the `run_builtin` dispatch line and its fault lists, `realm/intrinsics.rs`, `realm/global_object.rs`, `ObjectKind` and `KindTag`, `holds_indices_in_its_list` in `object/array.rs`): an addition goes after the last entry of its group on the base, each such file is in the story's writes, a clash keeps both sides, and the generated fixtures (`realm_places.txt`, the sizes line of `builtins_symbol_values.rs`, `main.rs`) are regenerated at a merge, never chosen by text. A part of `run_builtin` holds at most nine groups: an arm joins another as an or-pattern, else the part with the fewest groups takes it, else a part is added and the report says so.

## As delivered

Delivered on 2026-11-30 by the unit `iterlazy` (`impl/iterlazy`: `55e2eb5f`, the correction
`c2a9afca`, one test fix `400ffabb` and the wave branch taken in `818de482` and
`893a8a31`, on the base `3672227b`), read by one adversary pass and by the coordinator.

- `METHODS` lists the five entries in the order of the clauses of the pinned draft (drop,
  filter, flatMap, map, take), not in the story's order.
- The state of a lazy helper is `LazyState`, a `Copy` value in the helper's record: a step
  copies it out through a short borrow and writes it back whole. The state stays in the
  helper object during every call.
- `drop` skips with a step of its own that reads `done` and not `value` (IteratorStep);
  the step of `ops/iteration.rs` is private to that file and the story does not write it.
- The limit of `take` and `drop` follows the pinned draft: NaN, a finite value above
  2^53 - 1 and a negative integer are each a RangeError, with the underlying iterator
  closed.
- The counter and `remaining` are raised before the yield and not after the resumption;
  nothing reads them in between.
- `close_with` (IteratorClose of a throw completion) is the only path that calls `return`
  after an abrupt completion; a termination runs no `return` (HOST-280, with a test).
- `flatMap` writes its state back after its inner iterator ended, so that the ended
  iterator is not held while the outer one is asked; a test holds it.
- `helper.rs`: the `expect(dead_code)` on `make_iterator_helper` is removed.
- Step pins: each round's charge is the steps of one round of the helper minus those of
  one round of a loop in script: 2 for `map`, `take` and a `drop` round after the skips,
  1 for a skip of `drop` and a `filter` round that rejects, 2 for one that accepts, 2 and
  4 for `flatMap` over an empty inner and over one inner value. The story's absolute pin
  (4 steps for a round of `drop`) is not kept.
- Tests: `crates/swell/tests/builtins_iterator_lazy.rs` (the story's) and
  `builtins_iterator_lazy_draft.rs` (the adversary's 46 cases, adopted in the correction,
  with the round pins and the re-entry cases on the promised stack).
- The realm gains 5 places; `%Iterator.prototype%` gains 5 keys.
- The part run of the story with the list of the concat and zip story: 398 of 398 cases
  pass; the two `result-is-iterator.js` cases of `zip` and `zipKeyed` pass with `drop`.
