---
format: aep.planning-md/3
id: review-result:slowroom-coordinator-finding-after-the-read
kind: review-result
status: active
title: 'Coordinator''s finding on the unit slowroom after the read: the yardstick''s bound decided on CPU models it was not read on; corrected'
relations:
- reviews: story:slow-test262-keeps-room-under-its-bound-on-the-slower-runner
revision: 1
---

After the read, before the push (2026-11-29). A finding of my own that the read above
missed: `slow-yardstick-check` decided on every machine that can make the reading, the
forge's runner included, and its bound is a ratio read on one CPU model, the build node's.
How the engine's code compares with integer mixing over a table of 1 MiB differs between CPU
models, and nobody has read the ratio on the forge's. The push could have failed the lane on
the forge by a bound that says nothing there. Correction 3 (`6d7f4d03`, 2 files, 77 lines
added and 14 removed, no engine code): the bound decides only on the CPU model it was read
on (`SLOW_YARDSTICK_MODEL`); on another model, or with no model read, the check prints the
ratio and `no bound decides` and passes, and the part's seconds decide; a failed run of the
yardstick fails on every model. The planted script gains three cases and four mutants of the
model rule each fail it. On `6d7f4d03` on the build node: `gate-selftest: 120 passed, 0
failed`; `task slow` exit 0 with `slow-yardstick slow-test262 1212.1 of 1839.5`, the lane
417.4 s of 900 and `slow-test262` 236.3 of 600. No adversary pass on this correction. The
verdict stands: ready to merge.
