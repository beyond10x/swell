---
format: aep.planning-md/3
id: story:bigint-comparison-and-loose-equality
kind: story
status: implemented
title: 'BigInt in IsLooselyEqual and IsLessThan: comparisons with BigInts, Numbers and Strings'
summary: The BigInt steps of ops/testing.rs is_loosely_equal and is_less_than; order 3; 42 cases.
relations:
- decomposes: epic:slice-12-bigint
- depends_on: story:bigint-values-and-literals
scope:
- confidence: cited
  path: crates/swell/src/ops/testing.rs
- confidence: inferred
  path: crates/swell/tests/bigint_comparison.rs
revision: 11
transitions:
- {from: "draft", to: "proposed", at: "2026-11-28T03:55:00Z", actor: "human:operator", revision: 8, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-28T03:55:00Z", actor: "human:operator", revision: 9, executor: "agent:coordinator"}
- {from: "active", to: "implemented", at: "2026-11-29T21:38:03Z", actor: "human:operator", revision: 11, decided_on: {"recorded":{"test_result":1,"review_outcome":3,"verification":1}}, executor: "agent:coordinator"}
---
## Context

Slice 12 brings `BigInt` (`epic:slice-12-bigint`). This story brings the relational operators `<`, `>`, `<=` and `>=` and the loose equality `==` and `!=` with a BigInt operand: IsLessThan (`#sec-islessthan`, steps 3 and 4: a String against a BigInt through StringToBigInt, a BigInt against a Number exactly, NaN and the infinities) and IsLooselyEqual (`#sec-islooselyequal`, steps 6 to 13: a BigInt against a String through StringToBigInt, against a Number by its mathematical value, against a Boolean through ToNumber of the Boolean, against an Object through ToPrimitive). It is in order 3, built at the same time as `story:bigint-arithmetic-and-bitwise-operators` and `story:bigint-constructor-and-prototype`; it depends on `story:bigint-values-and-literals` (the record and its reader, the charges of `ops/bigint.rs`) and through it on `story:swell-num-bigint-core` (`cmp_f64`, `cmp`, `string_to_bigint`).

Measured by the decomposition on `f962c324` with the full run of that commit (`test262-slice 12 381 760 0 0 381 39 342 0`): no BigInt can be made, so every case fails on the refused literal. The list of this story, `docs/plan/slice-12/story-compare.cases.txt`, holds the 42 cases of the key `compare` of `docs/plan/slice-12/scan.tsv`, all failing, 84 runs, every one on "BigInt literal is not supported before slice 12": `language/expressions/less-than` 8, `greater-than` 8, `equals` 7, `does-not-equals` 7, `less-than-or-equal` 6, `greater-than-or-equal` 6. The two cases `equals/bigint-and-object.js` and `does-not-equals/bigint-and-object.js` compare with a wrapper object (`Object(1n)`), whose ToPrimitive reads `BigInt.prototype.valueOf`; they are on the list of `story:bigint-json-number-and-joined-cases`. A case of the list that ends on a part outside this story is reported with that part, and the coordinator takes it off the list by a commit on the wave branch whose body names that part and adds it, in the same commit, to `docs/plan/slice-12/close-later.tsv` (path, the story that takes it, one reason), which `sh docs/plan/slice-12/lists.sh` counts as a list; the acceptance reads the list as committed there when the wave closes.

No host requirement of slice 12 is this story's.

Line numbers in this body are those of `f962c324`; every anchor is found by its name (a function, an arm, a test).

## Domain relations

None: the operations compare values and hold nothing.

## Change

Failing tests first: the tests below are written before the code and fail on the base of this story (the comparison of a BigInt with a Number answers through ToNumber, which throws a `TypeError`, and its loose equality answers `false` for every pair of a BigInt and another type, `ops/testing.rs` lines 152 to 193).

- `crates/swell/src/ops/testing.rs`, `is_loosely_equal` (lines 152 to 193 on `f962c324`): new arms inside its `match (x, y)`, after the arm `(_, Value::Boolean(_))` and before the arms of an Object: `(Value::BigInt, Value::String)` and its mirror (step 6 and 7 of the clause: StringToBigInt of the String, `undefined` answers `false`, otherwise the BigInts compared by IsLooselyEqual, which `is_strictly_equal` answers), and `(Value::BigInt, Value::Number)` and its mirror (step 13: `false` for NaN and ±∞, otherwise `cmp_f64` is `Equal`); the arms of an Object with a BigInt already convert the Object (lines 170 to 189) and stay. `is_less_than` (lines 195 to 232): after the branch of two Strings, steps 3 and 4 of the clause: a BigInt against a String (StringToBigInt of the String; `undefined` answers `None`), a BigInt against a BigInt (`cmp`), a BigInt against a Number (`cmp_f64`; NaN answers `None`, ±∞ compare as the clause says), and a Number against a BigInt; ToNumber stays for the rest. Each comparison of two BigInts or of a BigInt with a Number charges a step per limb read past the first, before it reads them (`ops/bigint.rs` of `story:bigint-values-and-literals`). StringToBigInt is a private function of `ops/testing.rs` that this story writes, called by both clauses: a step per code unit of the String charged before its units are read, then `swell_num::bigint::string_to_bigint` (`None` is `undefined` to the clause), its result a temporary `swell_num` value, not a heap record: before the value is computed, `bigint_check_bits` of the lower bound `from_radix_digits_bits` gives for the digits after their leading zeros (the `RangeError` before computing; a String that is no `StringIntegerLiteral` answers `undefined` whatever its length, so the form is read before the limit), then its limbs and scratch charged by `bigint_charge` of `from_radix_digits_cost`, credited when the comparison returns. `story:bigint-constructor-and-prototype`, built at the same time, makes its own call of `swell_num::bigint::string_to_bigint` for ToBigInt; neither reads the other's.
- Tests, each in both collection modes, in `crates/swell/tests/bigint_comparison.rs` (new): `relational_operators_on_bigints_and_numbers` (literals and Numbers only, no arithmetic: `1n < 2n`, `9007199254740993n > 9007199254740992`, `-1n < -0`, `0n <= -0`, `1n >= 1`); `comparisons_with_nan_and_the_infinities` (every relational operator against NaN answers `false`; `1n < Infinity`; `-Infinity <` the negation of a literal of 401 decimal digits); `relational_operators_with_strings` (`"1" < 2n`, `"0x10" > 15n`, `"1.5" < 2n` and `"x" >= 0n` answer `false` both ways; and the limit: in an agent made with `bigint_bits` 1,000, `"1".repeat(400000) < 1n` throws a `RangeError` whose message names `bigint_bits`, while `"1" < 2n` still answers `true` there); `loose_equality_across_types` (`1n == 1`, `1n == true`, `0n == ""`, `1n == "1"`, `1n == "0x1"`, `1n != "1n"`, `1n == { valueOf() { return 1n; } }`, `1n != Symbol()`, `1n != undefined`, `9007199254740993n != 9007199254740992`); `a_comparison_of_long_bigints_is_charged_per_limb` (a control run: two agents made alike, entry 1 binds two equal BigInts to variables, from two `0x` literals of 16 hexadecimal digits (1 limb) in the first agent and of 160,000 (10,000 limbs) in the second; entry 2 compares them with `<`; the `last_entry_steps()` of entry 2 differ by at least 9,999 between the agents: the limbs compared are charged, which an uncharged comparison would not show); `a_string_compared_with_a_bigint_charges_per_code_unit` (the same form: a String of 10,000 digits against `1n` with `<`, against a String of 1 digit: the steps differ by at least 9,999, the step per code unit of the 9,999 more units read; the conversion and its charge of `from_radix_digits_cost` only add to it); that is 6 tests, none on the base.
- `crates/swell/tests/main.rs` is generated and not in this story's scope: a unit that meets a conflict in it takes either side and runs `sh taskfiles/test-main.sh write`; the coordinator generates it again on the join.
- Bounds. Steps: as above, charged before the reads. Memory: StringToBigInt's temporary is charged by `bigint_charge` and credited when the comparison returns; a comparison makes no heap record. `bigint_bits`: the temporary is limited (a String of 400,000 decimal digits compared with `1n` under a small `bigint_bits` throws the `RangeError`, which `#sec-stringtobigint` does not word; the design's limit governs, decision 6; `relational_operators_with_strings` asserts it). The limit is recorded where the gate reads it by the two `omit` lines `story:slice-12-conformance-close` writes in `conformance/test262/sections.txt`, one in the section `sec-bigint-objects` and one in the section `sec-applystringornumericbinaryoperator`, each `bigint-bits-limit decision-3` (decision 3 of `docs/design/host-interface.md`, whose table of limits holds `bigint_bits`, line 181; the `string-length-limit` lines name the same decision); this story writes neither line. Depth: ToPrimitive of an Object calls script as before; nothing new. Run loop: nothing is added to the frame of `Agent::execute` (the work is in `ops/testing.rs`).
- Time ("Tests stay fast", the `AGENTS.md` of the folder that holds the repository, and `AGENTS.md`, "Commands and the gate"): a test is terminated at 60 s and counts as failed, and the gate fails when the wall time of its test steps passes 120 s. A test stays under 1.5 CPU seconds alone in the default mode and under 2 with a collection at every safe point, measured as `AGENTS.md` says (the test binary run with `--exact <name> --test-threads 1` in a pool job, user plus system); no loop of a test runs more than 10,000 iterations. A product several tests share is built once inside one test function or is a committed file, never in a `static`; no network request or model call; the unit runs the test binaries of its own change, never the whole gate. Builds and tests go through the pool: `cargo` is the shim of the pool, anything else that compiles or tests is prefixed `slot`; a pool job ends after 10 minutes unless it names its time (`slot --timeout 30m` or `SLOT_TIMEOUT=30m`, at most 30 minutes); a script that only measures, probes or waits runs without the prefix. One integration-test binary per crate. No `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing; no Python in any tool, test or command; intermediate files in the scratch directory. The unit merges the wave branch into its head and runs `slot --timeout 30m task test-stack-profiles` there before it reports.
- Size: about 500 lines (the arms 150, tests 350): one unit, the smallest story of order 3.

## Requirements

No host requirement; `conformance/host/requirements.txt` and `website/data/status.json` are not written.

Writes: `crates/swell/src/ops/testing.rs` (the arms of `is_loosely_equal` and the steps of `is_less_than`; not `same_value_non_number`, which `story:bigint-values-and-literals` wrote), `crates/swell/tests/bigint_comparison.rs` (new). Order 3, built at the same time as `story:bigint-arithmetic-and-bitwise-operators` and `story:bigint-constructor-and-prototype`, with no edge between them; the three share no file but the generated `crates/swell/tests/main.rs`, which is in no story's scope (Change); `ops/testing.rs` is written by this story alone of order 3. Depends on `story:bigint-values-and-literals` (the record and its reader, `bigint_check_bits`, `bigint_charge`; it wrote `same_value_non_number` and the module comment of `ops/testing.rs`, which this story leaves). Not written: `crates/swell/src/ops/conversion.rs`, `crates/swell/src/ops/operators.rs`, `crates/swell/src/interp/dispatch.rs`, `crates/num/`, `conformance/`, `docs/design/`, `CHANGELOG.md`. A unit that meets a file outside this line that its change cannot compile or pass without makes the smallest change there and reports it.

## Acceptance

The tests named in Change pass in both collection modes, run by the binaries of this change and not as a whole step, and the first command counts 6 tests under `bigint_comparison::` (none on the base: the file is new): `cargo nextest run --locked -p swell --test main -E 'test(/^bigint_comparison::/) | test(/^bigint_values::/) | test(/^values::/) | test(/^conversion::/) | test(/^language::/) | test(/^budgets::/) | test(/^termination::/)'` and the same with `--features collect-every-safe-point`; `cargo nextest run --locked -p swell --lib` and the same with `--features collect-every-safe-point` (`ops::testing::tests` among them); each exits 0. `slot task clippy` and `slot task forbid-unsafe-check` exit 0; `slot --timeout 30m task test-stack-profiles` exits 0 on the head merged with the wave branch; `sh taskfiles/test-main.sh check` exits 0; `test -n "$BASE" && git rev-parse --verify -q "$BASE^{commit}" >/dev/null && test -z "$(git log --no-merges --first-parent --format= --name-only "$BASE"..HEAD -- Cargo.lock '*/Cargo.toml' conformance crates/num crates/swell/src/ops/conversion.rs)"` exits 0 (`BASE` is set to the commit the unit's branch was cut at, the join of the stories it depends on; the command exits 1 when `BASE` is empty or names no commit, so an unset `BASE` cannot pass with nothing read; the unit's own commits only, so a merge of the wave branch, which brings `ops/conversion.rs` of `story:bigint-constructor-and-prototype`, does not change the reading). The report gives each new test's CPU seconds in both modes, the sum of the CPU seconds of the 6 new tests in the default mode and in the collect mode, and the step readings of the two charge tests; a test over its bound fails this acceptance.

test262. The full run is not the unit's: the unit runs the runner on a part of the checkout. With the list as committed on the wave branch when the wave closes, `git show "$WAVE:docs/plan/slice-12/story-compare.cases.txt" > .out/story-compare.cases.txt` (`WAVE` the wave branch the unit merges into), and the guard `docs/plan/slice-12/guard-operators.cases.txt` (the 1,233 cases outside slice 12 whose every run passes in the base run under the directories of the arithmetic, bitwise, shift, increment, compound-assignment, relational and equality operators of `language/expressions`; its command is in the head of `docs/plan/slice-12/scan.awk`), `cat .out/story-compare.cases.txt docs/plan/slice-12/guard-operators.cases.txt | LC_ALL=C sort -u > .out/part.cases.txt` and `sh docs/plan/slice-12/part.sh "$CHECKOUT" .out/test262-part .out/part.cases.txt` (`CHECKOUT` `.cache/test262/<commit of conformance/test262/PIN>`; 1,275 cases, 2,373 runs over the base run), then, in the background, `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part/runs.tsv > .out/test262-part/lines.txt` (one pool job: the part is 2.77 % of the 85,556 runs of the base run file, which makes every run of slices 1 to 19 but the 238 of slice 14's excluded and not-applicable cases that the design table's 85,794 counts; the decomposition timed no run, the unit names the part run's wall seconds in its report, and a part that does not end in the job is split by halves of its list), and the base run the coordinator made on the join the unit starts from copied to `.out/test262-base/runs.tsv`: (a) `sh docs/plan/slice-12/check.sh .out/story-compare.cases.txt .out/test262-base/runs.tsv .out/test262-part/runs.tsv` exits 0 (over the decomposition's base run, restricted to the same cases, it exits 1, prints 84 lines `failing` and `passed 1233 bound 1233 B 1233 F 42 R 42`); (b) `awk -F'\t' 'FILENAME == ARGV[1] { w[$1] = 1; next } ($3 in w) && $5 != "Passed"' .out/story-compare.cases.txt .out/test262-part/runs.tsv | wc -l` prints `0` (84 over the base run). On the join, the coordinator's full run, made in parts, passes (a) over the whole run.

## Out of scope

Strict equality and SameValue of BigInts (`story:bigint-values-and-literals`); the arithmetic operators (`story:bigint-arithmetic-and-bitwise-operators`); wrapper objects and `BigInt.prototype.valueOf` (`story:bigint-constructor-and-prototype`); the two cases that compare with a wrapper object (`story:bigint-json-number-and-joined-cases`).

## As delivered

Delivered on `impl/bigcompare` at `f8b7ee2c` (base `74a3eab6`; `c32cb0ea` the work,
`e3fb7efd` and `f8b7ee2c` two corrections), after two adversary passes
(`review-result:adversary-bigcompare-pass-1`, `review-result:adversary-bigcompare-pass-2`)
and the coordinator's read (`review-result:bigcompare-coordinator-read`). Where the code
differs from the text above, the code holds:

- Size: 4 files, 1,435 lines added; `bigint_comparison.rs` holds 18 tests (the text above
  counts 6), the `mod tests` of `ops/testing.rs` 7.
- StringToBigInt (`string_to_bigint`, private to `crates/swell/src/ops/testing.rs`) is
  the two halves of `swell_num::bigint::string_to_bigint` (`scan_string`,
  `scanned_value`) with the limit and the charge between them, and answers the value with
  its `Charge`, which the caller holds until its comparison returns.
- The limit of the temporary, added by a ruling after pass 1: after the value is computed
  its exact bit length is compared with `bigint_bits` too, and a longer value throws the
  `RangeError` the lower bound throws (the engine's design, decision 6: "compares the
  exact length after"). The lower bound alone lets a decimal String through whose value
  is a few bits over the limit.
- The orders: `bigint_order` (two records; one record answers without a step),
  `bigint_order_with` (a record and the temporary) and `bigint_number_order` (a record
  and a Number), all private to that file. Two BigInts of one sign and one limb count
  charge a step per limb past the first before the limbs are read; signs or lengths that
  differ charge none. Against a finite Number the charge is the upper bound of
  `cmp_f64_cost`, at most 15 steps, made also when the signs or the bit lengths decide.
- `is_less_than` converts both primitives by ToNumeric, the left one first; a pair that
  is neither two Numbers, two BigInts nor one of each is an engine fault, which no
  script reaches.
- The second table of `no_script_with_a_bigint_reaches_an_engine_fault`'s file
  (`crates/swell/tests/bigint_values.rs`) holds the five answers of comparison and loose
  equality as the specification gives them.
- The part run of the story's check on the last head: 1,275 cases, 2,373 runs, `passed
  1275 bound 1275 B 1241 F 34 R 0`.
