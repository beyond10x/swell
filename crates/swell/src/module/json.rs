//! The synthetic record of a JSON module (`#sec-synthetic-module-records`,
//! `#sec-parse-json-module`): its default export. A source text module has none
//! (`ModuleRecord::synthetic` is `None`). Created empty by
//! `story:module-records-loading-and-module-runs`; `story:module-linking-and-evaluation` added
//! the four methods the walks of linking and evaluation call for a record of this kind
//! (`link.rs`, `evaluate.rs`), each answering as a synthetic module with no export does;
//! `story:json-modules` fills them.

use crate::heap::arena::Handle;
use crate::heap::collect::Mark;
use crate::host::Host;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::module::link::ExportName;

/// The synthetic state of a JSON module's record; empty until JSON modules are built.
#[derive(Default)]
pub(crate) struct SyntheticState;

impl SyntheticState {
    /// Report what the state holds to the collector, from `ModuleRecord::trace`: nothing yet.
    pub(crate) fn trace(&self, _mark: &mut Mark) {}

    /// GetExportedNames() of a Synthetic Module Record (`#sec-smr-getexportednames`): its
    /// [[ExportNames]]; none yet.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "story:module-namespace-objects calls it")
    )]
    pub(crate) fn exported_names(&self) -> &'static [&'static str] {
        &[]
    }

    /// ResolveExport(`name`) of a Synthetic Module Record (`#sec-smr-resolveexport`): the slot
    /// of the module's environment that binds a name of [[ExportNames]], `None` (`null`) for
    /// any other; none yet.
    pub(crate) fn resolve_export(&self, _name: &ExportName) -> Option<u32> {
        None
    }

    /// Link() of a Synthetic Module Record (`#sec-smr-Link`), which InnerModuleLinking calls for
    /// a module that is not cyclic: nothing to do yet.
    pub(crate) fn link<H: Host>(agent: &mut Agent<H>, module: Handle) -> Completion<()> {
        let _ = (agent, module);
        Ok(())
    }

    /// Evaluate() of a Synthetic Module Record (`#sec-smr-Evaluate`), which InnerModuleEvaluation
    /// calls for a module that is not cyclic (EvaluateModuleSync): nothing to do yet.
    pub(crate) fn evaluate<H: Host>(agent: &mut Agent<H>, module: Handle) -> Completion<()> {
        let _ = (agent, module);
        Ok(())
    }
}
