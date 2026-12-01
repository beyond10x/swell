---
format: aep.planning-md/3
id: review-result:slowess-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit slowess: the lane installs ess, a static check holds the install steps of the two workflows equal, ready to merge'
relations:
- reviews: story:the-lane-slow-installs-every-tool-the-gate-installs
revision: 1
---
Coordinator's read of the unit `slowess`
(`story:the-lane-slow-installs-every-tool-the-gate-installs`, wave big-4), 2026-12-01.
Verdict: ready to merge into the wave branch.

What the unit is. One commit on `impl/slowess`, `516c45bd`, cut at `fd78b986` (224 lines
added, 2 removed, in three files):

- `.github/workflows/slow.yml`: the step `Install ess`, the copy of the step of
  `.github/workflows/check.yml` with its `env` and `run`, after `Install cargo-nextest` and
  before `task slow`. It has no `if`: the lane always runs.
- `taskfiles/forge.yml`: the task `workflow-tools-check`, called by `forge-check` after
  `toolchain-check`, so by `check`. It reads the two workflows as text with awk (variables
  `CHECK_WORKFLOW` and `SLOW_WORKFLOW`, defaults the committed files) and compares, for each
  step of the gate's workflow whose name starts with `Install `, the name, the `env` block
  and the `run` block; `if` and other keys may differ.
- `tests/gate/workflow-tools-check-refuses-a-lane-without-a-tool-of-the-gate.sh`: the
  committed pair passes; copies of `slow.yml` without the step, with another `ESS_VERSION`
  and with another command in the step are refused.

Read by the coordinator on the unit's head:

- `slot task workflow-tools-check` prints `workflow-tools-check: 3 install step(s) of
  .github/workflows/check.yml are in .github/workflows/slow.yml with the same name, env and
  run`.
- The planted script, run from the tree's root, prints its `ok` line.

As the unit reports, not run again by the coordinator:

- On the base the check exits 1 with `workflow-tools-check: .github/workflows/slow.yml:
  lacks the step "Install ess" that .github/workflows/check.yml:88 has`.
- The three refusal lines of the planted script name the step; the second names
  `ESS_VERSION: "0.0.1" against ESS_VERSION: "0.97.4"`, the third the `tar` line.
- With the comparison of the task replaced by a constant, the planted script is red: `FAIL
  workflow-tools-check exited 0 with .../slow.yml naming ESS_VERSION 0.0.1`.
- `slot task forge-check` passes. `slot task gate-selftest-check` names the changed digest
  of the sources, as expected; the coordinator writes the digest after the merge.

Differs from the story: no line is added to `tests/gate/sources.txt`, which names
`.github/`, `taskfiles/` and `tests/gate/` as directories, so the three files are sources
already. The check holds one direction, the gate's install steps in the lane's workflow; a
tool only the lane installs is not refused.

No adversary pass was run: the change is one workflow step and one static check with its
planted script; no engine source and no test of a crate changes. The third acceptance line,
the lane's line on the forge, follows the push of the wave branch.
