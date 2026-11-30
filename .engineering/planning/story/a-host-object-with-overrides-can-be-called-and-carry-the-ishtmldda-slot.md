---
format: aep.planning-md/3
id: story:a-host-object-with-overrides-can-be-called-and-carry-the-ishtmldda-slot
kind: story
status: draft
title: A host object with overrides can be called and carry the [[IsHTMLDDA]] slot
summary: The slot is a flag of a host function and a host object with overrides is not callable, so an embedder cannot build document.all. Found by the read of the IsHTMLDDA unit. Backlog, after the planned waves.
revision: 1
---
## Context

Found by the coordinator's read of the unit of `story:annexb-html-dda` (wave big-4) on
2026-11-30.

- That story delivered the [[IsHTMLDDA]] internal slot (B.3.6 of ECMA-262) as a flag of a
  host function: `Cx::new_html_dda_function` makes a host function that is `"undefined"`
  to `typeof`, `false` to ToBoolean and equal to `null` and `undefined` under `==`
  (`docs/design/host-interface.md`, HOST-320).
- The object the slot exists for is `document.all` of a browser: callable, with the slot,
  and with indexed and named properties the host computes on each read.
- A host object with overrides (`HostObjectSpec`, section 15 of
  `docs/design/host-interface.md`) answers property reads through the host and is not
  callable. A host function is callable and has ordinary properties only.
- So an embedder cannot build `document.all` yet: no object is callable, carries the
  slot and answers [[Get]] through the host at once. `docs/design/engine.md`, paragraph
  "[[IsHTMLDDA]]", says so and names a story of the backlog; this is that story.
- No case of the pinned checkout of test262 needs it: `$262.IsHTMLDDA` is a host
  function.

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered.

## Change

To be written when the story is planned. The direction: a host object with overrides
gains an optional [[Call]] (steps and data, as a host function has them) and the
[[IsHTMLDDA]] flag, both chosen when the object is made and fixed after; the three places
that read the flag (`typeof`, ToBoolean, the loose equality with `null` and `undefined`)
read it from either kind of object through one function.

## Acceptance

To be written when the story is planned. At least: one host object that is called,
answers an indexed read through its override and is `"undefined"` to `typeof`, with a test
of each of the three operations and of the call; a host object with overrides made
without [[Call]] is still not callable; the requirement has a line in
`docs/design/host-interface.md` and in `conformance/host/requirements.txt`; no run of
test262 that passed fails.
