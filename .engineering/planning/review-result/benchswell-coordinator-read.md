---
format: aep.planning-md/3
id: review-result:benchswell-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit benchswell after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:swell-in-the-benchmarks
revision: 1
---
Coordinator's read of the unit `benchswell` (`story:swell-in-the-benchmarks`, wave big-4)
after one adversary pass, one correction and one extension, 2026-11-30. Verdict: ready to
merge into the wave branch.

What the unit is. The engine in the benchmark harness of `bench/`: the release 0.12.0 as
the configuration `swell` (the release archive, pinned by its sha256), and the engine
built from a commit as the configuration `swell-head` (a binary handed in with its
commit, never downloaded and never built on the benchmark node). Two result files with
the timed rows of both, measured on the benchmark node, one job at a time, with no other
job on the node. Ten commits on `26f99619`, the head of the branch of the harness
itself, which is not on the main branch yet: the merge of this unit brings the harness
with it.

Pass 1 (on `194845e9`): 8 cases written, 6 red; 7 findings of the unit and 2 older.

- Every failure of the engine (no closing line at exit 0, a signal, a run over the
  bound) was marked `refused`, which reads as the engine's choice.
- The commit check read line by line: a first line of 40 hex digits and a second line
  were accepted. No test covered a commit that is not 40 hex digits.
- A second run on the same day kept the logs of the first, whatever binary and commit
  were handed in, and started no job.
- The path of the binary was expanded unquoted: a blank split it, a star matched files.
- The image was named by the sha256 of one read and the copy checked against another.
- With the node's list unreadable at the idle check, the record of an older job with
  the same arguments was taken for the job, and its rows read `loaded: false`.
- Older: the read of the node's state has no time bound; a geomean row that is not
  measured carries `runs: N` with no values. Both are notes for the backlog.

Correction (`6c6c902f`, 12 files, 684 added lines, 59 removed): `refused` needs a normal
non-zero exit and the engine's own line "is not supported before slice N"; every other
failure is `not-measured` with its reason; a geomean is `refused` only when every
benchmark that did not run was refused. The commit is one value of 40 characters `0-9a-f`.
A job log is kept only when its first line names the inputs of the present run;
otherwise it is moved aside and the job runs. The variables reach each job as quoted
words. The file is copied once and the sha256 of the copy names the image. With no read
of the node's list the lower bound is the host clock before the submit, and a job with
no record of its own is `unwatched`. The eight cases of the pass are the unit's. Seven
mutants each fail a named test.

The committed result file of 0.12.0 under the new rule: 14 of its 15 `refused` rows carry
the engine's line (exit 2, "class is not supported before slice 8"); the fifteenth is
the geomean of that suite, which stays `refused` because every benchmark that did not
run was refused. No row changes status, and no result file was edited.

Results the unit reports on `6c6c902f`: the 27 scripts `tests/gate/bench-*.sh` pass in
one job; each of the eight new scripts takes under 0.75 CPU seconds. Not run on
`6c6c902f`: the other planted scripts of the gate, the gate, a benchmark job. One older
script, `bench-schema-check-refuses-a-row-without-version-or-runs`, takes 2.36 CPU
seconds.

Extension after the correction (`e75c4633` and `9911170e`, 3 files, 1137 added lines, 44
removed): the page's script `taskfiles/site-engines.jq` knows the configuration
`swell-head` (it stopped on its rows before), `website/data/engines.json` is written
again by `task site-data`, and a planted script,
`site-data-reads-a-swell-head-result-file`, holds it (red on `6c6c902f`, 1.38 CPU
seconds). A row whose build is no release carries "not a release" in its source line.
`task site-build` exits 0 on `9911170e`; the built compare page embeds 275.435628 ms for
0.12.0 and 267.457417 ms and 403.462281 ms for the commit. Nothing under `website/src/`
changes. The 27 `bench-*.sh` and the 11 `site-data-*.sh` scripts pass in one job;
`task site-data-check` exits 0.

Left open by the unit: two moves of a log aside within one second overwrite each other.
The page has no cell status for a refusal: a refused row reads "not measured" with the
engine's line as its reason (two lines for a backlog draft are in the unit's notes). The
cells of `swell-head` that do not come from a result file (conformance, the facts) are
the tree's own and not those of the measured commit. Three older `site-data` scripts
take more than 1.5 CPU seconds (5.84, 4.41, 1.79).

Read by the coordinator on `9911170e`: the reports. Not run by the coordinator: the gate.
The numbers of the timed runs (the release and the commit `edc4ae6c`) are in the result
files; one more timed run at the head of the wave is foreseen.
