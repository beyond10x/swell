---
format: aep.planning-md/3
id: story:the-compare-page-shows-a-refused-row-as-refused
kind: story
status: draft
title: The compare page shows a refused row as refused
summary: 'The page has no cell status for a refusal: a row the engine refused reads not measured with the engine''s line as its reason. Found by the unit that put the engine into the benchmark harness. Backlog, after the planned waves.'
revision: 1
---
## Context

Found by the unit of `story:swell-in-the-benchmarks` (wave big-4) on 2026-11-30, when the
compare page took the rows of the engine.

- A result file marks a row `refused` when the engine ended with a normal non-zero exit and
  its own line "is not supported before slice N". The release 0.12.0 has 15 such rows in
  `bench/results/2026-11-30-baa31eea.json` (14 benchmarks of are-we-fast-yet and their
  geomean).
- The compare page has no cell status for it. `CellStatus` in
  `website/src/data/engines.ts` knows measured, published, documented, not-measured,
  not-applicable and unknown; `result_cell` in `taskfiles/site-engines.jq` turns every row
  that is not `measured` into `notm(<reason>)`.
- So a refusal reads "not measured" on the page, with the engine's line as its reason. The
  story asks that a refused row is not read as a row nobody measured.

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered.

## Change

To be written when the story is planned. The direction: a status `refused` in
`CellStatus`, in `Value` of `website/src/pages/compare.tsx` (its word and class) and in
`result_cell`, which keeps the row's status.

## Acceptance

To be written when the story is planned. At least: a planted script of the page's data
shows that a refused row keeps its status and its reason in `website/data/engines.json`;
the site builds; the page shows the word for the release's are-we-fast-yet cells.
