---
format: aep.planning-md/3
id: review-result:adversary-close12-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit close12: no blocker, 3 notes, no case added (the unit changed no code)'
relations:
- reviews: story:slice-12-conformance-close
revision: 1
---
Adversary pass 1 on the unit close12 of wave big-3, on impl/close12 at ffa8c44e (the unit's work), 2026-11-29.
The adversary's own report follows as it was given.

unit: adversary pass 1 on close12 (slice-12-conformance-close), branch `impl/close12`, head `ffa8c44e` against base `ce8b09cb`
verdict: CONFIRMED (3 notes, no blocker)
cases: executed 0→0, red 0
origin: introduced 2 / pre-existing 0 / undecided 1
wrote-outside-worktree: 1 path (the directory `<scratch>/wave4/close12/adversary-1/`)
needs-coordinator: none

**1. `git --no-pager diff --stat` of the worktree**
It is empty. `git status --short` printed 0 lines, so I touched no file in the tree.

**2. Cases added**
None. The unit changed no code, so there was no case to write.

**3. Suite run**
None. No `slot` job and no `task` call. Everything was `sh`, `awk`, `grep` and `git` over files.

**4. Findings** (all cover head `ffa8c44e`)

- **F1** `docs/design/engine.md:4954`, note, origin introduced.
  - The sentence "The run before the close shows 12 cases of other slices that did not pass in every run at the start and pass in every run now" is false as worded.
  - Measured on `j.tsv`, cases not counted in slice 12 at the base that did not pass at the start and pass at the head: 1,283 (slice 11 1,271, slice 15 2, slice 19 10). Only the 12 in slices 15 and 19 are right.
  - Reached by: a reader of section 12. Nothing checks the text.
  - Fix: add "of slices delivered after 12".

- **F2** `docs/plan/slice-12/close-into-12.tsv`, note, origin introduced. Check (4) accepts these copies:
  - A line for a path that is in no run (`test/nope/does-not-exist.js`): exit 0.
  - A list cut to 9 of the 10 lines, with the 10th case still counted in 12 by its `dir` line: exit 0.
  - What does go red: a line for a failing case (`TypedArrayConstructors/BigInt64Array/constructor.js`, exit 1), a line for a case counted in 19 (`take-drop-throw-eagerly-on-non-integer.js`, exit 1), and a planted failed run of an incoming case (exit 1).
  - The fast gate never reads the file, and `lists.sh` is in no gate.
  - Over the head's run lines `lists.sh` exits 1 ("missing" 10, `slice 391 lists 381`). Over the base's it exits 0. `docs/plan/slice-11/lists.sh` over the head's run lines also exits 1, so this is the existing pattern.

- **F3** `.engineering/planning/story/slice-12-conformance-close.md`, acceptance `expected.txt` comparison, note, origin undecided. I did not run it against the base.
  - The `gone[$2+0]` clause drops the whole `test262-slice` lines of slices 15 and 19.
  - I lowered slice 19's passed count from 608 to 300 in a copy of `expected.txt`: it prints nothing. The same change to slice 18 prints 1 line.
  - Check (3) covers only runs that passed at the start, so a regression in a case of 15 or 19 that did not pass at the start is not seen.

**Commands run, with results** (scripts in the work directory)

- **Item 1, cases that come in.** Candidates are cases counted in slices 13 to 19 at the base that did not pass in every run at the start, pass in every run on the base and on the head, and have no feature or flag line of a slice after 12.
  - Candidates by my own script: 12. Cases that failed at the start in "any run" and in "every run" give the same 12.
  - Of these, 10 are the list's. All 10 have 0 of their runs passed at the start and all runs passed on base and head. Their runs on the head are 19, matching the text.
  - Column 2 of the list (the slice each leaves) matches the base slice for all 10. Column 4 matches the first failure at the start for all 10. Each column 3 line is in the block exactly once. The file is byte-sorted (`LC_ALL=C sort -c`).
  - The two left out are both the rule's. Both have a feature line of slice 15 in the block, so a `dir <file> 12` line would count them in 15, not 12.
    - `staging/sm/Iterator/prototype/take-drop-throw-eagerly-on-non-integer.js`: feature `iterator-helpers` (line `feature iterator-helpers 15`).
    - `language/statements/for-of/head-await-using-bound-names-in-stmt.js`: feature `explicit-resource-management` (line `feature explicit-resource-management 15`). Its start failure is "a module run is not made before slice 11", not a BigInt refusal. The case is named in the slice 11 paragraph (`engine.md:4927`).
  - Later-slice tokens: the 26 tokens of slices 13 and later in `later-parts.tsv` were searched in the 12 cases, `assert.js`, `sta.js` and `compareArray.js`. 0 hits, so the `typeof` guard question does not arise.
  - The 5 files of `test/staging/sm/BigInt/` are the whole directory (`find` gives 5 files).

- **Item 2, rule lines.** I resolved every case of the head's runs (44,812) from the block, `features:` and `flags:` with my own awk, `resolve.awk`.
  - 0 mismatches against the run slice, 0 ties of equal-length prefixes, 0 duplicate `dir` lines.
  - Counts per slice equal the table.
  - Each of the 6 new lines: 0 longer lines under its prefix, 1 equal (itself), and only shorter prefixes (`test/built-ins/=3`, `test/built-ins/Iterator/=15`, `test/staging/=19`).
  - `return-val.js` needs nothing of slice 15:
    - its four siblings under `Symbol.iterator/` (`is-function`, `length`, `name`, `prop-desc`) already passed at the start, so `%IteratorPrototype%[@@iterator]` exists without slice 15;
    - the case uses `Object.getPrototypeOf([][Symbol.iterator]())` and no `Iterator` global.

- **Item 3, `omit` lines.**
  - Format: `sections.rs` accepts `omit <anchor> <reason> <decision>` after a declared section. Both lines are four words after their `section` line.
  - Design: `docs/design/host-interface.md:164` and `:185` hold `bigint_bits`, and `:220` states the BigInt `RangeError` is a deviation of swell's own. `decision-3` is the same token as the existing `string-length-limit` and `parser-nesting-limit` lines.
  - `test262-check`: `sections.txt` is a source of the digest. I ran a copy of the `test262-sources` script of `taskfiles/test262.yml` (reads only, output to the work directory) on a clean tree: it gives `2da29c8f...7ac8`, equal to `expected.digest`.
  - `expected.txt` shows `sec-bigint-objects incomplete 77 77 1` and `sec-applystringornumericbinaryoperator ... 48 48 2`. So `sec-bigint-objects` goes from complete to incomplete with all 77 passing. That is by the rule ("complete" means no omission), and no document states a count of complete sections.

- **Item 4, numbers.** All stated numbers hold. Row sums come from the table and the block; the rest from the three sets of run lines.
  - Table rows 1 to 19: 44,931 cases, 85,794 runs. Block lines 1 to 19 give the same, and all 22 lines give 53,801 / 103,360.
  - Run lines hold 44,812 cases and 85,556 runs. The difference is 119 cases and 238 runs, which equals the slice 14 excluded and refused cases (112 + 7, doubled for runs).
  - Slice 12: 391 cases, 779 runs, all passed. Before the close: 381 cases, 760 runs. Slice 15: 1,094 → 1,093 cases, 2,170 → 2,168 runs. Slice 19: 1,072 → 1,063 cases, 1,994 → 1,977 runs.
  - Passing cases at the base and after: slice 15 87 → 86, slice 19 617 → 608.
  - 342 of 381 failed at the start, none passed in any run. 71,670 runs passed at the start and 0 fail now, nor at the base.
  - `moves.tsv` has 64 lines to 12 (from 2: 2, 3: 3, 4: 1, 6: 16, 9: 22, 10: 20). Evidence tokens: `0n` 14, `1n` 19, `42n` 3, `2n` 9, `4n` 11, which is 56, plus `BigInt` 8. `later-parts.tsv` has 5 tokens of slice 12.
  - The 4 `import-attributes` cases give 8 runs, all passed. `close-later.tsv` is empty.
  - `git grep 'before slice 12' -- crates` and `refused("BigInt literal"` print nothing.
  - `aa906455` is an ancestor of `ce8b09cb`; the code between them is unchanged, only `expected.*` and the website data differ.
  - The added lines hold no home path, private name or session decision number. The only matches of my pattern list were "wave branch" (precedent at lines 4695, 4793, 4881) and `story:` ids (precedent).
  - Only F1 is wrong in the text.

- **Item 5, negative cases.**
  - Slice 12 has 39 cases with `negative:` (all `phase: parse`, `type: SyntaxError`). I read the first-run message of all 39.
  - The messages are lexer errors (numeric separator or identifier start after a literal). I read the source of 8 of them. The `1__0123456789n` and `0_0123456789n` cases agree with their lexer message.
  - No passing run of slice 12 carries a refusal of a later slice.
  - Over all slices, 8 passing runs have a refusal-like message: slice 11, `module-code/import-attributes/import-attribute-*`. They are `negative: phase: resolution` cases, so that is the case's own error. Not slice 12's.

- **Item 6, BigInt cases failing outside slice 12.**
  - 6,089 cases of slices 13 to 19 fail on the head. 952 have BigInt in the path or in `features:`. All 952 fail first on a later part:
    - typed arrays, 758 + 59 on `FloatNArray` (testTypedArray.js); `ArrayBuffer` 50 + 1; `DataView` 16; `BigInt64Array`, `BigUint64Array` and similar 13 + 11 + 11 + 2 + 1 + 1 + 1 + 4;
    - `Atomics` 18, `SharedArrayBuffer` 2;
    - `Int32Array` 2 (Map and Set cases in slice 16);
    - `escape` and `unescape`, 1 + 1 (slice 18).
  - A wider source scan (BigInt word or `\d+n` literal) adds 171 cases. Their first failures are typed arrays, `Iterator`, `Atomics` and `ArrayBuffer` again. The 5 "the value is not a function" cases are all Iterator helpers (slice 15).
  - No first failure on behaviour that slice 12 delivers. The first failure hides what comes after it, so behaviour after a missing global is untested here. `annexB/escape/argument_bigint.js` and `unescape/argument_bigint.js` (slice 18) are the two cases to read once `escape` exists.

- **Item 7, red checks, on copies in `adversary-1/plant/`.**
  - Clean head: check (1) prints 0, check (3) prints 0, check (4) exits 0.
  - One slice-12 run set to Failed on a case that passed at the start (`literals/bigint/binary-invalid-digit.js`): check (1) prints 1 and check (3) prints 1. Check (4) stays 0 because the case is not on the list.
  - The same on an incoming case (`staging/sm/BigInt/mod.js`): check (1) prints 1 and check (4) exits 1.
  - A list line for a failing case: check (4) exits 1. A list line for a case counted in 19: check (4) exits 1.
  - A defect none of the checks sees: a list line for a path in no run (F2).
  - The fast gate (`test262-check`) reads no run line, so it stays green in all these cases. Only the acceptance checks and the slow lane see them.

**5. Attacked and could not break**
- The 10 cases in the list and the 2 left out follow the rule, with no extra and no missing case.
- The 6 `dir` lines (no shadow, no tie, correct resolution).
- The `omit` format, its design anchor, and the digest.
- Every number of the added lines except the F1 sentence.
- The 39 negative cases of slice 12.
- No privacy leak in the added lines.

**6. Paths written outside the worktree**
`<scratch>/wave4/close12/adversary-1/` (my scripts, the per-case tables, and the `plant/` and `dg/` copies). Nothing else.

```findings
- file: docs/design/engine.md
  line: 4954
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'the sentence "12 cases of other slices that did not pass in every run at the start and pass in every run now" is false as worded (1,283 cases of other slices do, 1,271 of them slice 11) and holds only for slices delivered after 12'
- file: docs/plan/slice-12/close-into-12.tsv
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'acceptance check (4) over the list exits 0 for a line naming a path that is in no run and for a list cut to 9 of the 10 lines, and no gate step reads the file'
- file: .engineering/planning/story/slice-12-conformance-close.md
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: undecided
  message: 'the expected.txt comparison of the acceptance skips the whole slice lines of 15 and 19, so slice 19 passing 300 cases instead of 608 prints nothing; that is the story own design and check (3) covers only runs that passed at the start'
```
