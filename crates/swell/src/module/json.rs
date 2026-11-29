//! The synthetic record of a JSON module (`#sec-synthetic-module-records`,
//! `#sec-parse-json-module`, `#sec-create-default-export-synthetic-module`): its default export.
//! A source text module has none (`ModuleRecord::synthetic` is `None`). Created empty by
//! `story:module-records-loading-and-module-runs`; `story:module-linking-and-evaluation` added
//! the four methods the walks of linking and evaluation call for a record of this kind
//! (`link.rs`, `evaluate.rs`); `story:json-modules` fills them and adds ParseJSONModule.
//!
//! ParseJSONModule (`#sec-parse-json-module`) is `? ParseJSON(source)` and then
//! CreateDefaultExportSyntheticModule of the value: ParseJSON is that of `JSON.parse` without a
//! reviver (`builtins/json/parse.rs`, `Agent::json_parse_module_text`), which charges a step
//! per code unit and per value and charges every value to the memory budget; a text that is
//! not JSON throws its `SyntaxError`, of the realm given, which is the current realm while the
//! parse runs. The record is a Module Record with the realm given, no [[HostDefined]], no code
//! and so no request, [[Status]] `New`, and the value, which the record holds for the
//! collector.
//!
//! The draft gives a Synthetic Module Record no [[Status]]; the engine keeps one for every
//! record, so the walks treat a JSON module as they treat any module: loading reads its
//! requests, none, and makes it `Unlinked` with the rest of the graph (`loading.rs`); Link
//! (`#sec-smr-Link`) makes its environment with the one binding `default`, initialized to
//! `undefined`, once, and makes an `Unlinked` module `Linked`; Evaluate (`#sec-smr-Evaluate`)
//! sets the binding to the value (SetSyntheticModuleExport) and makes a `Linked` module
//! `Evaluated`. The environment is made once and not again at a later Link, as the draft's
//! Link would: an importer linked before reads the binding through the environment it
//! resolved, and the binding holds the one value (`docs/design/engine.md`, decision 3,
//! "Modules", item 2). A link of a graph that ends in `Terminated` after it made a JSON module
//! `Linked` sets it back to `Unlinked` with the rest of the graph (HOST-75; `link.rs` puts it on
//! the list it undoes) and keeps its environment, which the next link finds; a JSON module that
//! was `Linked` before that link is not touched.

use alloc::vec::Vec;

use crate::heap::arena::Handle;
use crate::heap::collect::Mark;
use crate::host::agent::Agent;
use crate::host::outcome::{Completion, ModuleStatus, Termination};
use crate::host::{Host, Source};
use crate::interp::frame::SlotValue;
use crate::module::ModuleRecord;
use crate::module::async_eval::AsyncState;
use crate::module::import_meta::ImportMetaState;
use crate::module::link::{ExportName, LinkState};
use crate::module::namespace::NamespaceState;
use crate::value::Value;

/// [[ExportNames]] of a JSON module (`#sec-create-default-export-synthetic-module`, step 2).
const EXPORT_NAMES: &[&str] = &["default"];

/// The synthetic state of a JSON module's record: the value of its text, which Evaluate sets
/// as the binding `default`.
pub(crate) struct SyntheticState {
    default: Value,
}

impl SyntheticState {
    /// Report what the state holds to the collector, from `ModuleRecord::trace`: the value.
    pub(crate) fn trace(&self, mark: &mut Mark) {
        mark.value(self.default);
    }

