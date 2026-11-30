---
format: aep.planning-md/3
id: story:a-yield-or-await-label-before-a-function-declaration-is-an-early-error
kind: story
status: draft
title: A yield or await label before a function declaration is an early error
summary: After slice 18 the parser drops the label of a labelled function declaration, and with it the checks of a yield label in a generator body and an await label in an async body. Backlog.
revision: 1
---
## Context

Found by the plan critics of slice 18 (wave big-4) on 2026-11-29, in the story
`story:annexb-if-and-labelled-functions`.

- That story lets the parser read a labelled function declaration in non-strict code
  (`L: function f() {}`) and drops the label node of it. The check of a duplicate label
  is done in the parser by the story itself.
- With the node, two early checks of the walk over labels are lost for this form: a
  label named `yield` in the body of a generator, and a label named `await` in the body
  of an async function. `yield: function f() {}` inside a generator and `await: function
  f() {}` inside an async function are then accepted, where the draft owes a
  `SyntaxError`.
- No case of the pinned checkout of test262 depends on either check.

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered.

## Change

To be written when the story is planned. The direction: the place of the parser that
drops the label of a labelled function declaration (`crates/syntax/src/parser/
statement.rs`) applies the two checks of the label walk (`crates/syntax/src/early.rs`)
before it drops the node, or keeps the node for the walk.

## Acceptance

To be written when the story is planned. At least: both sources are a `SyntaxError` in
non-strict code, each with a test of the parser; a label named `yield` or `await` before a
function declaration outside a generator and an async body still parses; no run of slice
18 that passed fails.
