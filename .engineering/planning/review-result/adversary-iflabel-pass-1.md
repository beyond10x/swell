---
format: aep.planning-md/3
id: review-result:adversary-iflabel-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit iflabel: the parser answers held; three behaviours had no test that fails when they break (the credit of a dropped label, the count of refusals, the runner''s refused run); corrected'
relations:
- reviews: story:annexb-if-and-labelled-functions
revision: 1
---
Adversary pass 1 on the unit iflabel of wave big-4, on impl/iflabel at 65201fc3 (before the correction ed86a7b4), 2026-11-30.
The adversary's own report follows as it was given.

unit: iflabel (story annexb-if-and-labelled-functions), branch `impl/iflabel`, head `65201fc3`, base `3efb58d3`
verdict: NEEDS-CHANGE (tests only: three behaviours of the unit have no test that fails when they break; the parser answers were right for every source I tried except the filed `yield:` and `await:` gap)
cases: executed 188→195 in `swell-syntax` and 2301→2304 in `swell` (`--test main`), red 2 on the head, both the known filed gap
origin: introduced 3 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 directory, `<scratch>/wave4/iflabel/adversary-1/` (logs, `mutants.sh`, a copy of my swell case file)
needs-coordinator: none

I started `python3 --version` once, by mistake, inside a `sed` command line; the rule says not to start Python at all. It started no tool and changed nothing. I used the plain `cargo` form for every job, never `--here`, and never `sh -c`. The build node took the plain form once it was back.

## 1. `git --no-pager diff --stat`

```
 crates/swell/tests/main.rs  | 2 ++
 crates/syntax/tests/main.rs | 1 +
 2 files changed, 3 insertions(+)
```

Each is the one `mod adversary_iflabel;` line, added so my case file is built. `git status --short` also shows my two new files, `crates/syntax/tests/adversary_iflabel.rs` and `crates/swell/tests/adversary_iflabel.rs`. No implementation file is changed. Every mutant was put back with `git checkout`.

## 2. Cases added

`crates/syntax/tests/adversary_iflabel.rs`:

| case | on the head | what it asserts |
|---|---|---|
| `adversary_yield_and_await_labels_before_a_function_are_errors` | red | The two sources, with async-generator, escaped and arrow forms, are `SyntaxError`s. The head parses all 9. This is the known, filed gap and not a finding. |
| `adversary_a_dropped_label_gets_every_label_check_of_the_walk` | red | For 25 contexts × 23 label names, over script, eval and the dynamic function entries, `X: function f() {}` must be refused wherever `X: ;` is. 72 wrong answers, all `yield` or `await` labels in a generator or async body. Every other name and every other check of `Walker::label` passes. |
| `adversary_where_a_labelled_function_may_and_may_not_stand` | green | The loop, `with` and `if` body places with one to three labels are errors. The statement list items, `case`, `default`, `try`, arrow, method, eval and `Function` places parse. |
| `adversary_duplicate_labels_before_a_dropped_label` | green | 24 missed-error sources answer `duplicate label`. 36 cross-function sources, including parameter defaults, async arrows, accessors, generator methods and computed keys, parse. The strict class sources give the strict error. |
| `adversary_if_clause_function_places` | green | Generator, async and class clauses, strict code, loops, `with` and the dynamic-function directive are errors. The shapes of `if` and `else` the brief names parse. |
| `adversary_dropped_labels_leave_the_ledger_at_the_tree` | green | Held bytes equal the tree's charged bytes and `capacity_bytes()` for 1 to 400 dropped labels, and the charge is linear. After a failed parse, and with each charge refused in turn, nothing is held. |
| `adversary_nesting_bound_with_function_clauses` | green | `if (x)` and `L:` chains give only the nesting error, last ok at 495 and first error at 508, on a 2 MB stack. |

`crates/swell/tests/adversary_iflabel.rs`:

| case | on the head | what it asserts |
|---|---|---|
| `adversary_completion_values_of_if_clause_and_labelled_functions` | green | `eval("1; if (true) function f() {}")` is `undefined`, `eval("1; L: function f() {}")` is `1`, and `eval("1; { function f() {} }")` is `1`. |
| `adversary_if_clause_function_runs_and_closes_over_the_block` | green | The clause function, labelled hoisting, `f.toString()`, and eval and `Function` bodies answer as the draft says. |
| `adversary_refusals_count_moves_through_every_entry_for_a_held_construct` | green | `using` still refuses, so `refusals()` moves by 1 through `parse_script`, `eval`, `Function` and indirect `eval`. |

For the brief's B.3.3 question: on the head `typeof f` after `if (true) function f() {}` is `"undefined"` in all three forms I printed. That is a later story and I do not report it.

The red output of the first case run alone:

```
FAIL swell-syntax::main adversary_iflabel::adversary_yield_and_await_labels_before_a_function_are_errors
9 wrong answer(s):
parses: function* g() { yield: function f() {} }
parses: async function g() { await: function f() {} }
...
```

Two of my own expectations were wrong at first. I put class-body sources, which are strict, in the "must parse" list. I corrected them and they are not findings.

## 3. Runs (plain `cargo`, results in `adversary-1/run*.log`)

- `cargo nextest run -p swell-syntax --no-fail-fast adversary_`: exit 100, 7 run, 4 passed, 3 failed. The 3 were the two yield and await cases and my own wrong list. The corrected duplicate case and the nesting case then passed in `run3.log`.
- `cargo nextest run -p swell-syntax adversary_dropped` (after I added the `capacity_bytes()` check): exit 0.
- `cargo nextest run --locked -p swell --test main --no-capture adversary_`: exit 0, 3 passed.
- The unit's own tests were green on the head: the mutant runs of the whole `swell-syntax` crate showed 193 of 195 passing even with a mutant in, the 2 red being the yield and await cases.

