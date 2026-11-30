---
format: aep.planning-md/3
id: review-result:htmlcomm-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit htmlcomm after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:annexb-html-like-comments
revision: 1
---
Coordinator's read of the unit `htmlcomm` (`story:annexb-html-like-comments`, wave
big-4, slice 18) after one adversary pass and one correction, 2026-11-30. Verdict: ready
to merge into the wave branch.

What the unit is. The lexer of `swell-syntax` reads the HTML-like comments of Annex B
(`#sec-html-like-comments`) as trivia of the Script goal: `<!--` anywhere a comment may
start, and `-->` where only white space and comments precede it on its line, each up to
the line terminator, polled per code unit as a `//` comment is. The Module goal has
none and lexes both as the punctuators they are. The refusal "HTML-like comment is not
supported before slice 18" is gone; the tests and fixtures that used it as their
example of a refused construct now use a function declaration as an `if` clause, which
is refused in non-strict code only. Two commits on the base `c4a79e4a`: `ce904924` and
`a618e4d9` (the correction). 26 files, 701 added lines, 22 changed lines in
`crates/syntax/src/lexer.rs`, no other source file of the engine.

Pass 1 (on `ce904924`): one blocker, two mutants that passed the unit's tests, one note.

- Blocker: a test of the conformance target (`conformance/ess/src/target.rs`,
  `a_construct_the_parser_refuses_until_a_later_slice_is_unsupported_not_parse_failed`)
  still parsed `<!--` and expected the refusal. The gate's step `conform-engine` runs
  it; the story neither wrote nor ran that directory.
- About 75 sources of the open and the close comment (ASI, CR LF, U+2028 and U+2029, a
  hashbang, a multi-line comment before `-->`, `--->`, `-- >`, `<!-` and `<!--` at the
  end of the input), the re-scan of a regular expression and a template, `eval` in both
  modes, the parts of `Function`, the Module goal, and the line and column of an error
  after comment lines gave what the grammar gives.
- Of eight mutants two passed the unit's tests: the poll (`tick`) removed from the
  comment loop, and a comment that also takes its line terminator (ASI over a comment
  line lost).
- Note: no refusal that strict code reaches is left; the fixtures of the refused tree
  run once each (`noStrict`). The story that removes the last refusal replaces them,
  the tests of `crates/test262/tests/run.rs` and the source of the target's test.
- Correction (`a618e4d9`): the target's test parses `if (a) function f() {}` and
  expects "function declaration as an if clause is not supported before slice 18";
  `crates/test262/tests/parts.rs` expects `test262-refused 3`; the pass's cases are the
  unit's (`crates/syntax/tests/html_comments.rs`, 11 tests;
  `crates/swell/tests/html_comments.rs`, 4 tests; two language scripts); each of the
  two mutants fails a test, shown once; the step sweep runs four limits and takes 0.61
  s. `swell-syntax` runs 162 tests, `swell-test262` 87, 0 failed; `conform-engine`:
  39 passed, `60 scenarios: 24 passed, 0 failed, 0 error, 36 unsupported`.

Read by the coordinator on `a618e4d9`: the diff of `lexer.rs` (the flag `at_start`, the
comment loop, the module doc, the refusal's helper removed), the diff of the correction
outside the tests (the target's test and the count in `parts.rs`), the reports. One
point differs from the story's text and stands: `parse_module` of `a <!-- x` is no
SyntaxError, it is the expression `a < !--x`.

The part run of the story on `a618e4d9`: `passed 16 bound 16 B 2 F 14 R 0`; the guard
list: `passed 1798 bound 1798 B 1798 F 0 R 0`. Not run by the coordinator: the gate and
the full run.
