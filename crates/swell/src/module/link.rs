//! The link and evaluation state of a module record (`#sec-cyclic-module-records`, Table 44;
//! `docs/design/engine.md`, decision 4, "Module records", item 2): the module environment,
//! [[DFSIndex]], [[DFSAncestorIndex]], [[CycleRoot]], [[EvaluationError]],
//! [[TopLevelCapability]] and the flag `module_terminated` (decision 3, "Modules", item 6).
//! Created empty by `story:module-records-loading-and-module-runs`; filled by
//! `story:module-linking-and-evaluation`.

use crate::heap::collect::Mark;

/// The link and evaluation state of one module record; empty until linking is built.
#[derive(Default)]
pub(crate) struct LinkState;

impl LinkState {
    /// Report what the state holds to the collector, from `ModuleRecord::trace`: nothing yet.
    pub(crate) fn trace(&self, _mark: &mut Mark) {}
}
