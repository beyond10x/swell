---
format: aep.planning-md/3
id: story:the-shell-tells-a-limit-error-from-a-script-error-with-its-words
kind: story
status: draft
title: The command-line host tells a limit's error from a script's error with its words
summary: The shell reads the depth-limit status from the kind and message of an uncaught error, so a script that throws an error with a limit's words exits 5. Backlog, found by the adversary of the command-line loader unit of wave big-3.
revision: 1
---
## Context

Found by the adversary of `story:cli-module-loader` (wave big-3, slice 11) on 2026-11-29,
in its second pass, on the unit's branch cut from `wave/big-3` at `5f09f906`.

- The command-line host answers exit status 5 for a depth limit. For an uncaught throw
  it reads the limit from the error's kind and message (`uncaught` of
  `crates/cli/src/shell.rs`): a `RangeError` whose message is the one of `frame_depth`
  or `reentry_depth`, and, since that unit, a `SyntaxError` whose message without its
  position is the one of `parser_nesting`.
- So a script that throws `new RangeError('frame_depth exceeded')` itself exits 5, on
  the base already, and one that throws a `SyntaxError` with the words of the nesting
  message exits 5 since the unit. No limit was reached in either run.
- The unit's page and usage text say that the status is read from the kind and the
  message. Two tests of the crate hold what the shell does today.

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered.

## Change

To be written when the story is planned. The direction: the engine tells the host that
an error it made is a limit's error, by a reading of the host interface on the error
(a field of the error's summary, or a kind of its own), which a script cannot set; the
shell reads that and no message. A new public name of the host interface gets its
requirement and its line of the surface list.

## Acceptance

To be written when the story is planned. At least: a script that throws an error with a
limit's words exits 1; each limit still exits 5 (a deep recursion, a re-entry, a nesting
error of a script, of `eval`, of `Function` and of an imported file); the two tests that
hold today's reading change with it; the page and the usage text say what the binary
does.
