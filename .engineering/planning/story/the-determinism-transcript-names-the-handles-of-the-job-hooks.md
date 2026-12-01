---
format: aep.planning-md/3
id: story:the-determinism-transcript-names-the-handles-of-the-job-hooks
kind: story
status: draft
title: The determinism transcript names the handles of the job hooks
summary: The transcript of the determinism tests does not name the callback of host_make_job_callback or the realms of host_prepare_to_run_job and host_enqueue_promise_job. Backlog, found by the adversary of the module determinism unit of wave big-3.
revision: 1
---
## Context

Found by the adversary of `story:module-determinism-and-emulated-loading` (wave big-3,
slice 11) on 2026-11-29, on the unit's branch cut from `wave/big-3` at `11b6b0bc`.

- The determinism tests (`crates/swell/tests/determinism.rs`, HOST-133 for scripts and
  HOST-159 for modules) write a transcript of every hook call and compare it between two
  agents of one process and with two child processes.
- That unit made the job hooks write what is a function of the corpus and printable: the
  state of the promise and the kind and message of the reason at the rejection tracker,
  how `host_call_job_callback` answered, and `normal` or the throw at
  `host_clean_up_after_job`.
- Three arguments are still not in the transcript, since each is a handle with no stable
  text: the callback of `host_make_job_callback`, the realm of `host_prepare_to_run_job`
  and the realm of `host_enqueue_promise_job` (the line says only whether there is one).
- An engine that handed a job the realm of another creation, or made a callback record of
  another function, would write the same transcript.

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered.

## Change

To be written when the story is planned. The direction: the transcript names each realm by
its creation index of the agent, which the host knows from its own `create_realm` calls,
and each callback by the `name` of its function or by the index of the
`host_make_job_callback` call that made it; `host_call_job_callback` then writes which
callback it was handed. A corpus with two realms makes the lines differ.

## Acceptance

To be written when the story is planned. At least: a mutant that hands
`host_prepare_to_run_job` the realm of another creation fails HOST-133 or HOST-159; a
mutant that calls another callback than the one made fails one of them; the transcript
holds no address and no handle; both tests stay under their CPU bounds.
