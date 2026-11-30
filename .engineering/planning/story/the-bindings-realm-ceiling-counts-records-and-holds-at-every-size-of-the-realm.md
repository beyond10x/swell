---
format: aep.planning-md/3
id: story:the-bindings-realm-ceiling-counts-records-and-holds-at-every-size-of-the-realm
kind: story
status: active
title: The bindings-realm ceiling counts records and holds at every size of the realm
summary: HOST-187's ceiling bounds the rise of heap_bytes(), arena growth included, and reads 534,941 of 506,112 once the global object has 200 properties more; the ceiling bounds live_bytes() under a name that says so, and the test holds at every size the lane slow runs.
revision: 3
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T09:48:35Z", actor: "human:operator", revision: 2, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-30T09:48:36Z", actor: "human:operator", revision: 3, executor: "agent:coordinator"}
---
## Context

Decision 14 of `docs/design/host-interface.md` gives a host four ceilings for the cost of its
bindings (`crates/swell/src/host/limits.rs`). Three bound `live_bytes()`. The fourth,
`BINDINGS_REALM_HEAP_BYTES` = 506,112, bounds the rise of `heap_bytes()` when a realm of 300
host functions and 40 host objects with 600 definitions is added to the realm `create_realm`
made, "arena growth included" (HOST-187, test
`host_objects::host_187_a_realm_of_300_host_functions_and_40_host_objects`).

Read on 2026-11-30 in wave big-4 by the unit of
`story:the-tests-that-read-the-realms-room-hold-at-every-size-of-the-realm`, in the lane
`slow` (`task test-realm-sizes`, each test with `k` properties more on the global object):

- k = 0, 4, 11, 17, 38, 64, 128: the test is green in both modes.
- k = 200: the realm raises `heap_bytes()` by 534,941, over 506,112. Red in both modes.
- k = 400: 618,909. Red in both modes.

The pass over that unit read the same build with a probe of its own:

- k = 0: `heap_bytes()` rises by 398,621, `live_bytes()` by 305,398; the arenas hold
  178,084 bytes free after the build.
- k = 128: 347,549 and 311,670; 250,380 free.
- k = 200: 534,941 and 311,670; 456,068 free.
- k = 400: 618,909 and 311,670; 474,236 free.

The cause the unit names, and the pass over that unit confirmed as growth of the arenas and no
leak: an arena doubles when it is full, so the bytes one doubling adds are set by what the
arena held before the bindings came. The realm of `create_realm` sets that. The rise of
`heap_bytes()` is the bytes of the new records plus the free room the last doublings left,
and the second part moves with the size of the realm. The ceiling was fitted to the realm at
one size. The engine's own realm grows with every story that adds a builtin, so the test
goes red on some later commit without any change to host functions, host objects or
properties. That unit could change neither the engine's constant nor the design text.

The session that decides for the operator took the direction: the ceiling counts the records
(`live_bytes()`), not the arenas' free room, and the release names the change under the
changelog's Host interface heading.

## Domain relations

- None new.

## Change

- `crates/swell/src/host/limits.rs`: the fourth ceiling bounds the rise of `live_bytes()`.
  It is named for what it bounds, `BINDINGS_REALM_LIVE_BYTES`; `BINDINGS_REALM_HEAP_BYTES`
  is removed (the engine has no release that froze the name; the changelog names the
  removal). Its value is measured again by the rule of the other three: the rise the test
  measures plus an eighth, rounded up to a multiple of 64. Its doc comment says what the
  host can and cannot take from it: the records' bytes at every size of the realm; the rise
  of `heap_bytes()` is that plus the free room of the arenas after their last doubling, at
  most the capacity the arenas had before the bindings came, which the host reads from its
  own agent (`heap_bytes()` less `live_bytes()` after `create_realm` is the room already
  free, not the bound).
- `crates/swell/tests/host_objects.rs`, `host_187…`: the rise compared with the ceiling is
  the rise of `live_bytes()` from the reading after `create_realm` to the reading after the
  bindings, both after two collections with every binding rooted. The test still prints the
  rise of `heap_bytes()` in its `host-ceilings measured` line, as a reading with no bound.
  The second half of the test stays: the roots dropped, `live_bytes()` back at its value
  from before `create_realm`, and the realm built again leaves `heap_bytes()` at most where
  the first build left it.
- `docs/design/host-interface.md`, decision 14: the paragraph "What a host function, a host
  object and a property cost" and the line of HOST-187 say `live_bytes()`, the new name and
  the new value, and one sentence says why the rise of `heap_bytes()` has no constant (the
  arenas double, and the realm sets the size of a doubling). The unit edits these two
  places, since a test compares the values written there with the constants;
  `conformance/host/surface.txt` and the line of HOST-187 in
  `conformance/host/requirements.txt` follow by their tasks.
- `CHANGELOG.md`, under the Host interface heading of the release in work: the constant
  removed, the constant added with its value and what it bounds, the two readings at
  k = 200 and k = 400 that showed the old ceiling moving with the realm.
- No change to an arena, to a charge or to what `heap_bytes()` and `live_bytes()` read.

## Acceptance

- The test is green in the default mode and with a collection at every safe point, in the
  gate and in `task test-realm-sizes` at every k the lane runs and at k = 400.
- A mutant that leaks one record a host function (64 bytes kept after the function is
  freed, or a box not credited) turns the test red at k = 0 and at k = 200: the report
  names the mutant and the assertion that fails.
- The rise of `live_bytes()` the test reads is the same number at k = 0 and at k = 200, or
  the report names the bytes that differ and the records that own them.
- The test that compares the design text with the constants reads the new name and value.
- The lane `slow` has no red test of `host_objects` on the unit's head.
