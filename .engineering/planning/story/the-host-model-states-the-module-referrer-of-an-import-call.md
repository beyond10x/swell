---
format: aep.planning-md/3
id: story:the-host-model-states-the-module-referrer-of-an-import-call
kind: story
status: draft
title: The host model states the module referrer of an import call
summary: The model's comment says the referrer of a load requested by import() is a script or a realm; in a module body it is the module, and the target answers such a request as a stated load. Backlog, found by the adversary of the close of slice 11.
revision: 1
---
## Context

Found by the adversary of `story:slice-11-conformance-close` (wave big-3, slice 11) on
2026-11-29, on the unit's branch cut from `wave/big-3` at `5f09f906`.

- The model of the host interface states one pending call of HostLoadImportedModule as
  `swell.host.ModuleLoad` (`spec/domains/host.yaml`). The comment above it (line 298 on
  that base) says: the referrer of a load requested by `import()` is a Script Record or a
  Realm Record, its payload a PromiseCapability Record, and only a module referrer is
  stated.
- An `import()` in a module body has that module as its referrer
  (`story:dynamic-import`, GetActiveScriptOrModule). The conformance target records the
  module's id for such a request, and the await of a module load answers it as a
  `ModuleLoad` the model states, although its payload is a promise capability.
- So the comment's first sentence is wrong for a module body, and the model does not tell
  a request of LoadRequestedModules from a request of `import()` with the same referrer.
  The close of slice 11 added two tests of the target that hold what the target does
  today; no scenario of the suite reaches it.

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered.

## Change

To be written when the story is planned. The direction: the model states the payload of a
load (a graph loading state or a promise capability) or leaves the `import()` request
unmapped by its payload, not by its referrer; the comment names the three referrers; the
target answers the await with the request the model means; the count of `UNMAPPED`
markers that the requirements check prints moves only as the story states.

## Acceptance

To be written when the story is planned. At least: the model's sentence on the referrer
of an `import()` holds for a module body; a test of the target with an `import()` and a
static request of one module shows which of the two the await answers; the suite's
counts of scenarios are named before and after.
