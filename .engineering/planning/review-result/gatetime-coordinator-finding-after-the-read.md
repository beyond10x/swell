---
format: aep.planning-md/3
id: review-result:gatetime-coordinator-finding-after-the-read
kind: review-result
status: active
title: 'Coordinator''s finding on the unit gatetime after the read: the read gave the lane''s two forge readings in the wrong order; the lane''s last reading is under its bound and no story is filed'
relations:
- reviews: story:the-gate-test-steps-end-within-their-budget-on-a-loaded-node
revision: 1
---
After the read and the merge (2026-11-30). A finding of my own on my read above: it gives
the lane's two forge readings in the wrong order, and its sentence "The lane gets a story of
its own" follows from that order. Read again in the two run logs:

- Run 46247667714, started 2026-11-29 09:43 UTC, before the unit of
  `story:slow-test262-keeps-room-under-its-bound-on-the-slower-runner`: `slow-time lane 955.5
  of 900, longest part slow-test262 624.0 of 600`. Red. That story's unit answered it.
- Run 46310840370, started 2026-11-29 21:12 UTC, on the pushed head of the wave branch
  (`23a06a16`), after that unit: `slow-time lane 833.1 of 900, longest part slow-test262 503.5
  of 600`. Green, 66.9 s under the lane's bound.

So the lane's last reading on the forge is under its bound, and the lane passed its bound
before the unit of the other story, which cut it. No new story is filed. The story named
above is active and asks for `slow-test262` at or under 480 s on that runner; 503.5 s does
not meet it. Its round 2 (the release runner built before the lane's background builds) is
on the wave branch and has no forge reading. The gate-time unit adds 10.6 to 14.3 s to the
lane (its part `slow-test-collect`, read on 4 test threads on the build node). The next
push of the wave branch gives the reading of both; a part over 480 s there opens round 3 of
that story.

The section "As delivered" of the gate-time story is corrected in the same commit. The
verdict of the read stands.
