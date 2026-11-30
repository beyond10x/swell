---
format: aep.planning-md/3
id: story:string-length-limit-before-the-memory-budget
kind: story
status: active
title: The runner's string_length keeps a RangeError ahead of the memory budget (HOST-20's premise)
summary: LIMITS.string_length 2^30 to 2^26 so memory_bytes is at least 8 x string_length; one test in test262/tests/run.rs; order 1; 1 case (budget).
relations:
- decomposes: epic:slice-19-staging
scope:
- confidence: cited
  path: crates/test262/src/run.rs
- confidence: cited
  path: crates/test262/tests/run.rs
revision: 7
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:20:53Z", actor: "human:operator", revision: 5, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:20:53Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
---
## Context

The epic asks every run of slice 19 to pass and no case to end by a budget. One case ends by the memory budget where the script expects a `RangeError`: `test/staging/sm/String/replace-math.js` (2 runs, `Budget`, `case: Terminated(MemoryBudget)`). It replaces in a String of 2^20 code units, with the global pattern `/(.+)/g`, the template `"$1"` repeated 2^15 times (2^16 code units), so the result has 2^35 code units (the case's own assertion says 2^36, which is harmless: the `catch` takes any error); the script catches whatever the call throws (`try { ... } catch (e) { }`), so a `RangeError` passes it and a termination does not.

The budget that ends it is the memory budget (512 MiB, `crates/test262/src/run.rs`, `LIMITS.memory_bytes`), and the cause is the order of the two limits. The runner sets `string_length` to 2^30 code units, the builders of Strings (`StringBuilder`, `crates/swell/src/builtins/string/mod.rs`: `append_units` throws the `RangeError` before it charges, and `reserve_builder` caps growth at `string_length`) hold 2 bytes per code unit and are charged to the memory budget before they grow; the case goes through `Symbol.replace` of `crates/swell/src/builtins/regexp/symbol.rs`, whose call of `get_substitution` (line 541 on `ce8b09cb`) appends to a `StringBuilder` of `string/replace.rs`, so a String of 2^30 units would need 2 GiB: the memory budget, 512 MiB, ends the run at about 2^28 units, long before the length that would raise the `RangeError`. The design states the premise that avoids this: `docs/design/host-interface.md`, HOST-20, "With `string_length` L and `memory_bytes` at least 8 x L, ... a `RangeError` raised by the concatenation whose result would exceed L code units". The runner's table breaks it: 512 MiB is 2^29 bytes, 8 x 2^30 is 2^33. The same holds for every builder (`repeat`, `padStart`, `concat`, `+`, `join`), so the case is the one that reaches it today.

Measured by the decomposition on `ce8b09cb` with the full run of that commit (`test262-slice 19 1072 1994 0 0 1072 617 453 2`): the 2 runs of this case and of `test/staging/sm/regress/regress-610026.js` (`story:a-script-of-millions-of-statements-fits-the-memory-budget`) are the 2 cases that end by a budget (counted in the last field of the line); both by `MemoryBudget`. The case reads no token of a slice 13 to 18 (`docs/plan/slice-19/scan.tsv`, key `story-string-length-limit-before-the-memory-budget`).

## Domain relations

- None new.

## Change

Decision carried by this story (decided; no design commit comes first): the runner's `string_length` is lowered so that the premise of HOST-20 holds for the runner's own limits, `string_length` 2^26 code units (a String of 2^26 units is 128 MiB, 8 x 2^26 = 2^29 = the 512 MiB of `memory_bytes`). A value the runner chooses ("chosen, not derived", `docs/design/engine.md` decision 11), recorded in the design text below. If the part run below fails a case that passed (a case that builds a String longer than 2^26 units), the unit does not lower the limit: it reports the case and the coordinator takes the other option (the length of a substitution computed before it is built, in `replace.rs`).

Failing test first: `the_runner_limits_keep_a_string_error_before_the_memory_budget` in `crates/test262/tests/run.rs` (an existing file; no module line of any `main.rs` is written): `assert!(run::LIMITS.memory_bytes >= 8 * run::LIMITS.string_length)` for the table the runner runs with, in the `u64` of the fields; it fails on the base (512 MiB against 8 x 2^30). No new engine test: HOST-20's own test (`host_20_doubling_a_string_past_string_length_throws`, `crates/swell/tests/budgets.rs`) holds the engine's side, and test262 holds the case.

- `crates/test262/src/run.rs`: `LIMITS.string_length` from `1 << 30` to `1 << 26` (the field at line 82 on `ce8b09cb`), and the sentence of the comment above the table that names the values ("the two budgets are the design's first values") gets the third value and the reason (HOST-20's premise).
- `crates/test262/tests/run.rs`: the test above, after `an_endless_case_is_printed_as_budget` (line 182 on `ce8b09cb`); the test `an_endless_case_is_printed_as_budget` keeps its two assertions on the budgets.
- For the coordinator, in `for-coordinator.md` of the unit's scratch directory, the text for `docs/design/engine.md`, decision 11, "Budgets" (line 3792 on `ce8b09cb`: "First values: 2^30 steps and 512 MiB, chosen, not derived"): "The runner's `string_length` is 2^26 code units so that `memory_bytes` is at least 8 x `string_length`, the premise of HOST-20: a String that is too long for the memory budget is refused with a `RangeError`, not ended by the memory budget." and the omission line of `conformance/test262/sections.txt` is unchanged (`string-length-limit` already names decision 3). No acceptance reads this text.
- No other source file is written. `bigint_bits` (`1 << 30` in the same table) is left as it is: the case that reaches it is not in slice 19.

Rules this story carries: no `unsafe`, no third-party crate and no panic (no `unwrap`, `expect` or unchecked indexing); a test runs at most 60 s and the gate's test steps at most 120 s; a pool job ends after 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); a script that only measures or waits runs without the `slot` prefix; one integration-test binary per crate; an expensive product is made once, never per test; no Python in anything committed. New tests: 1 (a comparison of two constants, far under 1.5 CPU seconds; the report gives the time).

## Requirements

No host requirement closes: HOST-20 holds already (its test passes on the base); this story makes the runner's limits satisfy its premise. None is pending for slice 19. No number of 340 to 349 is taken.

Writes: `crates/test262/src/run.rs` (the field `string_length` of `LIMITS` and the comment above the table), `crates/test262/tests/run.rs` (one test after `an_endless_case_is_printed_as_budget`). Order 1, built at the same time as the other four stories of order 1 (`story:optional-chain-evaluation-defect`, `story:function-declaration-named-like-a-destructured-parameter`, `story:a-script-of-millions-of-statements-fits-the-memory-budget`, `story:exclude-case-rule-line`), with no edge between them. `story:exclude-case-rule-line` writes `crates/test262/src/slices.rs`, `crates/test262/src/count.rs` and `crates/test262/tests/runner.rs`, none of this story's files; `story:a-script-of-millions-of-statements-fits-the-memory-budget` does not write the runner's table (it raises no limit). Not written: `crates/swell`, `docs/`, `conformance/`.

## Acceptance

`cargo nextest run --locked -p swell-test262` exits 0 and the new test is in its list (none on the base). `slot task clippy` exits 0.

test262, the part run (never the full run): with `CHECKOUT` the directory `.cache/test262/<commit of conformance/test262/PIN>`, `cat docs/plan/slice-19/story-string-length-limit-before-the-memory-budget.cases.txt docs/plan/slice-19/guard-strings.cases.txt | LC_ALL=C sort -u > .out/part.cases.txt` (the list is 1 case; the guard is the 402 cases outside slice 19 whose every run passes in the base run under `built-ins/String/prototype` `repeat`, `padStart`, `padEnd`, `concat`, `replace`, `replaceAll` and `split`, `built-ins/RegExp/prototype/Symbol.replace` and `language/expressions/addition`; 403 cases, 801 runs over the base run), `sh docs/plan/slice-19/part.sh "$CHECKOUT" .out/test262-part .out/part.cases.txt`, then in the background `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part/runs.tsv > .out/test262-part/lines.txt` (one pool job; the report names its wall seconds), and with the base run the coordinator made copied to `.out/test262-base/runs.tsv`: `sh docs/plan/slice-19/check.sh docs/plan/slice-19/story-string-length-limit-before-the-memory-budget.cases.txt .out/test262-base/runs.tsv .out/test262-part/runs.tsv` exits 0 (over the base run restricted to the part it exits 1, prints 2 lines `failing` with `case: Terminated(MemoryBudget)` and `passed 402 bound 402 B 402 F 1 R 1`). `awk -F'\t' '$5 == "Budget"' .out/test262-part/runs.tsv | wc -l` prints `0` (2 over the base run restricted to the part). Because the table is the runner's, every run of the join is affected: a case outside the part that passed on the base and fails on the join with `RangeError` from a String of more than 2^26 units goes back to this story (the coordinator's full run, made in parts, passes `check.sh` over the whole run).

## Out of scope

The length-before-allocation computation in `regexp/symbol.rs` and `string/replace.rs` (the other option, taken only if the guard fails); `bigint_bits`; the memory footprint of the parse tree (`story:a-script-of-millions-of-statements-fits-the-memory-budget`); a change of any engine file; any other case of slice 19.

## As delivered

Delivered on 2026-11-29 by the unit `strlimit` (`impl/strlimit`, commits `596620b7` and
`f896343d` on the base `db0886e9`), read by one adversary pass and by the coordinator.

- `LIMITS.string_length` of the runner (`crates/test262/src/run.rs`) is 2^26 code units;
  `memory_bytes` stays 512 MiB and `bigint_bits` is untouched. The comment above the table
  states the relation and the cost of a String of 2^26 units (128 MiB in the 16-bit form,
  64 MiB in the Latin-1 form; the builder charges two bytes a unit).
- Tests in `crates/test262/tests/run.rs`:
  `the_runner_limits_keep_a_string_error_before_the_memory_budget` (the relation of the
  two limits), `a_doubled_string_under_the_runner_limits_is_printed_as_a_range_error` and
  the control `a_doubled_string_under_a_string_length_of_two_to_the_30_is_printed_as_budget`,
  with the fixture `crates/test262/tests/fixtures/string-limit/`. The lane reads 90 tests
  (87 before).
- The part run of the story's 403 files: `passed 403 bound 403 B 402 F 1 R 0`;
  `staging/sm/String/replace-math.js` passes in both modes; no run ends as `Budget`.
- The fallback of the story (the length of the substitution computed first in
  `replace.rs`) was not needed.
- Not in this unit: the sentence for decision 11 of `docs/design/engine.md` (the
  coordinator's), the regenerated expected file (the join).
- Found and left: `replaceAll` lists its matches before it knows the result is too long,
  and the shell's default limits do not keep the ratio; both are drafts in the backlog.