    /// GetExportedNames() of a Synthetic Module Record (`#sec-smr-getexportednames`): its
    /// [[ExportNames]], « "default" ».
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "story:module-namespace-objects calls it")
    )]
    pub(crate) fn exported_names(&self) -> &'static [&'static str] {
        EXPORT_NAMES
    }

    /// ResolveExport(`name`) of a Synthetic Module Record (`#sec-smr-resolveexport`): slot 0
    /// of the module's environment for `default`, `None` (`null`) for any other name.
    pub(crate) fn resolve_export(&self, name: &ExportName) -> Option<u32> {
        name.same(&ExportName::Static("default")).then_some(0)
    }

    /// Link() of a Synthetic Module Record (`#sec-smr-Link`), which InnerModuleLinking calls for
    /// a module that is not cyclic: the environment with the binding `default`, initialized to
    /// `undefined`, made when the module has none (the module documentation), and an
    /// `Unlinked` module `Linked`.
    pub(crate) fn link<H: Host>(agent: &mut Agent<H>, module: Handle) -> Completion<()> {
        let environment = match agent.heap.modules.get(module) {
            Ok(record) if record.synthetic.is_some() => record.link.environment,
            _ => return Err(agent.fault()),
        };
        let environment = match environment {
            Some(environment) => environment,
            None => agent.new_environment_of(None, 1, None, SlotValue::Value(Value::Undefined))?,
        };
        match agent.heap.modules.get_mut(module) {
            Ok(record) => {
                record.link.environment = Some(environment);
                if record.status == ModuleStatus::Unlinked {
                    record.status = ModuleStatus::Linked;
                }
                Ok(())
            }
            Err(_) => Err(agent.fault()),
        }
    }

    /// Evaluate() of a Synthetic Module Record (`#sec-smr-Evaluate`), which InnerModuleEvaluation
    /// calls for a module that is not cyclic (EvaluateModuleSync): its evaluation steps,
    /// SetSyntheticModuleExport(module, "default", value) (`#sec-setsyntheticmoduleexport`),
    /// set the binding of its environment, and a `Linked` module is `Evaluated`. A module that
    /// was not linked has no environment, a broken invariant.
    pub(crate) fn evaluate<H: Host>(agent: &mut Agent<H>, module: Handle) -> Completion<()> {
        let (environment, value) = match agent.heap.modules.get_mut(module) {
            Ok(ModuleRecord {
                status,
                link:
                    LinkState {
                        environment: Some(environment),
                        ..
                    },
                synthetic: Some(state),
                ..
            }) => {
                if *status == ModuleStatus::Linked {
                    *status = ModuleStatus::Evaluated;
                }
                (*environment, state.default)
            }
            _ => return Err(agent.fault()),
        };
        let slot = agent
            .heap
            .environments
            .get_mut(environment)
            .ok()
            .and_then(|record| record.slots.first_mut());
        match slot {
            Some(slot) => {
                *slot = SlotValue::Value(value);
                Ok(())
            }
            None => Err(agent.fault()),
        }
    }
}

impl<H: Host> Agent<H> {
    /// ParseJSONModule(`source`) (`#sec-parse-json-module`) in `realm`, the current realm while
    /// it runs: the record CreateDefaultExportSyntheticModule makes of the value of ParseJSON
    /// (the module documentation). A text that is not JSON throws a `SyntaxError` of `realm`;
    /// a text over the step or the memory budget ends the run.
    pub(crate) fn parse_json_module_in(
        &mut self,
        realm: Handle,
        source: Source<'_>,
    ) -> Completion<Handle> {
        let before = self.realm_slot();
        self.set_realm_slot(Some(realm));
        let value = self.json_module_value(source);
        self.set_realm_slot(before);
        let value = value?;
        let record = ModuleRecord {
            realm: Some(realm),
            compiled: None,
            host_defined: None,
            templates: Vec::new(),
            status: ModuleStatus::New,
            loaded: Vec::new(),
            visited_by: 0,
            link: LinkState::default(),
            namespace: NamespaceState,
            async_eval: AsyncState,
            import_meta: ImportMetaState,
            synthetic: Some(SyntheticState { default: value }),
        };
        match crate::heap::store_charged(
            &mut self.heap.accounting,
            &mut self.heap.modules,
            record,
            0,
        ) {
            Ok(handle) => Ok(handle),
            Err(_) => Err(self.terminate(Termination::MemoryBudget)),
        }
    }

    /// ParseJSON of `source`: UTF-16 code units are read where they are; UTF-8 is copied to
    /// code units first, the copy charged to the memory budget while the parse reads it, as
    /// ParseModule copies its source (`script.rs`).
    fn json_module_value(&mut self, source: Source<'_>) -> Completion<Value> {
        match source {
            Source::Utf16(units) => self.json_parse_module_text(units),
            Source::Utf8(_) => {
                let copy = self.copied_source(source)?;
                let value = self.json_parse_module_text(&copy.units);
                self.credit_source_copy(copy);
                value
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::host::Source;
    use crate::host::hooks::test_host::{agent_with_realm, enter};
    use crate::host::outcome::{Abrupt, Termination};

    /// ParseJSON in ParseJSONModule spends a step per code unit of the text and a step per
    /// value it makes, as `JSON.parse` does: `[1, {"a": 2}]` has 13 code units and 4 values (the
    /// array, `1`, the object, `2`; a key is no value). With one step less than that the parse
    /// ends in `StepBudget`; with that count it makes the module.
    #[test]
    fn a_json_module_spends_a_step_per_code_unit_and_per_value() {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let handle = agent.heap.roots.get_realm(&realm.0).unwrap();
        let text = Source::Utf8("[1, {\"a\": 2}]");
        agent.steps = 0;
        assert!(agent.parse_json_module_in(handle, text).is_ok());
        assert_eq!(agent.steps, 17);
        agent.steps = 0;
        agent.limits.steps_per_entry = 16;
        assert!(matches!(
            agent.parse_json_module_in(handle, text),
            Err(Abrupt::Terminated(Termination::StepBudget))
        ));
        agent.termination = None;
        agent.steps = 0;
        agent.limits.steps_per_entry = 17;
        assert!(agent.parse_json_module_in(handle, text).is_ok());
    }
}
