---
format: aep.planning-md/3
id: approval-record:wave-big-4-slice-14
kind: approval-record
status: draft
title: Wave big-4 takes the stories of slice 14
relations:
- decides: story:atomics-object-and-element-access
- decides: story:atomics-read-modify-write
- decides: story:atomics-wait-notify-and-wait-async
- decides: story:ess-target-job-commands
- decides: story:host-job-tokens-and-run-job
- decides: story:shared-array-buffer
- decides: story:slice-14-conformance-close
revision: 1
---
## What the operator said

Typed by the operator in the coordinating session on 2026-11-29 at about 22:24 CET:

> we have a lot compute atm - lets use many cheaper agents to move fast - lets get 100%
> coverage tonight

The coordinating session reads it so: every case of test262 that the runner runs
passes, which is slices 13 to 19 delivered, and the stories of a slice start as soon
as its plan has passed the plan critics.

## What this record moves

The stories that decompose the epic of slice 14 (shared-memory) move from `draft` to
`active`. The four plan critics read them once and the coordinating session read the
revision (`review-result:slice-14-round-1-panel`).

## The wave

Wave `big-4`, the page `docs/plan/wave-big-4.md`. Skill version 0.26.0 of
`aep:implementing`.
