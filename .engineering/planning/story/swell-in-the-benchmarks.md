---
format: aep.planning-md/3
id: story:swell-in-the-benchmarks
kind: story
status: active
title: swell measured beside the other engines
summary: The released Linux binary in the bench image; swell's K2 to K5 rows measured or refused with a reason
revision: 5
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T23:34:21Z", actor: "human:operator", revision: 3, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T23:34:21Z", actor: "human:operator", revision: 4, executor: "agent:coordinator"}
---
Wave B of the binaries plan, 2026-11-25. Needs the build node (benchmarks do not run on the
workstation). Depends on `story:releases-ship-the-shell-for-three-systems` (the first release
with assets) and `story:bench-image-and-first-measurements` (the image and the runner).

## Context

- The compare page reads K2 to K5 from `bench/results/*.json`; swell's rows read "not measured: no
  binary yet" (`taskfiles/site-engines.jq`).
- `bench/image/engines.tsv` pins each engine by version, archive URL and sha256;
  `bench/image/configs.tsv` lists the configurations.

## Change

- `bench/image/engines.tsv`: a `swell` line for the release archive
  `swell-<version>-x86_64-unknown-linux-gnu.tar.gz` of the newest release, URL and sha256 from its
  `SHA256SUMS`; `configs.tsv`: `swell` (interpreter), flags `--steps max` and the memory limit of
  the run, recorded.
- `bench/run.sh all` measures swell like every other configuration; the result file has swell
  rows with status `measured`, or `refused` with the engine's message for a benchmark swell
  cannot run yet (for example a construct of a later slice).
- K5 for swell is the size of the released binary (stripped by the release build), with target
  triple, profile and toolchain in the row.

## Acceptance

- One committed result file with K2, K3, K4 and K5 rows for swell beside the eight default
  engines; every swell row is `measured` or `refused` with a reason, none `not-measured`.
- `/compare` shows swell's K2 to K5 cells; `slot --timeout 30m task check-runner` exits 0.

## As delivered

Delivered on 2026-11-30 by the unit `benchswell` (`impl/benchswell`, ten commits from
`99e32512` to `9911170e` on `26f99619`, the head of the branch of the harness), read by
one adversary pass and by the coordinator.

- `bench/image/engines.tsv` and `configs.tsv`: the configuration `swell`, the release
  archive of 0.12.0 pinned by its sha256, run with `--steps max` and a memory limit of
  4294967296 bytes.
- A second configuration the story does not name, `swell-head`: a binary built from a
  commit and handed in with `BENCH_SWELL_HEAD_BIN` and `BENCH_SWELL_HEAD_COMMIT` (40 hex
  digits). `bench/image/build.sh` downloads nothing for it, copies the file once and
  names the image by the sha256 of the copy. Without the variables its rows are
  `not-measured` with one reason and no image is built.
- `refused` is a row whose run ended with a normal non-zero exit and the engine's line
  "is not supported before slice N". Every other failure is `not-measured` with its
  reason, where the story's acceptance asks for no `not-measured` row of swell.
- `bench/run.sh all`: `BENCH_CONFIGS` names the configurations a run measures;
  `BENCH_JOB_TOKENS` the slots each job holds; the node's job list is read again when
  the record of a job is late; a job log is kept only for the same binary and commit.
- Two result files, where the story asks for one beside the eight default engines:
  `bench/results/2026-11-30-baa31eea.json` (0.12.0, 28 rows) and
  `bench/results/2026-11-30-c4bd10de.json` (the commit `edc4ae6c`). The rows of the eight
  engines stay in the file of 2026-11-27, measured with another image digest; the page
  takes the newest row per configuration.
- Measured on the benchmark node, one job at a time, no other job on the node, 0.12.0
  and `edc4ae6c`: K2 bench-v8 geomean 275.4 ms and 267.5 ms; K2 are-we-fast-yet refused
  (14 benchmarks, "class is not supported before slice 8") and geomean 403.5 ms; K3 empty
  script 1,463.5 µs and 1,483.0 µs; K5 binary 3,660,104 bytes and 4,701,032 bytes.
- K5: the release binary is not stripped, where the story says the release build strips
  it. The row says so.
- `tests/gate/`: 27 scripts `bench-*.sh` (the harness had 10) and one more `site-data` script.
- The compare page: `taskfiles/site-engines.jq` and `website/data/engines.json` take the
  configuration `swell-head` (label "swell, built from a commit"), with a planted script
  `tests/gate/site-data-reads-a-swell-head-result-file.sh`; `task site-build` exits 0. A
  refused row reads `not-measured` on the page with the engine line as its reason: the
  page has no status for a refusal.
- Not run on `9911170e`: the gate (`task check-runner`).