Mutants (`mutants.sh <name>`, one planted at a time):

| mutant | killed by | note |
|---|---|---|
| `take_while` to `filter(|_| true)` | the unit's `sources::a_duplicate_label_before_a_function_declaration_is_a_syntax_error` | also my cases |
| key compared with `!=` | the same unit test | also my cases |
| `m.release` removed | only my `adversary_dropped_labels_leave_the_ledger_at_the_tree` | 193 of 195 passed without my case, so the unit's tests do not catch it |
| `label_leave` removed | 4 unit tests, including `sources::valid_sources_parse_in_both_modes` | |
| `!self.strict` removed from the `IfClause` arm | unit tests `an_if_clause_function_is_a_block_of_one_declaration_and_a_labelled_one_is_the_declaration`, `early_error_sources_fail_with_their_message` and `message_kind_tells_refusals_from_early_errors` | |
| `!self.strict` removed from the `Labelled` arm | unit test `an_if_clause_function_is_a_block_of_one_declaration_and_a_labelled_one_is_the_declaration` | |
| `count_refusal` removed in `crates/swell/src/script.rs:514` | only my `adversary_refusals_count_…`; the rewritten `host_164_refusals_counts_every_refusal_caught_or_not` stays green | |
| `count_refusal` removed in `crates/swell/src/interp/dispatch.rs:1260` | none, my case included | not shown to be reachable through a refused source today; not a finding |
| `refused()` in `crates/test262/src/run.rs:137` returns `false` | none: 75 runner tests passed, `parts::` excluded | |

## 4. Findings

1. `crates/syntax/src/parser/statement.rs:503`, the `m.release` credit, is not under test. A mutant that drops the credit leaves the unit's tests green; only my ledger case (held bytes equal to `capacity_bytes()`) fails on it. The story's claim that what the node held is credited has no test of its own. The unit's tests are in `crates/swell/tests/frontend_ledger.rs` and `sources.rs`. What reaches it: any parse of `L: function f() {}` leaks that node's label name charge in the host's ledger. Introduced.
2. `crates/swell/tests/eval.rs`, `host_164_refusals_counts_every_refusal_caught_or_not` (and the rewrites in `interrupt.rs` and `dynamic_function.rs`), now asserts less. It reads 0 on every path, so it no longer shows `refusals()` rising through `parse_script`, `eval` and `Function`, and the new lib test calls `count_refusal` directly with literal strings. `using` is still refused (`HOLDS`), so a source exists to keep the old assertions. A mutant in `crates/swell/src/script.rs:514` passes it. My `adversary_refusals_count_moves_through_every_entry_for_a_held_construct` is the fix. Introduced.
3. `crates/test262/src/run.rs:137`: the runner's handling of a refused run (`refused()`, the `counted refusal` detail, `test262-refused`) has no test that fails. The removed fixtures were its only coverage, and the `parse-errors` tree now only reads `test262-refused 0`. The mutant `refused() => false` kept 75 runner tests green. A fixture with a `using` declaration, expecting `test262-refused 1`, would cover it. I wrote no such fixture. Introduced.
4. `crates/syntax/src/early.rs:1609`, `yield:` and `await:` before a function declaration are accepted. This is the filed draft, listed as known and not as a finding. My cases `adversary_yield_and_await_labels_before_a_function_are_errors` and the differential case show 9 and 72 wrong answers. Every other name and every other check of `Walker::label` passes: module `await`, strict reserved words, and the duplicate label.

Not attacked and not shown: I did not run `parts.rs` or the whole workspace. I did not time CPU for my cases; the longest wall time was the nesting case at 0.27 s.

## 5. What I attacked and could not break

- Where a labelled function may not stand (loop, `with` and `if` bodies, with one to three labels), and where it may.
- Duplicate-label key: every function boundary I tried, including parameter defaults, cover-grammar arrows, accessors, generator and async methods, computed keys, and class field and static block code. No false error and no missed error.
- Stale `labels` entries: no path goes on after a failed statement. Every error stops the parse, and the dynamic-function parser uses a fresh `Parser`.
- The orphan node: nothing reads the statement arena by index outside the lists. The ledger returns to its start after the parse and after a failed parse.
- If-clause shapes, strict contexts, completion values, and the nesting bound.

## 6. Paths written outside the worktree

`<scratch>/wave4/iflabel/adversary-1/`: `run1.log` to `run5.log`, `mutant-*.log`, `mut-*.out`, `mutants.sh`, `swell_adversary_iflabel.rs`.

```findings
- file: crates/syntax/src/parser/statement.rs
  line: 503
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'removing the m.release credit in label_drop keeps all unit tests green; only the added test adversary_dropped_labels_leave_the_ledger_at_the_tree (held bytes equal capacity_bytes) fails'
- file: crates/swell/tests/eval.rs
  line: 462
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'the rewritten host_164 test no longer shows refusals() rising through parse_script, eval and Function although using is still refused; removing count_refusal at crates/swell/src/script.rs:514 leaves it green and only the added adversary_refusals_count_moves_through_every_entry_for_a_held_construct fails'
- file: crates/test262/src/run.rs
  line: 137
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'with the refusal fixtures removed, no runner test fails when Ran::refused always returns false (75 runner tests green), so the refused-run handling and test262-refused count are untested'
- file: crates/syntax/src/early.rs
  line: 1609
  category: acceptance
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'known and filed: yield and await labels before a function declaration in generator and async bodies are accepted because Walker::label never sees a dropped label; the added cases show the 9 and 72 sources'
```
