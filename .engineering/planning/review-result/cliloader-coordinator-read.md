---
format: aep.planning-md/3
id: review-result:cliloader-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit cliloader after two adversary passes: ready to merge'
relations:
- reviews: story:cli-module-loader
revision: 1
---
Coordinator's read of the unit `cliloader` (`story:cli-module-loader`, wave big-3, slice
11, order 7) after two adversary passes and two corrections, 2026-11-29. Verdict: ready to
merge into the wave branch.

What the unit is. `swell --module <file>`: the command-line host runs a module file and
its static imports from disk. A load hook in `crates/cli/src/shell.rs` resolves a `./` or
`../` specifier against the directory of the importing module's file, whose canonical
path is the module's [[HostDefined]], loads each file once a run and finishes every
static load inside the hook; `run` of a module goes through `parse_module`,
`load_requested_modules`, `link`, `evaluate_module` and the checkpoints. The flag and its
refusals are in `args.rs` and `main.rs`, the page is `website/docs/embedding.md`.

The branch `impl/cliloader`, base `5f09f906`, head `b6b05c42`, three commits; 18 files,
2,046 lines added and 55 removed; `shell.rs` of the host 577 lines, the test file 1,888
with 84 tests (16 on the base), 13 fixture files:

- `6de5f28e`, the unit's work (18 files, 504 lines added and 41 removed; 12 new tests).
- `5c025f31`, correction 1 (4 files, 1,081 lines added and 24 removed).
- `b6b05c42`, correction 2 (4 files, 528 lines added and 57 removed).

Before the unit started, a ruling departed from the story: the shell lists no supported
import attribute, so a static import with `with { type: "json" }` is refused by the
engine with a `SyntaxError` before the hook (HOST-58) and does not stay pending; the hook
keeps a request only when it is dynamic. Pass 1 confirmed the ruling against the engine.

Pass 1 (on `6de5f28e`): red, 39 cases added, 4 failing, 9 findings (8 of the unit, 1
older), 8 mutants planted of which 3 passed the unit's 12 tests. What failed: an imported
file nested deeper than `--nesting` exited 1 where the usage text names 5; an import of a
FIFO blocked in the read and `--timeout` did not end the run; a specifier with a lone
surrogate was converted lossily and loaded the file named U+FFFD; an import of
`/dev/zero` was read without a bound from `--memory`. The three mutants: a rejected
evaluation that exits 0, the root's path as given, the parse error of an import dropped.
Two sentences of the page were wrong for imports. What held: one module per file for a
self-import, five spellings of one path, links and the root reached again, each body run
once with a collection at every safe point; the print order of top-level `await`; an
`import()` staying pending from a dependency, eval code, a promise job and a script
file; every limit with its status in a module run.

Rulings of correction 1, which the unit built in `5c025f31`:

- The parse error of `parser_nesting` is a depth limit wherever it ends a run: `uncaught`
  answers 5 for a `SyntaxError` with that message, as it did for the `RangeError` of
  `frame_depth`. An uncaught nesting error of `eval` in a script file exited 1 on the
  base and exits 5 now.
- The statuses of an imported file stay the story's: a file that cannot be loaded
  rejects with a `TypeError`, one that does not parse with its first `SyntaxError`, and
  the run exits 1. Statuses 2 and 64 are of the file the command line names.
- The loader reads only a regular file (`fs::metadata` after `canonicalize`; anything
  else is refused unopened with `not a regular file`) and charges the file's length to
  the memory budget before the read (`charge_host_bytes`): a file longer than the budget
  has left ends the run with exit 4, unread.
- A specifier that is not well-formed UTF-16 is refused before it is resolved.
- The 39 cases join the unit.

Pass 2 (on `5c025f31`): red, 16 cases added, 3 failing, 7 findings (6 of the unit, 1
older), 8 mutants of the correction of which 2 passed the 69 tests and 1 cannot be seen.
All 9 findings of pass 1 were closed or are in the backlog; no assertion of the 39 cases
was weakened. What failed: a file under `/proc`, regular by its metadata with length 0,
was read with `take(0)` and loaded as an empty module with exit 0; a `SyntaxError` that
a script throws itself with the words of the nesting message exits 5, as a `RangeError`
with the words of `frame_depth` did on the base. The two mutants: the well-formed check
moved after `resolve`, and `take` removed. The mutant no test can see: the charge
dropped before the parse, since a dropped charge is credited only at the agent's next
host charge or sweep. The page said less than the binary does in three rows. What held:
the charge given back on every path, a chain of 3 imports of 950,000 bytes under
`--memory 8000000` where one import of 2,850,000 does not load; links to a FIFO, a
device and a directory refused; a surrogate pair and U+FFFD as file names loading.

