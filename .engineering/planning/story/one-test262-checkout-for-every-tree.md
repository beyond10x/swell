---
format: aep.planning-md/3
id: story:one-test262-checkout-for-every-tree
kind: story
status: active
title: One test262 checkout for every tree of a machine
summary: Every worktree holds its own 266 MB checkout of test262 at the pinned commit; the trees read one shared read-only checkout by path instead. Backlog, after wave big-4.
revision: 3
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T23:50:07Z", actor: "human:operator", revision: 2, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T23:50:08Z", actor: "human:operator", revision: 3, executor: "agent:coordinator"}
---
## Context

Found on 2026-11-30, during wave big-4, when the workstation's disk went under its floor.

- Every worktree of the repository that runs a test262 task fetches its own checkout of
  test262 at the pinned commit into `.cache/test262/<commit>` (`TEST262_CACHE`, default
  `.cache/test262`, in `taskfiles/test262.yml`). One checkout is 266 MB.
- Wave big-4 has 19 unit trees with a running unit: about 5 GB of the same files, 19
  times. `worktree discard-cache` keeps the checkout (it is a repository), so the copies
  stay after a unit is merged, and their sum grows with every wave.
- The checkout is only read: the runner reads the cases and the harness files, and the
  tasks compare the commit with `conformance/test262/PIN`.

Asked for by the session that decides for the operator, as a story of its own after wave
big-4 lands. This draft is filed in the backlog; no wave takes it before the planned
waves are delivered.

## Change

To be written when the story is planned. The direction:

- One checkout per pinned commit for all trees of a machine, outside the trees, in the
  user's cache directory (`XDG_CACHE_HOME`), fetched once by `task test262-fetch` under a
  lock and made read-only; a tree reads it by path. Or one clone of test262 with a git
  worktree per pinned commit. The planning picks one and says why.
- `TEST262_CACHE` keeps working as an override, so the forge and a clean checkout fetch
  into their own place as today.
- The check of `test262-fetch` (the commit of the checkout equals the pin, the tree of the
  checkout is unchanged) holds for the shared checkout too: a changed file in it fails the
  task with the path.
- The unit scripts and briefs that name `.cache/test262/<commit>` read the shared path.
- The build node: the tasks run there in a copy of the tree, which holds no ignored file;
  the planning says where the node's one checkout lives and that a job does not fetch its
  own.

## Acceptance

- Two worktrees of the repository on one machine run `task test262-fetch`; the second one
  downloads nothing, and neither tree holds a file under `.cache/test262`.
- A planted change of one file in the shared checkout makes `task test262-fetch` fail with
  that file's path.
- A run with `TEST262_CACHE` set to a path inside the tree behaves as today.
- The full run's lines (`.out/test262-base/runs.tsv` form) are byte-identical before and
  after the change at one commit.
- The gate and the lane `slow` stay within their bounds; the fetch is inside no test step.
