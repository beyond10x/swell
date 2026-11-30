---
format: aep.planning-md/3
id: story:bigint-json-number-and-joined-cases
kind: story
status: implemented
title: JSON.stringify and Number of a BigInt, and the cases that need operators and wrappers together
summary: SerializeJSONProperty steps 2, 4 and 10, Number step 1.b, the JSON stack entry; order 4; 43 cases.
relations:
- decomposes: epic:slice-12-bigint
- depends_on: story:bigint-comparison-and-loose-equality
- depends_on: story:bigint-arithmetic-and-bitwise-operators
- depends_on: story:bigint-constructor-and-prototype
scope:
- confidence: cited
  path: crates/swell/src/builtins/json/mod.rs
- confidence: cited
  path: crates/swell/src/builtins/number.rs
- confidence: cited
  path: crates/swell/src/host/limits.rs
- confidence: inferred
  path: crates/swell/tests/builtins_bigint_json_and_number.rs
revision: 12
transitions:
- {from: "draft", to: "proposed", at: "2026-11-28T03:55:01Z", actor: "human:operator", revision: 8, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-28T03:55:02Z", actor: "human:operator", revision: 9, executor: "agent:coordinator"}
- {from: "active", to: "implemented", at: "2026-11-29T21:38:05Z", actor: "human:operator", revision: 11, decided_on: {"recorded":{"test_result":1,"review_outcome":2,"verification":1}}, executor: "agent:coordinator"}
---
## Context

Slice 12 brings `BigInt` (`epic:slice-12-bigint`; `docs/design/engine.md` decisions 3, 4 and 6). This story brings the two builtins of earlier slices that still fault on a BigInt, `JSON.stringify` (SerializeJSONProperty, `#sec-serializejsonproperty`: step 2, the `toJSON` of a BigInt read through GetV; step 4, a BigInt object gives its [[BigIntData]]; step 10, a BigInt is a `TypeError`) and `Number ( value )` (`#sec-number-constructor-number-value` step 1.b: the Number of a BigInt, rounded to nearest, ties to even), and it owns the joined cases: the cases that need two or more of the three stories of order 3 at once (a wrapper object made by `Object(2n)` or an object whose `valueOf` answers a BigInt, given to an operator). It is in order 4, the only story of its order; it depends on `story:bigint-comparison-and-loose-equality`, `story:bigint-arithmetic-and-bitwise-operators` and `story:bigint-constructor-and-prototype`.

Measured by the decomposition on `f962c324` with the full run of that commit (`test262-slice 12 381 760 0 0 381 39 342 0`): the list of this story, `docs/plan/slice-12/story-joint.cases.txt`, holds the 43 cases of the key `joint` of `docs/plan/slice-12/scan.tsv`, all failing, 86 runs: 84 on "BigInt literal is not supported before slice 12" and the 2 of `built-ins/JSON/stringify/value-bigint-cross-realm.js` on "the value is not a function" (the other realm has no `BigInt`). By directory: `language/expressions` 33 (`bitwise-and`, `bitwise-or`, `bitwise-xor`, `left-shift`, `right-shift` and `unsigned-right-shift` 3 each, `addition`, `subtraction`, `multiplication`, `division`, `modulus` and `exponentiation` 2 each, `bitwise-not`, `equals` and `does-not-equals` 1 each: the `-wrapped-values`, `-and-number`, `-non-primitive` and `bigint-and-object` cases), `built-ins/JSON/stringify` 6, and one each of `built-ins/JSON/rawJSON/bigint-raw-json-can-be-stringified.js`, `built-ins/Number/bigint-conversion.js`, `built-ins/BigInt/wrapper-object-ordinary-toprimitive.js` and `built-ins/BigInt/prototype/toString/a-z.js`. The 35 cases that are not `JSON` or `Number` (the 33 of `language/expressions` and the two of `built-ins/BigInt`) need no code of this story: they pass when the three stories of order 3 are joined, and this story shows that with its part. A case of the list that ends on a part outside this story is reported with that part, and the coordinator takes it off the list by a commit on the wave branch whose body names that part and adds it, in the same commit, to `docs/plan/slice-12/close-later.tsv` (path, the story that takes it, one reason), which `sh docs/plan/slice-12/lists.sh` counts as a list; the acceptance reads the list as committed there when the wave closes.

The epic's Out of scope line "`Number` and `Math`: slice 4" does not hold for one arm: `built-ins/Number/bigint-conversion.js` is a case of this slice, and its step 1.b of `Number ( value )` is written here; `story:slice-12-conformance-close` lists the line for the coordinator to reword ("`Number` and `Math`: slice 4, except the BigInt arm of `Number()`").

Line numbers in this body are those of `f962c324`; every anchor is found by its name (a function, a step comment, a test).

This story takes over the entry of `docs/plan/waves.md`, "What later slices take over", "The slice that completes `JSON`: the stack one re-entry takes ...": its arms are the last BigInt steps of `JSON`, and they sit in `json_serialize_property`, on the `toJSON` re-entry path, where a unit "has 1,560 bytes per re-entry before a stack test fails; it then measures again and the constant follows, or the frame is taken apart".

## Domain relations

None: the steps read values and hold nothing.

## Change

Failing tests first: the tests below are written before the code and fail on the base of this story (`JSON.stringify(1n)` and `Number(1n)` answer `Terminated(EngineFault)`, `crates/swell/src/builtins/json/mod.rs` line 456 and `crates/swell/src/builtins/number.rs` line 287).

- `crates/swell/src/builtins/json/mod.rs`, `json_serialize_property` (line 388 on `f962c324`): step 2 (line 397) reads `toJSON` through `get_v` for an Object or a BigInt (`get_v`, `crates/swell/src/ops/objects.rs` line 70, calls `to_object`, which for a BigInt makes a wrapper object, `OrdinaryData::BigInt` of `story:bigint-constructor-and-prototype`, charged as an ordinary object, for the lookup only, and passes the BigInt itself to `internal_get` as the receiver, as GetV does for every primitive; the wrapper is not kept; `toJSON` is then called with the BigInt as `this`, step 2.b.i, Call(toJSON, value, « key »)) and its comment drops "(no BigInt exists before slice 12)"; step 4 (lines 414 to 438): `OrdinaryData::BigInt(bigint)` gives `Value::BigInt(bigint)`, a fifth variant of `Wrapped`, and the comment drops "no [[BigIntData]] before slice 12"; step 10 (lines 454 to 456): a `TypeError` ("Do not know how to serialize a BigInt"). The new work stays out of the frame of `json_serialize_property`: the throw is a call of a function of its own marked `#[inline(never)]`, as the other error paths of the file are.
- `crates/swell/src/builtins/number.rs`, the constructor (lines 280 to 288): step 1.b, a BigInt gives `swell_num::bigint::to_f64` of its value (`story:swell-num-bigint-core`: rounded to nearest, ties to even, `Infinity` above the largest Number), a step per limb read charged before it; the comment that says the branch cannot be reached goes.
- Tests, each in both collection modes, in `crates/swell/tests/builtins_bigint_json_and_number.rs` (new): `json_stringify_of_a_bigint_throws_a_type_error` (`JSON.stringify(1n)`, `JSON.stringify({ a: 1n })`, `JSON.stringify([Object(1n)])`); `json_stringify_calls_to_json_of_a_bigint_with_the_bigint_as_receiver` (`BigInt.prototype.toJSON` defined in strict code: its `this` is a BigInt, `typeof this` is `"bigint"`, since Call passes the value, not the wrapper `get_v` made for the lookup; a getter for `toJSON` on `BigInt.prototype`, strict, also reads `typeof this` as `"bigint"`, the receiver `get_v` passes; its result is serialized; the order of `toJSON`, the replacer and the unwrapping read by a log array); `json_stringify_gives_a_replacer_the_bigint` (a replacer that turns a BigInt into a String, and one that answers `JSON.rawJSON(value)`: `'{"a":9007199254740993}'`); `number_of_a_bigint_rounds_to_nearest_even` (`Number(2n ** 53n + 1n)` is 2^53, `Number(2n ** 53n + 3n)` is 2^53 + 4, `Number(-(2n ** 1024n))` is `-Infinity`, `Number(Object(5n))` is 5, `Number(0n)` is +0); `operators_read_a_bigint_through_a_wrapper_or_value_of` (`Object(2n) + 1n === 3n`, `({ valueOf() { return 2n; } }) * 3n === 6n`, `~Object(1n) === -2n`, `Object(1n) == 1n`, `Object(1n) != 2n`, `Object(1n) + 1` a `TypeError`, `Object(1n) >>> 0n` a `TypeError`); `a_cross_realm_bigint_object_is_unwrapped` (a second realm made by the host, `JSON.stringify(other.Object(1n))` throws a `TypeError` of this realm's `JSON`, and its `toJSON` read from the other realm's prototype); that is 6 tests in this file, none on the base.
- `crates/swell/tests/main.rs` is generated and not in this story's scope: a unit that meets a conflict in it takes either side and runs `sh taskfiles/test-main.sh write`; the coordinator generates it again on the join.
- Bounds. Steps: `to_f64` a step per limb read; `toJSON` and the replacer are calls as before. Memory: no new allocation but the error. `bigint_bits`: no BigInt is made here. Depth: no new re-entry; the `toJSON` re-entry of a BigInt is the one of an Object. Run loop and stack: nothing is added to the frame of `Agent::execute`; the unit reads the frame of `json_serialize_property` before and after its change in the build `task test-stack-profiles` makes, names both numbers, and, when it grew, measures `min_stack_bytes()` again as `docs/plan/slice-02-run-loop-frame.md` says, so the constant follows (`crates/swell/src/host/limits.rs`, the part of a re-entry), or moves the new step out of the frame; the stack tests pass on seven eighths of `min_stack_bytes()`. Termination: a step stop ends the conversion before the Number is made.
- Time ("Tests stay fast", the `AGENTS.md` of the folder that holds the repository, and `AGENTS.md`, "Commands and the gate"): a test is terminated at 60 s and counts as failed, and the gate fails when the wall time of its test steps passes 120 s. A test stays under 1.5 CPU seconds alone in the default mode and under 2 with a collection at every safe point, measured as `AGENTS.md` says (the test binary run with `--exact <name> --test-threads 1` in a pool job, user plus system); the unit times each test before it adds it and names each one over 1 CPU second; no loop of a test runs more than 10,000 iterations. A product several tests share is built once inside one test function or is a committed file, never in a `static`; no network request or model call; the unit runs the test binaries of its own change, never the whole gate and never a whole-workspace test run. Builds and tests go through the pool: `cargo` is the shim of the pool, anything else that compiles or tests is prefixed `slot`; a pool job ends after 10 minutes unless it names its time (`slot --timeout 30m` or `SLOT_TIMEOUT=30m`, at most 30 minutes); a script that only measures, probes or waits runs without the prefix. One integration-test binary per crate. No `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing; no Python in any tool, test or command; intermediate files in the scratch directory. The unit merges the wave branch into its head and runs `slot --timeout 30m task test-stack-profiles` there before it reports.
- Size: about 450 lines (the two builtins 80, tests 370): one unit.

## Requirements

No host requirement. No public name of the host interface changes.

Writes: `crates/swell/src/builtins/json/mod.rs` (`json_serialize_property`, steps 2, 4 and 10), `crates/swell/src/builtins/number.rs` (the constructor's step 1.b), `crates/swell/src/host/limits.rs` (the stack constant, only if the measurement moves it), `crates/swell/tests/builtins_bigint_json_and_number.rs` (new). Order 4, the only story of its order: no file is shared with a story built at the same time. Depends on `story:bigint-comparison-and-loose-equality`, `story:bigint-arithmetic-and-bitwise-operators` and `story:bigint-constructor-and-prototype` (its cases need all three, and `OrdinaryData::BigInt` is the constructor story's). Not written: `crates/swell/src/ops/`, `crates/swell/src/interp/`, `crates/swell/src/realm/`, `crates/swell/src/builtins/bigint.rs`, `crates/swell/src/builtins/json/parse.rs`, `crates/num/`, `crates/test262`, `docs/design/`, `conformance/`, `CHANGELOG.md`. A unit that meets a file outside this line that its change cannot compile or pass without makes the smallest change there and reports it.

## Acceptance

The tests named in Change pass in both collection modes, run by the binaries of this change and not as a whole step, and the first command counts 6 tests under `builtins_bigint_json_and_number::` (none on the base: the file is new): `cargo nextest run --locked -p swell --test main -E 'test(/^builtins_bigint_json_and_number::/) | test(/^builtins_json::/) | test(/^builtins_json_parse::/) | test(/^builtins_number::/) | test(/^builtins_bigint::/) | test(/^bigint_arithmetic::/) | test(/^bigint_comparison::/) | test(/^eval_stack::/) | test(/^collect::/)'` and the same with `--features collect-every-safe-point`; `cargo nextest run --locked -p swell --lib` and the same with `--features collect-every-safe-point`; each exits 0. `slot task clippy` and `slot task forbid-unsafe-check` exit 0; `slot --timeout 30m task test-stack-profiles` exits 0 on the head merged with the wave branch; `sh taskfiles/test-main.sh check` exits 0; `test -n "$BASE" && git rev-parse --verify -q "$BASE^{commit}" >/dev/null && test -z "$(git log --no-merges --first-parent --format= --name-only "$BASE"..HEAD -- Cargo.lock '*/Cargo.toml' crates/swell/src/ops crates/swell/src/interp crates/num)"` exits 0 (`BASE` is set to the commit the unit's branch was cut at, the join of the stories it depends on; the command exits 1 when `BASE` is empty or names no commit, so an unset `BASE` cannot pass with nothing read; the unit's own commits only, so a merge of the wave branch does not change the reading); `git grep -n 'before slice 12' -- crates/swell/src/builtins` prints nothing (3 lines on `f962c324`: `json/mod.rs:397`, `json/mod.rs:416` and `number.rs:285`). The report gives each new test's CPU seconds in both modes, the sum of the CPU seconds of the 6 new tests in the default mode and in the collect mode, and the frame of `json_serialize_property` before and after; a test over its bound fails this acceptance.

test262. With the list as committed on the wave branch when the wave closes, `git show "$WAVE:docs/plan/slice-12/story-joint.cases.txt" > .out/story-joint.cases.txt` (`WAVE` the wave branch the unit merges into), and the guard `docs/plan/slice-12/guard-builtins.cases.txt` (298 cases, the guard of `story:bigint-constructor-and-prototype`, which holds `JSON/stringify` and the `Number` constructor's files), `cat .out/story-joint.cases.txt docs/plan/slice-12/guard-builtins.cases.txt | LC_ALL=C sort -u > .out/part.cases.txt` and `sh docs/plan/slice-12/part.sh "$CHECKOUT" .out/test262-part .out/part.cases.txt` (`CHECKOUT` `.cache/test262/<commit of conformance/test262/PIN>`; 341 cases, 681 runs over the base run), then, in the background, `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part/runs.tsv > .out/test262-part/lines.txt` (one pool job: the part is 0.80 % of the 85,556 runs of the base run file, which makes every run of slices 1 to 19 but the 238 of slice 14's excluded and not-applicable cases that the design table's 85,794 counts; the decomposition timed no run, the unit names the part run's wall seconds in its report, and a part that does not end in the job is split by halves of its list), and the base run the coordinator made on the join the unit starts from copied to `.out/test262-base/runs.tsv`: (a) `sh docs/plan/slice-12/check.sh .out/story-joint.cases.txt .out/test262-base/runs.tsv .out/test262-part/runs.tsv` exits 0 (over the decomposition's base run, restricted to the same cases, it exits 1, prints 86 lines `failing` and `passed 298 bound 298 B 298 F 43 R 43`); (b) `awk -F'\t' 'FILENAME == ARGV[1] { w[$1] = 1; next } ($3 in w) && $5 != "Passed"' .out/story-joint.cases.txt .out/test262-part/runs.tsv | wc -l` prints `0` (86 over the base run). On the join, the coordinator's full run, made in parts, passes (a) over the whole run.

## Out of scope

The operators themselves, the constructor and the wrapper object (the three stories of order 3); `JSON.parse` with a reviver that makes a BigInt (no change: the reviver is script); `BigInt64Array` and every typed array (slice 13).

## As delivered

Delivered on `impl/bigjson` at `e28d6dd1` (base `23e3e7f0`, the join of the four units
before it; `5b122a72` the work, `09ec2563` and `e28d6dd1` two corrections), after two
adversary passes (`review-result:adversary-bigjson-pass-1`,
`review-result:adversary-bigjson-pass-2`) and the coordinator's read
(`review-result:bigjson-coordinator-read`). Where the code differs from the text above,
the code holds:

- Size: 5 files, 2,164 lines added; `builtins_bigint_json_and_number.rs` holds 24 tests
  (the text above names 6).
- Step 4 of SerializeJSONProperty throws the `TypeError` of step 10 for a BigInt object:
  its variant `Wrapped::BigInt` carries no BigInt, so that the frame of
  `json_serialize_property` stays at 1,952 bytes in the `stack-debug` build (2,080 with
  the BigInt carried). Both steps call `json_bigint_error`, out of line. A script sees no
  difference: between the two steps the specification only reads the value's type.
- Step 1.b of `Number ( value )` is in `Agent::numeric_to_number(Value)`, out of line,
  with step 1.c and the fault of a value that is neither; the constructor matches its
  completion and does not take it by `?`. The frame of `number_constructor` is 456 bytes
  (424 before the story). `host/limits.rs` is unchanged.
- `Number` of a BigInt charges `to_f64_cost` of its limbs before it converts: a step per
  limb, the whole length, and nothing allocated.
- The joined cases (an operator given a BigInt object or an object whose `valueOf`
  answers a BigInt) needed no code: the test of them passes on the base.
- With a collection at every safe point most tests of the file run a named subset of
  their inputs; the default mode runs all.
- `PENDING` of `bigint_values.rs` is empty. Two rows of its fault table (`WeakRef`,
  `FinalizationRegistry`) answer a `ReferenceError` until the slice of those globals.
- The part run of the story's check on `5b122a72`: 341 cases, `passed 341 bound 341 B 334
  F 7 R 0`; the 43 cases of the list pass.

A correction of the story's tests, wave big-4, 2026-11-30 (`impl/realmjson`: `116e3b95`,
`f0c5f0c2`, the wave branch taken in `aff1ea4b`, the correction `d9f19925` and `b111325e`, on
the base `a8247f02`), read by one adversary pass (`review-result:adversary-realmjson-pass-1`)
and by the coordinator (`review-result:realmjson-coordinator-read`). No engine code changed.

- `json_stringify_at_the_memory_budget` was red in the lane `test-realm-sizes` at realm size 200
  with a collection at every safe point: it read its base before a run that grows the table of
  atoms once. It reads the base after that run now.
- Ten more tests of the same form in eight other files (`bigint_arithmetic.rs`, `classes.rs`,
  `proxy.rs`, `termination.rs`, `private_methods.rs`, `builtins_map_upsert.rs`,
  `builtins_weak_collections.rs`, `generators.rs`) read their base after the run that grows an
  arena or a table once, through helpers of `tests/support/host.rs` that leave slots free.
- A run before the base hides a charge made once for each agent. Two readings of a fresh agent's
  first entry hold it: `the_first_entry_of_a_fresh_agent_keeps_what_the_second_keeps` and a
  block of `bigint_arithmetic::a_long_result_over_the_limit_is_refused_before_any_charge`. Both
  read `live_bytes()`, which leaves the room of arenas and tables out.
- The weak and map tests take their slot count from `support::host::bytes_kept_by_a_turn`, a
  reading of one turn in an agent of its own, where they divided the room by 400.
- `private_methods::memory_budget_at_every_8_bytes_across_two_levels` repeats 100 failed
  constructions at its last budget in the gate and 1,000 under `SWELL_FULL_COUNTS=1`; its sweep
  is whole. It reads 0.91 CPU seconds in the default mode (1.39 before).
- `tests/free_slot_helpers.rs` holds two tests of the helpers' promise, from the pass.
- The eleven tests are green at every realm size from 0 to 400 in three modes (the pass). The
  lane on `b111325e` has 14 red runs, each in a test of another unit;
  `story:the-tests-that-read-the-realms-room-hold-at-every-size-of-the-realm` holds those.
