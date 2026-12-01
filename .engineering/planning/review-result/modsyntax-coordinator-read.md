---
format: aep.planning-md/3
id: review-result:modsyntax-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit modsyntax after two adversary passes: ready to merge'
relations:
- reviews: story:module-syntax-and-early-errors
revision: 1
---
Coordinator's read of the unit `modsyntax` (`story:module-syntax-and-early-errors`, wave
big-3, slice 11, order 1) after two adversary passes and three corrections, 2026-11-28.
Verdict: ready to merge into the wave branch.

What the unit is. `swell_syntax::parse_module` and `parse_module_with` parse the Module
goal: strict code, every form of import and export declaration, `with` attributes, string
export names, the lists of ParseModule, the flag for a top-level `await` and the module
early errors. An import or export declaration in a Script is a `SyntaxError` of the grammar
and no longer a refusal. A namespace import, `export * as` and a top-level `await` are held
until their stories; `import()` and `import.meta` stay refused.

The branch `impl/modsyntax`, base `191775ed`, head `e70216ea`, four commits:

- `c0c5dcc8`, the unit's work: 19 files under `crates/syntax/`, 2,619 lines added.
- `34f8fde6`, correction 0: `crates/compiler/tests/compile.rs` reads a held source named
  `module-*` in the Module goal. The story's scope did not list the file; the test
  `held_sources_compile_once_nothing_in_them_is_held` reads every held source and failed on
  the three new ones (1 of 25 tests of `swell-compiler`). The file joined the unit's writes
  by the coordinator's ruling.
- `d35d8ea7` and `e70216ea`, corrections 1 and 2: the cases of the two passes taken into
  the tests, 1,455 lines in `crates/syntax/tests/modules.rs` and in the test module of
  `crates/syntax/src/parser/module.rs`. Read: every hunk of the two commits in
  `parser/module.rs` starts after line 808, where `#[cfg(test)]` stands; no library line
  changed after `c0c5dcc8`.

Pass 1 (on `34f8fde6`): green, 19 cases, none failing, 4 findings. What stood: the entries
of every form against the tables of the pinned draft; the early errors, each with an
accepted neighbour; the Script goal; an error wins over a held construct and the first held
construct in the source is answered; no Script reaches the empty binding name; cost grows
linearly up to 100,000 imports, specifiers, exports and attributes; no `unwrap`, `expect`,
panic or unchecked index in the library code of the diff; each of the unit's 17 tests fails
under a mutant aimed at it. On the two places where the unit left the story's text, the
pinned draft is on the unit's side: WithClauseToAttributes sorts the attributes by key, and
ParseModule makes the re-export of an imported namespace an indirect entry. What was
found: three mutants that every test of the unit let pass (the import name of a re-exported
namespace, the two checks of `export * as`, the legacy octal escape in a module specifier),
taken with correction 1, and a note for `story:module-code-compiles`.

Pass 2 (on `d35d8ea7`): green, 7 cases, none failing, 7 findings. The correction dropped
and loosened nothing (the committed cases compared with the adversary's copies), and the
three mutants each fail a named test. Names compare after their escapes are read; an
interrupt at every poll and a budget stop at 20 limits per module end seven large modules
with the stop and nothing held; the part run reads what the unit read. What was found: four
mutants in the tree behind the holds that no committed test caught (the flag of a top-level
`await`, the `with` clause of `export * as`, the position of the two held refusals), taken
with correction 2 through two library cases that read the module as lifting a hold leaves
it; and three places where `Module::scope` differs from the draft's lists of a module
(top-level function names among the var names, no import binding, no `*default*` binding of
a default expression or a nameless default declaration). The compiler can make each from
the tree as it stands; they are in the brief of `story:module-code-compiles`, with a test
for each.

The readings, on the build node, from the unit's and the adversary's runs:

- `swell-syntax`: `--lib --test main` 91 tests on the base (80 and 11), 134 on the head
  (118 and 16), all passed; `swell-compiler` 25 passed.
- The 43 new tests take 1.647 CPU seconds together (0.028, 0.404 and 1.215 by commit); the
  longest is `a_budget_stop_ends_a_large_module_parse_with_the_stop` at 0.752.
- The part run of the story, run twice (by the unit on `c0c5dcc8`, by the adversary on
  `d35d8ea7`): `passed 988 bound 988 B 986 F 2 R 0` and `test262-slice 11 3 6 0 0 3 3 0 0`.
  The two cases under F are `test/language/global-code/export.js` and `import.js`: they
  failed on the base by the refusal and pass on the head.
- `cargo fmt --all --check`, `task clippy` and the check of the generated `tests/main.rs`
  exit 0 on the head.

What the read leaves open. The gate and the whole test262 run are read on the wave branch
after the merge. `conformance/test262/later-parts.tsv` still names the old refusal messages
of `import` and `export`; the file is `story:slice-11-conformance-close`'s. The story's
body gains a section on what was delivered.

```findings
[]
```
