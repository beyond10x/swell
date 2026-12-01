---
format: aep.planning-md/3
id: review-result:rustupwarm-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit rustupwarm: the toolchain''s proxy before the lane''s first cargo call, ready to merge'
relations:
- reviews: story:the-lane-slow-fits-its-bound-on-the-slower-runner-with-seventeen-slices
revision: 1
---
Coordinator's read of the unit `rustupwarm`
(`story:the-lane-slow-fits-its-bound-on-the-slower-runner-with-seventeen-slices`, a forge
defect of its second round, wave big-4), 2026-12-01. Verdict: ready to merge.

The defect. On `9afbff1f` the forge's job `slow-job-tests` failed 14 s after its start, before
any test (run 46600822757): `error: component download failed for
rust-std-x86_64-unknown-none: could not rename 'downloaded' file`, then `slow-tests: ...
cargo nextest run --no-run --workspace --locked --profile default failed, exit 1`. The
workflow's toolchain step installed the channel with clippy only; `rust-toolchain.toml` also
names `llvm-tools` and the target `x86_64-unknown-none`, which rustup's proxy installs at the
first cargo call. In that job the background builds of `slow-collect-start` and the
foreground cargo of `slow-tests` started in the same second. The cause, two proxies
installing the same components at once, is inferred from the log; the unit did not
reproduce it. Before the split the lane's first cargo call ran alone.

What the unit is. One commit on `impl/rustupwarm`, `f37c9f92`, on the base `9afbff1f`: 5
files, 246 lines added, 14 removed. `slow-open` starts with `rustc --version`, so each job
calls the toolchain's proxy alone before any cargo call; both jobs' toolchain steps in
`slow.yml` install `clippy`, `llvm-tools` and the target. `slow-proxy-check` in
`forge-check` (`taskfiles/slow-jobs.awk`, mode `proxy`) walks the tasks each job of
`slow.yml` runs, in order, and refuses a job whose first cargo call comes before a call of
the proxy alone. The planted script
`tests/gate/slow-proxy-check-refuses-a-job-whose-first-cargo-call-has-no-proxy-call-before-it.sh`
is green on the tree and red in three planted cases (the call taken out of `slow-open`, a job
that runs `build-test262-runner` in place of its job task, a `cargo metadata` before the
call). `slot task forge-check` passes. The check does not see a cargo call that is not in
command position; the unit ran it under gawk only, and the forge's `check` runs it under its
own awk.

Read by the coordinator: the regular expressions of the new mode are POSIX (no interval, no
class escape); the forge's `check` on the next head runs it. No adversary pass: one line in
a task and a static check with planted cases.
