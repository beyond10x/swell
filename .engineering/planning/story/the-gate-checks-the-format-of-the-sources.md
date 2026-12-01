---
format: aep.planning-md/3
id: story:the-gate-checks-the-format-of-the-sources
kind: story
status: draft
title: The gate checks the format of the sources
summary: Neither the gate nor the forge runs a formatter check; the sources are formatted because each unit's brief asks for it. Backlog, read on the wave branch of wave big-3.
revision: 1
---
## Context

Read on the wave branch `wave/big-3` at `1c35ca30` on 2026-11-29:

- `Taskfile.yml` and the files under `taskfiles/` name no formatter: a search for `fmt` in
  them finds no line. The gate (`task check`) has the steps `clippy`, `forbid-unsafe-check`,
  `lock-check` and the test steps, and none that reads the format of a source file.
- The workflows under `.github/workflows/` name no formatter either; `check.yml` installs
  the components `clippy, llvm-tools`, and `rust-toolchain.toml` pins the same two.
- The repository has no `rustfmt.toml`, so the format in use is rustfmt's default.
- `cargo fmt --all -- --check` exits 0 on that head with no `Diff in` line (rustfmt
  1.10.0-stable).

The sources are formatted today because the brief of every unit of the waves asks its
implementor to run that command before a commit, and the coordinator runs it on a unit's
head. That is an instruction in files outside the repository. A change that reaches the
branch by another way (a correction made by hand, a merge that resolves a conflict, a
contributor without the brief) is held by nothing: neither the local gate nor the forge
turns red on an unformatted file.

The finding is older than the wave and is filed here, in the backlog. No wave takes this
story before the planned waves are delivered.

## Change

To be written when the story is planned. The direction: `rust-toolchain.toml` and the
workflow name the component `rustfmt`; the gate gets one step that runs
`cargo fmt --all -- --check` and prints one line (`fmt: <n> file(s) differ` and the first
paths, or `fmt: clean`); the step is among the first of `task check`, before a build, since
it compiles nothing; the generated files that rustfmt would rewrite are either written in
rustfmt's format by their generators or named in one list that the step skips, with the
reason beside each.

## Acceptance

To be written when the story is planned:

- A self-test under `tests/gate/` plants one unformatted line in a source file of a copy of
  the tree and reads a red line of the step that names the file; the same copy without the
  plant reads the clean line.
- The gate on the story's head exits 0, and the step's wall time is in the story's
  evidence. It is no test step and adds nothing to `gate-time test-steps`.
- The forge's run of the same head has the step's line in its log.
- `AGENTS.md` ("Commands and the gate") names the step.

## Out of scope

- A `rustfmt.toml` with options other than the defaults.
- The format of files that are not Rust (the Taskfile, the shell scripts, Markdown).
