---
format: aep.planning-md/3
id: review-result:moddet-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit moddet after two adversary passes: ready to merge'
relations:
- reviews: story:module-determinism-and-emulated-loading
revision: 1
---
Coordinator's read of the unit `moddet` (`story:module-determinism-and-emulated-loading`,
wave big-3, slice 11, order 6) after two adversary passes and two corrections, 2026-11-29.
Verdict: ready to merge into the wave branch.

What the unit is. HOST-159 has its test, in the test binary of the crate `swell`,
`determinism::host_159_a_corpus_of_modules_makes_the_same_calls_in_one_process_and_across_two`:
a fixed corpus of eight module graphs, each run as `parse_module`,
`load_requested_modules`, `link`, `evaluate_module` and a checkpoint by two agents of one
process with their calls interleaved and by two child processes, gives the same transcript
byte for byte. The emulated host of the tests (`crates/swell/tests/emulated_host.rs`) loads
modules from a map in memory. No file under `crates/swell/src` changes.

The branch `impl/moddet`, base `11b6b0bc`, head `d0ea79e7`, three commits; 3 files, 1,788
lines added and 43 removed (`conformance/host/requirements.txt`,
`crates/swell/tests/determinism.rs`, `crates/swell/tests/emulated_host.rs`):

- `08d4e871`, the unit's work (3 files, 835 lines added and 17 removed).
- `f2b7b6b9`, correction 1 (2 files, 872 lines added and 165 removed).
- `d0ea79e7`, correction 2 (2 files, 281 lines added and 61 removed).

Pass 1 (on `08d4e871`): red, 11 new cases, 4 failing, 11 findings (9 of the unit, 2 older),
4 mutants of the engine passing HOST-159. The failing cases: the emulated host parsed a
new module for every request, so a cycle and a module that imports itself ran out of the
memory budget, and two importers of one specifier got two records whose body ran twice; a
call of a test-crate helper that reads the file system passed the check that the host names
no system API. The mutants: the cycle's root not lowered in one agent, the sorted list of
the waiting modules reversed in one agent, the module a referrer already holds ignored,
the properties of `import.meta` reversed in one agent.

The coordinator's rulings, which correction 1 built:

1. The emulated host keeps one module per specifier of its map.
2. Every body of the cycle prints its name, and one calls a host function that writes the
   statuses of the graph at that moment.
3. The graph with top-level `await` has more than one module that waits on it.
4. A graph is loaded twice, with a module the host refuses once, so a request its referrer
   already holds is not asked for again.
5. The `import.meta` hook answers two properties.
6. The departure on JSON stands: the corpus asks for its JSON modules without the
   attribute `type`, since a second host type that names it would compile the engine once
   more in the test binary. HOST-159 so reaches neither the check of HOST-64 nor a call of
   the load hook with attributes; the tests of `json_modules::` hold both for one agent.
7. The statuses of the kept modules are written after `link`, after `evaluate_module` and
   after the checkpoint, and no transcript line is made with a `Debug` text of an outcome;
   a guard fails the test on one.
8. The job hooks write what is a function of the corpus and printable.
9. The check of the emulated host's source reads that one file: no change; a backlog
   draft.
10. The two design documents that still said module loading from memory is not delivered
    are the coordinator's, written with the unit's pages.
11. The adversary's ten green cases join the unit.

Pass 2 (on `f2b7b6b9`): red, 3 new cases, 1 failing, 4 findings, 1 mutant passing
HOST-159. The four mutants of pass 1 each failed a test. The failing case: the host
emptied the list of the modules its hook had parsed at the start of every load, so a
second root that imports a specifier an earlier load parsed got a second record and the
body ran twice. The mutant: with the sort of the waiting modules dropped (not reversed)
the corpus stayed green; the adversary gave a graph of five modules whose gathered order
differs from their evaluation order. Two notes: two modules of the graph loaded twice had
no status written after `link` and `evaluate_module`, and the three words of the guard are
plain text a later corpus line could hold.

Correction 2 (`d0ea79e7`), read by the coordinator in place of a third pass, in `git diff
f2b7b6b9..d0ea79e7`:

- The host keeps the handles of the modules its hook parsed for its whole life. Before the
  hook answers with a kept handle it reads it (`HookCx::module_status`): a stale handle is
  dropped and the source parsed anew, any other error ends the load with the specifier
  named. This is the use the design allows for a handle kept past its entry
  (`docs/design/host-interface.md`, HOST-196: it keeps nothing alive, and a read says
  whether the record is there). A handle carries the generation of its slot, so a read of a
  stale one cannot answer for another record. A kept module is alive in this host because a
  finish records it in its referrer and the host keeps every root for the run.
- Two cases hold it, each with a collection between two loads: a second root gets the
  module an earlier load parsed (its body runs once), and a load rejected halfway leaves
  its two parsed modules to the next root (2 parses over both loads). The mutant that
  empties the list again fails both.
- The adversary's graph is the eighth of the corpus, and the test names its five `print`
  lines in order. The mutant that drops the sort fails HOST-159 (`print order-c` is not
  reached after `print order-b`) and the case of `emulated_host::`.
- The statuses line lists every kept module, those the hook parsed too; five lines of the
  graph loaded twice are named by the test.
- The guard's doc comment says a corpus line that must hold one of its words narrows the
  guard in the same change.
- The three cases of pass 2 are taken under the unit's names; `grep -c adversary` prints 0
  for both files.

The acceptance, on `d0ea79e7`. The filter `determinism::`, `emulated_host::` and
`host_types::` runs 57 tests in each collection mode, all passed (`determinism::` 8,
`emulated_host::` 18, `host_types::` 31); the formatter and clippy exit 0; `sh
taskfiles/test-main.sh check` exits 0; `host-requirements-check` reads `225
requirement(s), 225 line(s): 205 test, 20 pending`; `git diff --stat -- crates/swell/src`
is empty. HOST-159's test alone read 0.106 to 0.109 CPU seconds in the default mode and
0.932 to 1.070 with a collection at every safe point (bound 2), on a loaded node; the
transcript of one agent has 181 lines.

Left as it is. No test makes a kept handle go stale, so the arm that parses anew is not
run. The host of the determinism test keeps the handles of its hook-parsed modules for
the calls of one graph, reads their statuses after each call and empties the list at the
next graph; it answers a request with a kept handle without a read, and in the corpus no
specifier parsed in one load is asked for in a later one. The check of the
emulated host's source and three handles the job hooks are handed are two backlog drafts:
`story:the-emulated-host-check-follows-the-helpers-it-calls` and
`story:the-determinism-transcript-names-the-handles-of-the-job-hooks`.