Rulings of correction 2, which the unit built in `b6b05c42`:

- The read goes one byte past the charged length (`take(length + 1)`), and a file that
  holds more than its length says is refused with a `TypeError`, nothing of it parsed. A
  file that shrank gives what it still holds.
- Status 5 stays read from the kind and the message of the uncaught throw, and the page
  and the usage text say so; the shell has no other mark of a limit's error. Two tests
  hold what the shell does (the limit's words exit 5, one word changed exits 1). A
  backlog draft asks for a mark from the engine
  (`story:the-shell-tells-a-limit-error-from-a-script-error-with-its-words`).
- The comment of the charge says when its bytes are credited; the drop stays.
- The rows of 1, 4 and 5 of the page and the usage text are rewritten, each sentence with
  a test the unit names.
- 15 of the 16 cases join the unit; the measuring probe (2.4 s, numbers of the engine's
  ratio of the day) does not. Cases that need `/proc` carry `#[cfg(target_os =
  "linux")]` (2), cases that need a FIFO, a device, a link, a sparse file or Unix
  permissions `#[cfg(unix)]` (8).

What the unit did beyond the rulings in correction 2, read by the coordinator:

- The mutant "`take` removed" passed again after the ruled change (the length check
  refuses the file whether the read is bounded or not), so the unit added a case with
  `/proc/self/pagemap`, a file of length 0 that never ends: with the bound the load is
  refused after one byte, without it the read runs to the test's address-space cap. The
  case asserts the error text of that one read (`Invalid argument (os error 22)`); it is
  the one test of the crate that depends on what a kernel answers for a read.
- A test of `--reentry` (`a_reentry_depth_limit_exits_5`), since row 5 names
  `reentry_depth` and no test of the crate held it.
- Two cases of pass 1 were dropped for cases of pass 2 with the same inputs and whole
  lines asserted in place of prefixes (the NUL and the lone surrogate).

No third pass. The coordinator read the diff of correction 2 in `crates/cli/src` and the
page whole: `read_text` reads through `take(length.saturating_add(1))` and refuses when
more than `length` bytes arrived; the comments and the doc of `load` say that a dropped
charge is credited at the next host charge or sweep; the usage text and the page carry
the same three rows; no private name, home path or decision number stands in the lines
the branch adds.

On the head (`b6b05c42`), by the unit's runs: `swell-cli --test main` 84 passed in the
default mode, and 83 with a collection at every safe point, the older test
`a_memory_budget_exits_4` left out (it does not end in that mode on the base either;
`story:the-shell-budget-tests-end-in-the-collect-mode`); the formatter and clippy (the
crate, and the workspace's task) exit 0; no test over 1 s of wall time in the default
mode, and with a collection at every safe point only the older
`a_step_budget_ends_a_loop_with_status_3` (32.6 s); CPU seconds alone of the tests the
corrections add, the least of three readings: none over 0.45 in either mode. Mutants
after the corrections, each failing a named test: the nesting error treated as a throw;
any kind of file accepted; no charge; the lossy specifier; a rejected evaluation exiting
0; the root's path as given; the parse error of an import dropped; `take(length)` again;
`take` removed; the well-formed check after `resolve`.

Not done by the passes or by this read:

- No file was made to grow between the length's read and the file's read; `/proc`
  stands in for it. A socket was not tried.
- The file named on the command line is read as on the base: a FIFO there waits without
  end (`story:the-shell-refuses-a-root-file-that-is-no-regular-file`).
- With `--memory max` nothing bounds the read of a regular file; the budget the user
  sets is the only limit.
- The line `swell: the module's imports did not finish loading` is reached by no test
  and by no case of either pass: every static load is finished inside the hook.
- The loader's map from a path to its module is charged to no budget.
- The mutants of pass 1 that failed a test of the unit were not planted again on
  `b6b05c42`.
- The gate runs this crate in the default mode only; the stack lane and the gate run on
  the join.

What the unit leaves for others:

- A later slice, decided at its decomposition: `import()` and JSON modules in the
  command-line host. Today an `import()` without an attribute stays pending whoever
  makes it, one with an attribute rejects with a `TypeError` before the hook, and a
  static import with an attribute is a `SyntaxError` of the engine. Answering a dynamic
  request needs a loader that resolves against a script's file or the realm; JSON
  modules need the shell to list `type`.
- The story's text counts 28 tests and says an import with an attribute stays pending;
  the section "As delivered" holds what is true.
