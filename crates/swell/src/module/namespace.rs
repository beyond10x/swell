//! The namespace object of a module record (`#sec-module-namespace-objects`, [[Namespace]] of
//! Table 42; `docs/design/engine.md`, decision 4, "Module records", item 2), and
//! GetModuleNamespace (`#sec-getmodulenamespace`). Created empty by
//! `story:module-records-loading-and-module-runs`; filled by `story:module-namespace-objects`.
//! The object is made at the first GetModuleNamespace of the module and kept in its record for
//! the record's life; the object keeps the record alive in turn (`object/module_namespace.rs`).
//!
//! Steps and memory: GetExportedNames and ResolveExport spend theirs (`module/link.rs`, "Steps");
//! the list of names with their resolutions is charged before it is reserved, and the sort and
//! the object are ModuleNamespaceCreate's (`object/module_namespace.rs`).

use crate::heap::accounting::ChargedVec;
use crate::heap::arena::Handle;
use crate::heap::collect::Mark;
use crate::host::Host;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::module::link::{ExportName, Resolution};
use crate::object::module_namespace::Export;
use crate::object::property::Key;
use crate::value::ObjectRef;

/// The namespace state of one module record: [[Namespace]], once made.
#[derive(Default)]
pub(crate) struct NamespaceState {
    pub(crate) object: Option<ObjectRef>,
}

impl NamespaceState {
    /// Report what the state holds to the collector, from `ModuleRecord::trace`: the namespace.
    pub(crate) fn trace(&self, mark: &mut Mark) {
        if let Some(namespace) = self.object {
            mark.object(namespace);
        }
    }
}

impl<H: Host> Agent<H> {
    /// GetModuleNamespace(`module`) (`#sec-getmodulenamespace`): [[Namespace]] of the module,
    /// made at the first call from the names of GetExportedNames that ResolveExport answers
    /// with a ResolvedBinding Record (an unresolvable or ambiguous name is left out, step 3.c),
    /// each with its resolution, and kept in the record (step 3.d).
    pub(crate) fn get_module_namespace(&mut self, module: Handle) -> Completion<ObjectRef> {
        // 2. Let namespace be module.[[Namespace]].
        let kept = match self.heap.modules.get(module) {
            Ok(record) => record.namespace.object,
            Err(_) => return Err(self.fault()),
        };
        if let Some(namespace) = kept {
            return Ok(namespace);
        }
        // 3.a. Let exportedNames be module.GetExportedNames().
        let names = self.exported_names(module)?;
        // 3.b, 3.c. The names ResolveExport resolves, with their resolutions.
        let mut exports: ChargedVec<Export> = self.new_charged_vec(names.len())?;
        for name in names.iter() {
            let key = self.export_key(name)?;
            match self.resolve_export(module, name.clone())? {
                resolution @ (Resolution::Binding { .. } | Resolution::Namespace(_)) => {
                    if exports.push(Export { key, resolution }).is_err() {
                        return Err(self.fault());
                    }
                }
                Resolution::Null | Resolution::Ambiguous => {}
            }
        }
        drop(names);
        // 3.d. Set namespace to ModuleNamespaceCreate(module, unambiguousNames).
        let namespace = self.module_namespace_create(module, exports)?;
        match self.heap.modules.get_mut(module) {
            Ok(record) => record.namespace.object = Some(namespace),
            Err(_) => return Err(self.fault()),
        }
        Ok(namespace)
    }

    /// The property key of the export name `name`: that of its String constant, or of the
    /// name of the synthetic kind.
    fn export_key(&mut self, name: &ExportName) -> Completion<Key> {
        match name {
            ExportName::Code(compiled, index) => self.string_key_of(compiled, *index),
            ExportName::Static(text) => self.name_key(text),
        }
    }
}
