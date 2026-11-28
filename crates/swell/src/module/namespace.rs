//! The namespace object of a module record (`#sec-module-namespace-objects`, [[Namespace]] of
//! Table 42; `docs/design/engine.md`, decision 4, "Module records", item 2). Created empty by
//! `story:module-records-loading-and-module-runs`; filled by `story:module-namespace-objects`.

use crate::heap::collect::Mark;

/// The namespace state of one module record; empty until namespace objects are built.
#[derive(Default)]
pub(crate) struct NamespaceState;

impl NamespaceState {
    /// Report what the state holds to the collector, from `ModuleRecord::trace`: nothing yet.
    pub(crate) fn trace(&self, _mark: &mut Mark) {}
}
