---
format: aep.planning-md/3
id: story:the-ess-model-declares-the-kpis-as-indicators
kind: story
status: draft
title: The ESS model declares the KPIs K1 to K9 as indicators
summary: swell's KPIs are worded on the KPI page and generated into the site data; the ESS model holds none, since ESS has no construct for a measured quantity yet. Backlog, waits for the ESS story that adds the construct.
revision: 1
---
## Context

Asked by the operator on 2026-11-29: swell is defined in ESS and its KPIs are defined in
places a later optimisation, simulation or hill-climb can read.

- swell has an ESS model: `spec/system.yaml` (format `ess/37`, system `swell`) with one
  domain, `swell.host` (`spec/domains/host.yaml`), and ten scenario files. It states the
  host interface only; the language is ECMA-262's, held by test262.
- The KPIs K1 to K9 are worded in `website/docs/kpis.md` (definition, unit, direction,
  kind, sources) and in `docs/design/quality-and-comparison.md`. Their values are written
  by `task site-data` into `website/data/engines.json` and `website/data/status.json`,
  and `task site-data-check` fails when a value differs from its regeneration.
- No KPI is in the ESS model. ess 0.99.14 (format `ess/37`) has no construct that
  declares a measured quantity; `kpi` appears only in its UI schema
  (`schemas/ui/ess-ui.schema.yaml`).
- The ESS repository holds the request as its draft
  `story:a-system-declares-an-indicator-a-named-quantity-with-a-unit-a-direction-in-which-it-is-better-and-the-view-field-it-is-read-from`.
  Its proposed form: a system declares an indicator with a name, a unit, the direction in
  which it is better and the view field its value is read from. Four design decisions of
  that draft were open on 2026-11-29.

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered, and it cannot start before the ESS story is delivered.

## Change

To be written when the story is planned. The direction: the model in `spec/` declares
K1 to K9 as indicators in the form ESS delivers, each with the unit and the direction of
`website/docs/kpis.md`; each indicator reads a view field, and the view's value is the
one `task site-data` writes today, so one source feeds the site and the model; the KPI
page takes its unit and direction from the model or a check compares the two.

## Acceptance

To be written when the story is planned. At least: `ess` validates the model with nine
indicators; a check of the gate fails when an indicator's unit or direction differs from
the KPI page; the value an indicator reads for K1 equals the count in
`website/data/status.json` on the same commit.
