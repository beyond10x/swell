---
format: aep.planning-md/3
id: story:a-script-of-millions-of-statements-fits-the-memory-budget
kind: story
status: active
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
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:20:48Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:20:48Z", actor: "human:operator", revision: 7, executor: "agent:coordinator"}
---
## Context

The epic asks every run of slice 19 to pass and no case to end by a budget, and asks whether the first budget values suffice for the largest cases, "given that the parser's tree is charged to the memory budget while it exists (decision 4)". One case ends by the memory budget: `test/staging/sm/regress/regress-610026.js` (2 runs, `Budget`, `case: Terminated(MemoryBudget)`). It builds a source of `{}` repeated (`var s = "{}"; for (i < 21) s += s;` is 2^21 empty blocks and 4,194,304 code units), calls `eval(s)`, then `eval` of the same source plus all but its last 4 code units again (4,194,302 blocks, 8,388,604 code units in all), then of that plus `"{}"` (4,194,303 blocks); each `eval` must answer normally (the source's statements are one flat list of up to 4.2 million empty blocks, no nesting, so `parser_nesting` is not reached).

The budget that ends it is the memory budget, 512 MiB (`crates/test262/src/run.rs`, `LIMITS.memory_bytes`), which holds the parse tree, the resolver's tables and the code of a script while it exists (design decision 4: a vector of the frontend is charged by capacity and grows by doubling, `crates/syntax/src/ledger.rs`). The Strings of the case take about 64 MiB (`s`, the slice, the sum and the source of the `eval` are 8,388,604 code units of 2 bytes each, 16 MiB apiece), leaving about 448 MiB, which is about 112 bytes for each of 4,194,303 blocks. That figure is a floor on an average, not the bound: the statement arena (`Vec<StmtNode>`) is charged by capacity, so the peak is the growth step from 2^21 to 2^22 nodes with both buffers charged. The decomposition did not run the engine and measured nothing; the unit measures.

Measured by the decomposition on `ce8b09cb` with the full run of that commit (`test262-slice 19 1072 1994 0 0 1072 617 453 2`): the 2 runs of this case and of `test/staging/sm/String/replace-math.js` (`story:string-length-limit-before-the-memory-budget`) are the 2 that end by a budget (the last field); the case reads no token of a slice 13 to 18 (`docs/plan/slice-19/scan.tsv`, key `story-a-script-of-millions-of-statements-fits-the-memory-budget`). The compiler already emits nothing for an empty block, and the resolver skips the scope of a block that declares no name (`Walk::Lexical`), so the cost is in the tree and the tables that precede the code.

Suspects, in the order the unit tries them:

- the size of a node of the statement arena (`crates/syntax/src/ast.rs`: `StmtNode` is a `Stmt`, a 16-byte `Span` and `depth`; `Stmt` holds a `Vec` in `Block` and `Var` and larger payloads in `Try` (a `Vec`, an `Option<CatchClause>`, an `Option<Vec>`), `Switch`, `For` and `ForIn`, so the enum is as large as its largest variant and every empty block pays for it): the unit measures `size_of::<StmtNode>()` first; boxing the rare large variants (`Try`, `Switch` and the `Var` payload, with `Block` and `Empty` staying small) is the expected fix;
- the resolver's explicit work stack (`crates/compiler/src/resolve.rs`, `push_list`, `Walk`): `push_list(&f.body)` puts every statement of a flat list on the stack at once, one `Walk::Stmt` entry per statement, about 8 to 16 bytes each, 34 to 67 MiB at 4.2 million; it cannot close the gap alone;
- a copy of the source (the `Source` of `eval`, the `Vec<u16>` of the lexer) held beside the String while the parse runs;
- the compiler's per-statement tables (positions, `Site` lists) charged for statements that emit no code.

## Domain relations

- None new.

## Change

Decision carried by this story (no design commit comes first): the footprint is reduced and the budget stays 512 MiB. If the peak of the case stays over the budget after the fixes below, the unit stops, reports the per-phase numbers and the floor it reached, and does not raise a limit.

Probe first, in the session scratch directory and not committed: `size_of::<StmtNode>()` and `size_of::<Walk>()` (a test of a scratch crate or a `println!` in a scratch copy, run through the cargo shim); then scripts of `{}` repeated 2^k - 1 times for k = 16, 17, 18, run with the `swell` command-line shell (`crates/cli`, flag `--memory`) and bisected on the smallest memory that answers normally; the slope in bytes per block and its steps at the doublings say what the arena's capacity costs. The probe must show that the work stack and the arena are charged to the budget before the test below is written; the test fails on the base only if they are. A probe that measures runs without the `slot` prefix.

Failing test first: `a_flat_script_of_empty_blocks_is_charged_a_bounded_number_of_bytes_per_block` in `crates/swell/tests/budgets.rs` (an existing file; no module line of the generated `main.rs` is written): the source `"{}"` repeated 2^k - 1 times (a Rust `String` built in the test; k is the unit's choice, at least 14, so that the arena's doubling peak, the capacity just above the count, is in the test as it is in the case), run in an agent whose `memory_bytes` is the floor the unit measures after its fixes, rounded up and written into the test as a constant with the measurement in a comment; it answers `Normal` and not `Terminated(MemoryBudget)`; it fails on the base (the same agent, the same source, before the fixes). The bound of the test is the floor the unit measures; the gate of the story is the case in the part run below, not this bound. The test is under 1.5 CPU seconds alone; the unit chooses k to keep it so.

- `crates/syntax/src/ast.rs`: the fix expected is a smaller `StmtNode`: the large variants of `Stmt` boxed so that the node of a `Block` or an `Empty` is small. The unit boxes only what the probe shows to matter, adds no variant, and keeps the order of the others; every `match` on a boxed variant, in `crates/syntax`, `crates/compiler` and `crates/swell`, is adapted in this story. Neighbours: slice 15's story of `using` declarations adds `DeclKind` variants after `Const` and slice 18's story of the `for-in` head adds `ForInTarget` after `Var`, both in this file; whichever merges later adapts its matches to the boxed variants, and this story does the boxing in its own hunk of `Stmt` only.
- `crates/compiler/src/resolve.rs`: the walk of a statement list does not push every statement before the first is walked (a cursor entry that walks the list in place, or the list pushed in chunks; `push_list`, line 1162 on `ce8b09cb`, and `push_lexical_list` after it); `Walk::Lexical` and `enter_lexical` (line 1351) stay as they are. The hunk is the two list functions and the `Walk` variant a cursor needs, added after `Walk::Catch`; `Resolver::function` (line 2372) and `function_body` (line 2494) are `story:function-declaration-named-like-a-destructured-parameter`'s, which writes the same file at those functions.
- The unit charges what it keeps: a structure that holds one entry per statement is charged to the memory budget before it grows and credited when it is freed (design decision 4); a change that removes a charge to get under the budget is refused.
- A change of the emitted code (slot numbering when a scope disappears) regenerates the goldens `crates/compiler/tests/sources/*.disasm` of the sources that hold a block that exist on the unit's base, by the command the compiler's tests print; goldens that other units of the wave add are regenerated on the join by the coordinator's join unit, by the rule of this change; the report names the sources its rule can affect and why they changed.
- For the coordinator, in `for-coordinator.md` of the unit's scratch directory: the sentence for `docs/design/engine.md` decision 4 with the measured bytes per empty block (the floor and the peak) and the case that fixes it as the bound. No acceptance reads it.

Rules this story carries: no `unsafe`, no third-party crate and no panic (no `unwrap`, `expect` or unchecked indexing); a test runs at most 60 s and the gate's test steps at most 120 s (the case itself, 2 runs, ends within 60 s each in the runner: the report names the wall seconds of each run); a pool job ends after 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); a script that only measures or waits runs without the `slot` prefix; one integration-test binary per crate; an expensive product is made once, never per test; no Python in anything committed. New tests: 1 (under 1.5 CPU seconds alone; the report gives the time).

## Requirements

No host requirement closes; HOST-171 and HOST-215 (the memory budget and its charges) keep passing. None is pending for slice 19. No number of 340 to 349 is taken.

Writes: `crates/syntax/src/ast.rs` (`Stmt`, the boxed variants only), the files of `crates/syntax`, `crates/compiler` and `crates/swell` whose `match` on a boxed variant changes, `crates/compiler/src/resolve.rs` (`push_list`, `push_lexical_list` and the `Walk` variant of a cursor), `crates/swell/tests/budgets.rs` (one test at the end of the file), `crates/compiler/tests/sources/*.disasm` (only regenerated goldens). Order 1, built at the same time as the other four stories of order 1 (`story:optional-chain-evaluation-defect`, `story:function-declaration-named-like-a-destructured-parameter`, `story:string-length-limit-before-the-memory-budget`, `story:exclude-case-rule-line`), with no edge between them. Shared with order 1: `crates/compiler/src/resolve.rs` with `story:function-declaration-named-like-a-destructured-parameter` (different functions, as named). Not written: `conformance/`, `docs/`, `crates/test262`.

## Acceptance

The new test passes in both collection modes and fails on the base: `cargo nextest run --locked -p swell --test main -E 'test(/^budgets::/) | test(/^limits_scripts::/) | test(/^eval::/) | test(/^termination::/)'` and the same with `--features collect-every-safe-point`, each exits 0, and the count of `budgets::` tests is the base's plus 1 (24 on `ce8b09cb`); `cargo nextest run --locked -p swell-compiler` exits 0 with the goldens regenerated; `cargo nextest run --locked -p swell-syntax` exits 0. `slot task clippy` and `slot task forbid-unsafe-check` exit 0. The report gives `size_of::<StmtNode>()` before and after and the bytes per empty block (the floor and the peak) before and after.

test262, the part run (never the full run): with `CHECKOUT` the directory `.cache/test262/<commit of conformance/test262/PIN>`, `cat docs/plan/slice-19/story-a-script-of-millions-of-statements-fits-the-memory-budget.cases.txt docs/plan/slice-19/guard-statements.cases.txt | LC_ALL=C sort -u > .out/part.cases.txt` (the list is 1 case; the guard is the 250 cases outside slice 19 whose every run passes in the base run under `language/statements` `block`, `labeled` and `empty`, `language/block-scope` and `language/eval-code/indirect`; 251 cases, 485 runs over the base run), `sh docs/plan/slice-19/part.sh "$CHECKOUT" .out/test262-part .out/part.cases.txt`, then in the background `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part/runs.tsv > .out/test262-part/lines.txt` (one pool job; the report names its wall seconds and the printed twenty most expensive runs, where this case's steps are listed), and with the base run the coordinator made copied to `.out/test262-base/runs.tsv`: `sh docs/plan/slice-19/check.sh docs/plan/slice-19/story-a-script-of-millions-of-statements-fits-the-memory-budget.cases.txt .out/test262-base/runs.tsv .out/test262-part/runs.tsv` exits 0 (over the base run restricted to the part it exits 1, prints 2 lines `failing` with `case: Terminated(MemoryBudget)` and `passed 250 bound 250 B 250 F 1 R 1`); `awk -F'\t' '$5 == "Budget"' .out/test262-part/runs.tsv | wc -l` prints `0` (2 over the base run restricted to the part). A guard case that passed and fails is this story's to fix. On the join the coordinator's full run, made in parts, passes the same check over the whole run; a run that passed before and fails on the join goes back to the story whose merge the join added.

## Out of scope

A raise of `memory_bytes` or of any other limit of the runner's table; the nesting limits (`parser_nesting`, `frame_depth`); the `string_length` ordering (`story:string-length-limit-before-the-memory-budget`); an optimisation of code that the case does not reach; any other case of slice 19.

## As delivered

Delivered on 2026-11-30 by the unit `millions` (`impl/millions`, three commits `1c9335d2`,
`05505e15` and `04e5f0f3`, with two merges of the wave branch), read by one adversary pass
and by the coordinator.

- The fixes the story names (the boxed statement variants, the resolver's walk in place)
  did not bring the case under the budget. The peak was in two more walks that pushed one
  entry per statement of a list at once: `Checker::walk` of `crates/syntax/src/early.rs`
  and `Compiler::run` of `crates/compiler/src/lib.rs`. An extension added both files to
  the unit's writes; each now walks a flat list one statement at a time.
- The payloads of `Var` and `Switch` are not boxed: `Stmt` is 32 bytes with both inline,
  so boxing them makes the node no smaller than its 56 bytes.
- `crates/syntax/src/ast.rs` gains the public records `ForStmt`, `ForInStmt` and
  `TryStmt`; the variants `For`, `ForIn` and `Try` hold a box of them, `Continue` and
  `Break` hold an optional boxed name, `Labelled` a boxed name. The order of the variants
  is kept.
- `resolve_with` and `resolve_module_with` borrow the body for the resolver's lifetime
  (the cursors keep a slice of the tree). `Resolver::declaration` and the checker's
  `check_declarators` are new functions holding former match arms.
- `crates/swell/tests/proxy_shape_traps.rs`: the constant `THREE` has 40 keys per proxy.
- No golden file of the compiler changed.
- The floor of a flat list of empty blocks: 232 bytes per block before, 80 after
  (5,242,880 bytes for 65,535 blocks).
- A list of the same length nested in a block, a function body, an arrow body, a `case`
  clause, a static block or a `try` block still ends in the memory budget, as before the
  unit. It is the backlog draft
  `a-nested-statement-list-of-millions-of-statements-fits-the-memory-budget`.
- Tests: the flat-list case in `budgets::`, and 13 cases from the adversary pass in three
  `list_order` and `list_steps` files.
- The part run of the story, on `04e5f0f3`: `passed 251 bound 251 B 250 F 1 R 0`.
