# Wave big-4: slices 13 to 19

One wave of [the wave plan](waves.md), "After slice 4: bigger waves". Opened on 2026-11-29
on the operator's typed order of that evening: "we have a lot compute atm - lets use many
cheaper agents to move fast - lets get 100% coverage tonight". The coordinating session
reads it so: every case of test262 that the runner runs passes, which is slices 13 to 19
delivered (slices 20, 21 and the stage-3 proposals stay excluded from the run); and the
stories of a slice start as soon as its plan has passed the plan critics, with no further
round of acceptance (`approval-record:wave-big-4-slice-13` to `-slice-19`, one per slice).
Skill version 0.26.0 of `aep:implementing`.

The wave runs on the wave branch of wave big-3, `wave/big-3`, and travels in the same pull
request: the organization's forge takes one integration branch per repository. On the base
of the wave (`ce8b09cb`, the join of slice 12) the full run reads `test262 total 53801 8982
7 44812 38722 6088 2`: 38,722 of the 44,812 run cases pass, and 6,087 of the 6,088 that
fail are counted in slices 13 to 19.

## The plans

Each of the seven epics was decomposed on 2026-11-29 on the code of `ce8b09cb`, in its own
worktree, all seven at the same time. The four plan critics read each slice once; the
decomposer revised on their findings and the coordinating session read the revision in
place of a second round (one `review-result:slice-<n>-round-1-panel` per slice holds the
four reviews and that read). Ten rulings of the coordinating session hold for every slice
and are carried by the stories: a range of new host requirement numbers per slice; design
text, the changelog and the planning files are written by the coordinator from a unit's
notes; a design decision is carried by the story that builds the part; compiler goldens
that another unit adds are regenerated on the join; no call is in tail position while a
disposal of `using` is pending; every story names its insertion point in a shared engine
file; a story's guard is its part run and the join's full run guards the rest; the close
of slice 12 took 10 cases out of slices 15 and 19; a story adds few tests of its own; a
test of an earlier slice that a change turns red is named by the story that changes it.

The case lists, guards and counting scripts of a slice are in `docs/plan/slice-<n>/`; the
orders inside a slice are in [the wave plan](waves.md), one section per slice.

## The units

Each unit has a managed worktree `swell-impl-<unit>`, a branch `impl/<unit>`, and its work
files in the directory `wave4/<unit>` of the coordinating session's scratch directory. The
stage is kept current by the coordinator.

| slice | unit | story | stage |
|---|---|---|---|
