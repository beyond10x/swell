---
format: aep.planning-md/3
id: story:a-script-of-millions-of-statements-fits-the-memory-budget
kind: story
status: draft
title: eval of a flat list of 4.2 million empty blocks fits the 512 MiB memory budget
summary: Probe the bytes per block, stop the resolver's work stack from holding every statement at once; one budgets.rs test; order 1; 1 case (budget).
relations:
- decomposes: epic:slice-19-staging
scope:
- confidence: cited
  path: crates/compiler/src/resolve.rs
- confidence: cited
  path: crates/swell/tests/budgets.rs
- confidence: inferred
  path: crates/syntax/src/ast.rs
revision: 4
---
## Context

The epic asks every run of slice 19 to pass and no case to end by a budget, and asks whether the first budget values suffice for the largest cases, "given that the parser's tree is charged to the memory budget while it exists (decision 4)". One case ends by the memory budget: `test/staging/sm/regress/regress-610026.js` (2 runs, `Budget`, `case: Terminated(MemoryBudget)`). It builds a source of `{}` repeated (`var s = "{}"; for (i < 21) s += s;` is 2^21 empty blocks and 4,194,304 code units), calls `eval(s)`, then `eval` of the same source plus all but its last 4 code units again (2^22 - 1 blocks, 8,388,604 code units in all), then of that plus `"{}"`; each `eval` must answer normally (the source's statements are one flat list of about 4.2 million empty blocks, no nesting, so `parser_nesting` is not reached).

The budget that ends it is the memory budget, 512 MiB (`crates/test262/src/run.rs`, `LIMITS.memory_bytes`), which holds the parse tree, the resolver's tables and the code of a script while it exists (design decision 4). The Strings of the case take about 70 MiB (`s`, the slice, the sum, the source of the `eval`, 2 bytes per code unit, 16.8 MiB each), so the tree and tables must take at most about 110 bytes of the budget per block (460 MiB over 4,194,303 blocks). The decomposition did not measure the per-block cost; it read the code and names the suspects.

Measured by the decomposition on `ce8b09cb` with the full run of that commit (`test262-slice 19 1072 1994 0 0 1072 617 453 2`): the 2 runs of this case and of `test/staging/sm/String/replace-math.js` (`story:string-length-limit-before-the-memory-budget`) are the 2 that end by a budget (the last field); the case reads no token of a slice 13 to 18 (`docs/plan/slice-19/scan.tsv`, key `story-a-script-of-millions-of-statements-fits-the-memory-budget`). The compiler already emits nothing for an empty block (the scope of a block that declares nothing is elided in the code), so the cost is in the tree and the tables that precede the code.

Suspects, in the order the unit tries them:

- the resolver's explicit work stack (`crates/compiler/src/resolve.rs`, `push_list`, `Walk`): `push_list(&f.body)` puts every statement of a flat list on the stack at once, one `Walk::Stmt` entry per statement (4.2 million entries; the size of a `Walk` entry times 4.2 million is the first number to read), and `Walk::Lexical` already skips the scope of a block that declares no name, so the scope entries are not the cost;
- the size of the node of a statement and of a block in the tree (`crates/syntax`, `ast`): the bytes of one empty block, its list and its span;
- a copy of the source (the `Source` of `eval`, the `Vec<u16>` of the lexer) held beside the String while the parse runs;
- the compiler's per-statement tables (positions, `Site` lists) charged for statements that emit no code.

## Domain relations

- None new.

## Change

Decision carried by this story (the default of the open question on this point; no design commit comes first): the footprint is reduced and the budget stays 512 MiB. If the probe shows a floor above the 110 bytes (a Vec of statement ids alone is already part of it), the unit stops, reports the floor and the per-phase numbers, and the coordinator takes the other option (the operator's choice) (a larger `memory_bytes` in the runner's table, "chosen, not derived", decision 11); the unit does not raise it.

Failing test first: `a_flat_script_of_empty_blocks_is_charged_a_bounded_number_of_bytes_per_block` in `crates/swell/tests/budgets.rs` (an existing file; no module line of the generated `main.rs` is written): the source `"{}"` repeated 20,000 times (a Rust `String` built in the test), run with `memory_bytes` set to the bytes a script of one empty block needs plus 110 x 20,000 plus the source's own bytes (the unit measures the first number with `heap_bytes()` after the one-block script and writes it into the test as a constant with its reason), answers `Normal` and not `Terminated(MemoryBudget)`; it fails on the base. The unit sizes the 20,000 so that the test is under 1.5 CPU seconds alone (the count is the unit's, at least 10,000).

