---
format: aep.planning-md/3
id: story:the-lane-slow-installs-every-tool-the-gate-installs
kind: story
status: active
title: The lane slow installs every tool the gate installs
summary: 'The lane slow is red on the forge in its planted scripts: one of them calls ess, and the lane''s workflow does not install it. The workflow gains the step, and a static check of the gate holds the install steps of the two workflows equal.'
revision: 4
transitions:
- {from: "draft", to: "proposed", at: "2026-12-01T04:00:09Z", actor: "human:operator", revision: 2, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-12-01T04:00:09Z", actor: "human:operator", revision: 3, executor: "agent:coordinator"}
---
## Context

The lane `slow` is red on `e4def195`, the head of the pull request of waves big-3 and big-4
(run 46569426457 of 2026-12-01, a runner of 4 cores, Intel Xeon 6975P-C). Its last part ends

    suite-refuses-a-refusal-count-above-the-ceiling: failed, exit 1; ...
      | suite-refuses-a-refusal-count-above-the-ceiling: FAIL task suite at the committed
        ceiling exited non-zero
    gate-selftest: 161 passed, 1 failed

`tests/gate/suite-refuses-a-refusal-count-above-the-ceiling.sh` runs `task suite` of
`taskfiles/spec.yml`, which calls `ess verify conform synthesize`. The workflow of the gate
installs `ess` (`.github/workflows/check.yml`, step `Install ess`); the workflow of the lane
(`.github/workflows/slow.yml`) installs go-task and cargo-nextest and no `ess`. The planted
scripts moved from the gate into the lane with
`story:the-gate-test-steps-keep-room-under-their-budget-on-the-forge`, inside this pull
request; the run above is the first of the lane on the forge that reached them. On the build
node `ess` is installed, so `slot --timeout 30m task slow` passes there (`gate-selftest: 162
passed, 0 failed` on `820f862f`).

The organization's rule: when the forge goes red after a green local gate, the fix includes
the change that makes the local gate catch the same failure.

## Change

- `.github/workflows/slow.yml` gains the step `Install ess` of `.github/workflows/check.yml`,
  with the same version, digest and commands, before the step that runs the lane.
- A static check of the gate, `workflow-tools-check`: every step of `check.yml` whose name
  starts with `Install ` is a step of `slow.yml` with the same name, `env` and `run`. It
  names the step and the workflow when one is missing or differs. It reads the two files as
  text with the tools the gate already uses (POSIX sh, awk); it calls no tool of the forge.
- A planted script under `tests/gate/` holds the check: a copy of `slow.yml` without the step
  `Install ess` is refused, a copy whose `ESS_VERSION` differs is refused, and the committed
  pair passes. The script and the files it reads are named in `tests/gate/sources.txt`.

## Acceptance

- `slot task check` runs `workflow-tools-check` among its static checks and passes on the
  unit's head; on the unit's base (without the step in `slow.yml`) the check fails and names
  `Install ess` and `.github/workflows/slow.yml`.
- The planted script passes, and with the check's comparison removed it fails.
- On the forge, the lane's line `gate-selftest: <n> passed, 0 failed` on the head of the
  pull request that holds the unit.

## As delivered

Delivered on 2026-12-01 by the unit `slowess` (`impl/slowess`: `516c45bd`, on the base
`fd78b986`), read by the coordinator (`review-result:slowess-coordinator-read`).

- `.github/workflows/slow.yml` has the step `Install ess` of the gate's workflow, after
  `Install cargo-nextest`.
- `workflow-tools-check` is a task of `taskfiles/forge.yml` and a part of `forge-check`,
  which `check` calls. Its passing line: `workflow-tools-check: 3 install step(s) of
  .github/workflows/check.yml are in .github/workflows/slow.yml with the same name, env and
  run`. It compares the name, `env` and `run` of a step; `if` may differ.
- The planted script is
  `tests/gate/workflow-tools-check-refuses-a-lane-without-a-tool-of-the-gate.sh`. It refuses
  three copies, where the text above names two: without the step, with another
  `ESS_VERSION`, with another command in the step.
- No line is added to `tests/gate/sources.txt`: it names the three directories already.
- No adversary pass was run.
- The lane's line on the forge follows the push of the wave branch.
