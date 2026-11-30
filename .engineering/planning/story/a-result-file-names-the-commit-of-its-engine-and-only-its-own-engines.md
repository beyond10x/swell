---
format: aep.planning-md/3
id: story:a-result-file-names-the-commit-of-its-engine-and-only-its-own-engines
kind: story
status: draft
title: A result file names the commit of its engine and only its own engines
summary: A geomean that is not measured carries a count of runs, a result file pins engines it has no row of and names the harness commit only, and the page's cells of the configuration built from a commit are the tree's own. Backlog, after the planned waves.
revision: 1
---
## Context

Found by the adversary pass on the unit of `story:swell-in-the-benchmarks` (wave big-4) on
2026-11-30, in the format `swell-bench/1` of the files under `bench/results/`. The points
are older than that unit, except the last, which the unit's second configuration brought.

- The row of a geomean that is not measured carries `runs: N` with `values: []` and
  `median: null`: a count of runs with no run behind it.
- The `engines` array at the top of a result file pins engines that have no row in that
  file: the release 0.12.0 in the file of the commit, every other engine in both files of
  2026-11-30.
- The field `commit` of a result file is the commit of the harness (`c4bd10de` in
  `bench/results/2026-11-30-c4bd10de.json`). The commit of the engine that file measured
  (`edc4ae6c`) is only in the version of its rows.
- On the compare page the cells of the configuration `swell-head` that do not come from a
  result file (conformance, the facts, the latest release) are those of the tree that
  writes the page, and not those of the measured commit. The page does not say so.

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered.

## Change

To be written when the story is planned. The direction: a row with no value carries no
count of runs; a file lists the engines it has rows of; a file of a configuration built
from a commit names that commit in a field of its own; the cells of that configuration
that the tree answers either say so or read "no run yet". A change of the format is a new
format name, and the page reads both.

## Acceptance

To be written when the story is planned. At least: the schema check refuses a row with a
count of runs and no value; planted scripts for the list of engines and for the commit
field; the committed result files of the old format still read; the page's data names the
source of each cell of the second configuration.