- Probe, in the session scratch directory and not committed: scripts of `{}` repeated N times for N = 2^16, 2^17, 2^18, run with the `swell` command-line shell (`crates/cli`, flag `--memory`) and bisected on the smallest memory that answers normally; the slope in bytes per block is the cost and says if it is linear; the same with the source split into parse only (a function body wrapped so that it is not run) and `eval`. A probe that measures runs without the `slot` prefix.
- `crates/compiler/src/resolve.rs`: the walk of a statement list does not push every statement before the first is walked (a cursor entry that walks the list in place, or the list pushed in chunks; `push_list`, line 1162 on `ce8b09cb`, and `push_lexical_list` after it); `Walk::Lexical` and `enter_lexical` (line 1351) already leave a block with no declared name without a scope and stay as they are. The hunk is the two list functions and the `Walk` variant a cursor needs, added after `Walk::Catch`; `function_body` (line 2494) is `story:function-declaration-named-like-a-destructured-parameter`'s, which may write the same file, at a different function.
- `crates/syntax` (`ast`, the parser): the size of the node of a block and of its list shrinks only if the probe shows the tree, not the resolver, holds most of the bytes; the unit says which in its report, with the bytes per block of each phase.
- The unit charges what it keeps: a structure that holds one entry per statement is charged to the memory budget before it grows and credited when it is freed (design decision 4); a change that removes a charge to get under the budget is refused.
- A change of the emitted code (slot numbering when a scope disappears) regenerates the goldens `crates/compiler/tests/sources/*.disasm` of the sources that hold a block that exist on the unit's base, by the command the compiler's tests print; the report names them and says why they changed.
- For the coordinator, in `for-coordinator.md` of the unit's scratch directory: the sentence for `docs/design/engine.md` decision 4 with the measured bytes per empty block and the case that fixes it as the bound. No acceptance reads it.

Rules this story carries: no `unsafe`, no third-party crate and no panic (no `unwrap`, `expect` or unchecked indexing); a test runs at most 60 s and the gate's test steps at most 120 s (the case itself, 2 runs, ends within 60 s each in the runner: the report names the wall seconds of each run); a pool job ends after 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); a script that only measures or waits runs without the `slot` prefix; one integration-test binary per crate; an expensive product is made once, never per test; no Python in anything committed. New tests: 1 (under 1.5 CPU seconds alone; the report gives the time).

## Requirements

No host requirement closes; HOST-171 and HOST-215 (the memory budget and its charges) keep passing. None is pending for slice 19. No number of 340 to 349 is taken.

Writes: `crates/compiler/src/resolve.rs` (`push_list`, `push_lexical_list` and the `Walk` variant of a cursor), `crates/swell/tests/budgets.rs` (one test at the end of the file), `crates/syntax/src/` (only the node or list the probe names), `crates/compiler/tests/sources/*.disasm` (only regenerated goldens). Order 1, built at the same time as the other four stories of order 1 (`story:optional-chain-evaluation-defect`, `story:function-declaration-named-like-a-destructured-parameter`, `story:string-length-limit-before-the-memory-budget`, `story:exclude-case-rule-line`), with no edge between them. Shared with order 1: `crates/compiler/src/resolve.rs` with `story:function-declaration-named-like-a-destructured-parameter` (different functions, as named); `crates/test262/src/run.rs` only if the coordinator takes the other option of the open question, after `story:string-length-limit-before-the-memory-budget`'s line. Not written: `conformance/`, `docs/`, `crates/test262` (by default).

## Acceptance

The new test passes in both collection modes and fails on the base: `cargo nextest run --locked -p swell --test main -E 'test(/^budgets::/) | test(/^limits_scripts::/) | test(/^eval::/) | test(/^termination::/)'` and the same with `--features collect-every-safe-point`, each exits 0, and the count of `budgets::` tests is the base's plus 1 (24 on `ce8b09cb`); `cargo nextest run --locked -p swell-compiler` exits 0 with the goldens regenerated; `cargo nextest run --locked -p swell-syntax` exits 0. `slot task clippy` and `slot task forbid-unsafe-check` exit 0. The report gives the bytes per empty block before and after for the tree, the tables and the code.

test262, the part run (never the full run): with `CHECKOUT` the directory `.cache/test262/<commit of conformance/test262/PIN>`, `cat docs/plan/slice-19/story-a-script-of-millions-of-statements-fits-the-memory-budget.cases.txt docs/plan/slice-19/guard-statements.cases.txt | LC_ALL=C sort -u > .out/part.cases.txt` (the list is 1 case; the guard is the 250 cases outside slice 19 whose every run passes in the base run under `language/statements` `block`, `labeled` and `empty`, `language/block-scope` and `language/eval-code/indirect`; 251 cases, 485 runs over the base run), `sh docs/plan/slice-19/part.sh "$CHECKOUT" .out/test262-part .out/part.cases.txt`, then in the background `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part/runs.tsv > .out/test262-part/lines.txt` (one pool job; the report names its wall seconds and the printed twenty most expensive runs, where this case's steps are listed), and with the base run the coordinator made copied to `.out/test262-base/runs.tsv`: `sh docs/plan/slice-19/check.sh docs/plan/slice-19/story-a-script-of-millions-of-statements-fits-the-memory-budget.cases.txt .out/test262-base/runs.tsv .out/test262-part/runs.tsv` exits 0 (over the base run restricted to the part it exits 1, prints 2 lines `failing` with `case: Terminated(MemoryBudget)` and `passed 250 bound 250 B 250 F 1 R 1`); `awk -F'\t' '$5 == "Budget"' .out/test262-part/runs.tsv | wc -l` prints `0` (2 over the base run restricted to the part). A guard case that passed and fails is this story's to fix. On the join the coordinator's full run, made in parts, passes the same check over the whole run.

## Out of scope

A raise of `memory_bytes` or of any other limit of the runner's table (the other option of the open question, the coordinator's); the nesting limits (`parser_nesting`, `frame_depth`); the `string_length` ordering (`story:string-length-limit-before-the-memory-budget`); an optimisation of code that the case does not reach; any other case of slice 19.
