//! ContinueDynamicImport (`#sec-ContinueDynamicImport`): the continuation of a load whose
//! payload is the PromiseCapability Record of an `import()` (`LoadPayload::Dynamic`,
//! `docs/design/engine.md`, decision 3, "Modules", item 5). Created by
//! `story:module-records-loading-and-module-runs`; its body is `story:dynamic-import`'s.

use crate::heap::arena::Handle;
use crate::host::Host;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::module::loading::Capability;
use crate::value::Value;

impl<H: Host> Agent<H> {
    /// ContinueDynamicImport of the `import()` whose capability is `capability` with `result`.
    /// No payload of that kind is made before `story:dynamic-import`, so reaching this is a
    /// broken engine invariant: the run ends in `Terminated(EngineFault)` (decision 10).
    pub(crate) fn continue_dynamic_import(
        &mut self,
        capability: Capability,
        result: Result<Handle, Value>,
    ) -> Completion<()> {
        drop((capability, result));
        Err(self.fault())
    }
}
