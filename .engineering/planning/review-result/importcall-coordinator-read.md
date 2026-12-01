---
format: aep.planning-md/3
id: review-result:importcall-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit importcall after two adversary passes: ready to merge'
relations:
- reviews: story:import-call-and-import-meta-syntax
revision: 1
---
Coordinator's read of the unit `importcall` (`story:import-call-and-import-meta-syntax`,
wave big-3, slice 11, order 2) after two adversary passes and three corrections,
2026-11-28. Verdict: ready to merge into the wave branch.

What the unit is. The parser reads `import(...)` and `import.meta` whole:
`Expr::ImportCall` with its specifier and optional options, and `Expr::ImportMeta`. Their
errors are answered as the pinned draft gives them: no argument, a spread argument, a third
argument, `new import(...)`, `import` or `meta` written with an escape, `import.meta`
outside the Module goal, and neither as a target of an assignment, an update, a for-in/of
head or a destructuring pattern. Both are held until the stories that run them (`dynamic
import` until `story:dynamic-import`, `import.meta` until `story:import-meta`); no refusal
site of slice 11 is left in `crates/syntax/src`.

The branch `impl/importcall`, base `05f2ea63`, head `ba00e109`, four commits:

- `ad9f8295`, the unit's work: 20 files, 469 lines added and 21 removed; under
  `crates/syntax/src` and `crates/compiler/src` 194 lines added and 19 removed in 8 files.
- `a8f2be9e`, correction 0: two test files outside the story's writes joined the unit by
  the coordinator's ruling. In `crates/syntax/tests/modules.rs` the test
  `export_and_import_in_a_script_are_syntax_errors` asserted the refusal of `import.meta`
  in a Script, which is now the early error; in `crates/syntax/tests/sources.rs` the stack
  test gained the nesting kind `import_call`.
- `fffefe01`, correction 1: the 5 cases of pass 1 taken into the tests, two tests of the
  unit's own, and two comments.
- `ba00e109`, correction 2: the case of pass 2 taken into the tests and two comments.

Read by the coordinator: the whole diff of `parser/expression.rs`, `parser/mod.rs` and
`parser/statement.rs` against the base. After `ad9f8295` no library line changed but
comments (`git diff --stat ad9f8295..ba00e109 -- crates/syntax/src crates/compiler/src`).

Pass 1 (on `a8f2be9e`): green, 5 cases, none failing, 6 findings. What stood: the parser's
answer on 162 sources in both goals against the productions of the pinned draft, eval code
with every context flag, the parameters and the body of a `Function`; a hold lands at the
first held construct in the source and an error before or after it wins; the 291 runs of
the 152 cases of the story's list pass, and 20 of them read against the message and its
position fail on their own construct; cost grows linearly to 100,000 statements and to
10,000 nested calls; no `unwrap`, `expect`, panic or unchecked index in the 180 library
lines read; a held source never reaches the compiler, so the compiler's two arms are not
reached. What was found: five mutants that every test of the unit let pass (the hold of
`import()` in a module, the second argument dropped from the walk of the tree, `in`
refused inside either argument, the depth level not given back, the depth entry dropped),
and two comments that said `HOLDS` is empty. Taken with correction 1.

Pass 2 (on `fffefe01`): green, 2 cases, none failing, 2 notes. The 6 findings of pass 1 are
closed; the 5 cases were taken over with no assertion changed; 13 mutants each fail a test,
7 of them new (the four entries of a dynamic function, `Parser::import_meta`, the check
after `new`). A probe in the engine read that `eval`, an indirect `eval`, `Function` and
`new Function` with a held `import()` each throw a `SyntaxError` the script catches and
count one refusal, and that `import.meta` there throws "import.meta outside a module" and
counts none. The probe is not taken into the tests: the hold it reads is lifted by
`story:dynamic-import`, inside this slice. The notes: a comment of correction 1 said a
Script can hold `import.meta` (corrected in correction 2), and the depth entry of
`import_call` is not needed for the stack bound.

On that entry, the coordinator's ruling: it stays. One level of `import(` enters the depth
counter 7 times and one level of a call 6 times, so at `parser_nesting` 100 a nest of
`import(` is admitted to 12 levels and a nest of calls to 14. The adversary measured 1,008
bytes of stack for a level of `import(` and 864 for a level of a call in the dev profile:
144 bytes per counted entry for both, where the bound allows 224. The entry makes the
counter follow the stack at the same rate for both forms; without it a level of `import(`
would use 168 bytes per entry. Two tests hold the counts
(`import_call_nesting_is_refused_at_its_depth` and the mixed nest of pass 2).

The readings, on the build node, from the unit's and the adversary's runs:

- `swell-syntax --lib --test main`: 134 tests on the base, 148 on the head, all passed;
  `swell-compiler` 25 passed. No new test takes over 0.04 s.
- The part run of the story, run twice (by the unit on `ad9f8295`, by the adversary on
  `a8f2be9e`): `passed 1137 bound 1137 B 1007 F 130 R 0` and `test262-slice 11 152 291 0 0
  152 152 0 0`. No library line changed after.
- The stack test's three parts of the kind `import_call` pass at the gate's count of 2,500
  and at the full count of 7,500.
- `cargo fmt --all --check`, `task clippy` and the check of the generated `tests/main.rs`
  exit 0 on the head.

What the read leaves open. The gate and the whole test262 run are read on the wave branch
after the merge. The other unit of this order writes `crates/compiler/src/resolve.rs` too;
a trial merge of the two branches has no conflict. The story's body gains a section on
what was delivered.

```findings
[]
```
