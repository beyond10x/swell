//! Module namespace exotic objects (ECMA-262 10.4.6, `#sec-module-namespace-exotic-objects`),
//! `story:module-namespace-objects`: [[Module]] and [[Exports]] (Table 29), ModuleNamespaceCreate
//! (`#sec-modulenamespacecreate`), and the internal methods the dispatch of `object/mod.rs` calls
//! for a namespace. [[GetPrototypeOf]] (null, 10.4.6.1), [[SetPrototypeOf]]
//! (SetImmutablePrototype, 10.4.6.2), [[IsExtensible]] (false, 10.4.6.3), [[PreventExtensions]]
//! (true, 10.4.6.4) and [[Set]] (false, 10.4.6.9) answer in the dispatch itself; the other six
//! are here. GetModuleNamespace (`#sec-getmodulenamespace`) is `module/namespace.rs`.
//!
//! [[Exports]]. Each name is kept as its property key (an array index or an atom, as every key
//! is) with the resolution ResolveExport answered for it when the namespace was made. The note to
//! [[Get]] (10.4.6.8) allows that: ResolveExport of a name in a loaded graph answers the same
//! each time, since a module's entries and its [[LoadedModules]] never change. The environment
//! of a binding is read at each access, since a link that failed and runs again gives a module a
//! new environment. The list is sorted by code units (`#sec-modulenamespacecreate`, step 6;
//! [`Agent::key_order`]) by a bottom-up merge sort through a second list as long, charged before
//! it is reserved and freed when the sort ends, with n steps charged before each pass of at most
//! n comparisons (`docs/design/engine.md`, "The step budget"). A lookup of a name is a binary
//! search of the list, one step per name it compares, charged before the comparison.
//!
//! Memory. The list keeps the charge it was made with (`ChargedVec`), given back when the object
//! is freed; the box of the slots is charged before it is made and recorded in the object's
//! `Grown`.
//!
//! The record of a namespace keeps [[Prototype]] null and [[Extensible]] true, as
//! MakeBasicObject makes it: every method that reads either is answered here or in the
//! dispatch, and the ordinary methods a Symbol key goes to read extensibility through
//! [[IsExtensible]]. Its one property is `%Symbol.toStringTag%` (28.3.1). No method of a
//! namespace runs ECMAScript code.
//!
//! Kind site of the collector: [`ModuleNamespace::trace`] reports [[Module]] and the keys of
//! [[Exports]]; the module of each resolution is reached from [[Module]].

use alloc::boxed::Box;
use core::cmp::Ordering;

use super::property::{Descriptor, Key, Property, Slot};
use super::{KeyList, ObjectKind};
use crate::env::ImportAccess;
use crate::heap::accounting::ChargedVec;
use crate::heap::arena::Handle;
use crate::heap::collect::{Item, Mark};
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host};
use crate::interp::frame::ImportTarget;
use crate::module::link::Resolution;
use crate::value::{ObjectRef, Value};

/// One name of [[Exports]]: its property key, and the resolution ResolveExport answered for it,
/// a binding or NAMESPACE.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Export {
    pub(crate) key: Key,
    pub(crate) resolution: Resolution,
}

/// A module namespace exotic object's slots (Table 29), in a box, so that the kind is as small
/// as a pointer.
pub(crate) struct ModuleNamespace(Box<Slots>);

/// [[Module]] and [[Exports]], sorted by code units.
struct Slots {
    module: Handle,
    exports: ChargedVec<Export>,
}

impl ModuleNamespace {
    /// Kind site of the collector: [[Module]], so that the namespace keeps its module alive, and
    /// the key of each export. The module a resolution names needs no push: ResolveExport finds
    /// it through the requests of [[Module]] only (indirect and star exports), so the walk of the
    /// loaded modules of the records from [[Module]] reaches it.
    pub(crate) fn trace(&self, mark: &mut Mark) {
        mark.count("object/module_namespace.rs ModuleNamespace::trace");
        mark.push(Item::Module(self.0.module));
        for export in &self.0.exports {
            export.key.trace(mark);
        }
    }

    /// A namespace of `module` with no export, for the tests of the collector.
    #[cfg(test)]
    pub(crate) fn for_test(module: Handle) -> ModuleNamespace {
        ModuleNamespace(Box::new(Slots {
            module,
            exports: ChargedVec::new(),
        }))
    }
}

/// The code units of the array index `index` (its decimal digits), written at the end of `out`.
fn index_units(index: u32, out: &mut [u16; 10]) -> &[u16] {
    let mut at = out.len();
    let mut rest = index;
    while let Some(next) = at.checked_sub(1) {
        at = next;
        if let Some(unit) = out.get_mut(at) {
            *unit = u16::from(b'0').saturating_add(u16::try_from(rest % 10).unwrap_or(0));
        }
        rest /= 10;
        if rest == 0 {
            break;
        }
    }
    out.get(at..).unwrap_or_default()
}

/// Merge the sorted runs `left` and `right` into `out`, as long as both, by `order`; a
/// comparison `order` cannot make sets `failed`.
fn merge(
    left: &[Export],
    right: &[Export],
    out: &mut [Export],
    order: impl Fn(Key, Key) -> Option<Ordering>,
    failed: &mut bool,
) {
    let mut left = left.iter().copied().peekable();
    let mut right = right.iter().copied().peekable();
    for slot in out {
        let next = match (left.peek(), right.peek()) {
            (Some(a), Some(b)) => match order(b.key, a.key) {
                Some(Ordering::Less) => right.next(),
                Some(_) => left.next(),
                None => {
                    *failed = true;
                    left.next()
                }
            },
            (Some(_), None) => left.next(),
            (None, _) => right.next(),
        };
        if let Some(export) = next {
            *slot = export;
        }
    }
}

impl<H: Host> Agent<H> {
    /// The order of two String keys by their code units (`#sec-modulenamespacecreate`, step 6,
    /// "lexicographic code unit order"): an array index by its decimal digits, an atom by its
    /// record, compared in place. `None` for a Symbol or an atom that is not there.
    pub(crate) fn key_order(&self, a: Key, b: Key) -> Option<Ordering> {
        let strings = &self.heap.strings;
        let (mut x, mut y) = ([0u16; 10], [0u16; 10]);
        Some(match (a, b) {
            (Key::Index(a), Key::Index(b)) => index_units(a, &mut x).cmp(index_units(b, &mut y)),
            (Key::String(a), Key::String(b)) => strings
                .get(a.handle)
                .ok()?
                .cmp_string(strings.get(b.handle).ok()?),
            (Key::String(a), Key::Index(b)) => strings
                .get(a.handle)
                .ok()?
                .cmp_units(index_units(b, &mut y)),
            (Key::Index(a), Key::String(b)) => strings
                .get(b.handle)
                .ok()?
                .cmp_units(index_units(a, &mut x))
                .reverse(),
            (Key::Symbol(_), _) | (_, Key::Symbol(_)) => return None,
        })
    }

    /// Sort `exports` by code units (the module documentation, "[[Exports]]"): a bottom-up
    /// merge sort through a second list as long, charged before it is reserved; n steps
    /// charged before each pass.
    fn sort_exports(&mut self, exports: &mut ChargedVec<Export>) -> Completion<()> {
        let length = exports.len();
        if length < 2 {
            return Ok(());
        }
        let mut buffer: ChargedVec<Export> = self.new_charged_vec(length)?;
        if buffer.extend_from_slice(exports).is_err() {
            return Err(self.fault());
        }
        let mut width: usize = 1;
        while width < length {
            self.charge_steps(u64::try_from(length).unwrap_or(u64::MAX))?;
            let run = width.saturating_mul(2);
            let mut failed = false;
            for (pair, out) in exports.chunks(run).zip(buffer.chunks_mut(run)) {
                let (left, right) = pair.split_at(width.min(pair.len()));
                merge(left, right, out, |a, b| self.key_order(a, b), &mut failed);
            }
            if failed {
                return Err(self.fault());
            }
            core::mem::swap(exports, &mut buffer);
            width = run;
        }
        Ok(())
    }

    /// ModuleNamespaceCreate (`#sec-modulenamespacecreate`) of `module` with `exports`, each
    /// name with its resolution: the names sorted (step 6), the object made with its slots
    /// (steps 3 to 7) and its `%Symbol.toStringTag%` (step 8, 28.3.1). The caller sets
    /// [[Namespace]] (step 9).
    pub(crate) fn module_namespace_create(
        &mut self,
        module: Handle,
        mut exports: ChargedVec<Export>,
    ) -> Completion<ObjectRef> {
        self.sort_exports(&mut exports)?;
        let bytes = u64::try_from(size_of::<Slots>()).unwrap_or(u64::MAX);
        self.charge_bytes(bytes)?;
        let slots = ModuleNamespace(Box::new(Slots { module, exports }));
        let namespace = match self.allocate_object(None, ObjectKind::ModuleNamespace(slots)) {
            Ok(namespace) => namespace,
            Err(abrupt) => {
                self.heap.accounting.credit(bytes);
                return Err(abrupt);
            }
        };
        self.record_grown(namespace, bytes)?;
        let Some(symbols) = self.well_known() else {
            return Err(self.fault());
        };
        let tag = self.new_string_str("Module")?;
        self.add_property(
            namespace,
            Key::Symbol(symbols.to_string_tag),
            Property::data(Value::String(tag), false, false, false),
        )?;
        Ok(namespace)
    }

    /// [[Exports]] of the namespace `namespace`, or `None` for another object.
    fn exports_of(&self, namespace: ObjectRef) -> Option<&[Export]> {
        match &self.heap.objects.get(namespace.handle).ok()?.kind {
            ObjectKind::ModuleNamespace(slots) => Some(&slots.0.exports),
            _ => None,
        }
    }

    /// The export of `namespace` named by the String key `key` ("exports contains P"), by a
    /// binary search of [[Exports]]: one step per name compared, charged before it.
    fn namespace_export(&mut self, namespace: ObjectRef, key: Key) -> Completion<Option<Export>> {
        let Some(count) = self.exports_of(namespace).map(<[Export]>::len) else {
            return Err(self.fault());
        };
        let (mut low, mut high) = (0, count);
        while low < high {
            self.charge_steps(1)?;
            let middle = low + (high - low) / 2;
            let export = self
                .exports_of(namespace)
                .and_then(|exports| exports.get(middle).copied());
            let order = export.and_then(|export| self.key_order(export.key, key));
            match (export, order) {
                (Some(export), Some(Ordering::Equal)) => return Ok(Some(export)),
                (_, Some(Ordering::Less)) => low = middle + 1,
                (_, Some(Ordering::Greater)) => high = middle,
                _ => return Err(self.fault()),
            }
        }
        Ok(None)
    }

    /// Steps 5 to 12 of [[Get]] (`#sec-module-namespace-exotic-objects-get-p-receiver`) for
    /// `export`: the namespace of its module for NAMESPACE, else the binding's value as it is
    /// now, a `ReferenceError` while it is uninitialized (`Agent::through_import`) or when its
    /// module has no environment.
    fn export_value(&mut self, export: Export) -> Completion<Value> {
        match export.resolution {
            // 10. If binding.[[BindingName]] is namespace, return GetModuleNamespace(targetModule).
            Resolution::Namespace(module) => self.get_module_namespace(module).map(Value::Object),
            Resolution::Binding { module, slot } => {
                let environment = match self.heap.modules.get(module) {
                    Ok(record) => record.link.environment,
                    Err(_) => return Err(self.fault()),
                };
                // 11. If targetEnv is empty, throw a ReferenceError exception.
                let Some(environment) = environment else {
                    return Err(self.throw_error(
                        ErrorKind::ReferenceError,
                        "the module of the export has no environment",
                    ));
                };
                // 12. Return ? targetEnv.GetBindingValue(binding.[[BindingName]], true).
                self.through_import(ImportTarget::new(environment, slot), ImportAccess::Read)
            }
            Resolution::Null | Resolution::Ambiguous => Err(self.fault()),
        }
    }

    /// [[GetOwnProperty]] (`#sec-module-namespace-exotic-objects-getownproperty-p`): a Symbol
    /// by OrdinaryGetOwnProperty; an export as a writable, enumerable, non-configurable data
    /// property holding the value [[Get]] reads (step 4, with the export the lookup found).
    pub(crate) fn namespace_get_own_property(
        &mut self,
        namespace: ObjectRef,
        key: Key,
    ) -> Completion<Option<Property>> {
        if let Key::Symbol(_) = key {
            return self.ordinary_get_own_property(namespace, key);
        }
        let Some(export) = self.namespace_export(namespace, key)? else {
            return Ok(None);
        };
        let value = self.export_value(export)?;
        Ok(Some(Property::data(value, true, true, false)))
    }

    /// [[DefineOwnProperty]] (`#sec-module-namespace-exotic-objects-defineownproperty-p-desc`).
    pub(crate) fn namespace_define_own_property(
        &mut self,
        namespace: ObjectRef,
        key: Key,
        descriptor: Descriptor,
    ) -> Completion<bool> {
        // 1. If P is a Symbol, return ! OrdinaryDefineOwnProperty(O, P, Desc).
        if let Key::Symbol(_) = key {
            return self.ordinary_define_own_property(namespace, key, descriptor);
        }
        // 2. Let current be ? O.[[GetOwnProperty]](P). 3. If current is undefined, return false.
        let Some(current) = self.namespace_get_own_property(namespace, key)? else {
            return Ok(false);
        };
        // 4 to 7: a configurable, a non-enumerable, an accessor or a non-writable descriptor.
        if descriptor.configurable == Some(true)
            || descriptor.enumerable == Some(false)
            || descriptor.get.is_some()
            || descriptor.set.is_some()
            || descriptor.writable == Some(false)
        {
            return Ok(false);
        }
        // 8. If Desc has a [[Value]] field, return SameValue(Desc.[[Value]], current.[[Value]]).
        match (descriptor.value, current.slot) {
            (Some(value), Slot::Data { value: held, .. }) => self.same_value(value, held),
            (Some(_), Slot::Accessor { .. }) => Err(self.fault()),
            // 9. Return true.
            (None, _) => Ok(true),
        }
    }

    /// [[HasProperty]] (`#sec-module-namespace-exotic-objects-hasproperty-p`): a Symbol by
    /// OrdinaryHasProperty; a String when [[Exports]] contains it. No binding is read.
    pub(crate) fn namespace_has_property(
        &mut self,
        namespace: ObjectRef,
        key: Key,
    ) -> Completion<bool> {
        if let Key::Symbol(_) = key {
            return self.ordinary_has_property(namespace, key);
        }
        Ok(self.namespace_export(namespace, key)?.is_some())
    }

    /// [[Get]] (`#sec-module-namespace-exotic-objects-get-p-receiver`): a Symbol by OrdinaryGet;
    /// `undefined` for a String [[Exports]] does not contain; else the export's value.
    pub(crate) fn namespace_get(
        &mut self,
        namespace: ObjectRef,
        key: Key,
        receiver: Value,
    ) -> Completion<Value> {
        if let Key::Symbol(_) = key {
            return self.ordinary_get(namespace, key, receiver);
        }
        match self.namespace_export(namespace, key)? {
            Some(export) => self.export_value(export),
            None => Ok(Value::Undefined),
        }
    }

    /// [[Delete]] (`#sec-module-namespace-exotic-objects-delete-p`): a Symbol by OrdinaryDelete;
    /// false for an export, true for another String. No binding is read.
    pub(crate) fn namespace_delete(&mut self, namespace: ObjectRef, key: Key) -> Completion<bool> {
        if let Key::Symbol(_) = key {
            return self.ordinary_delete(namespace, key);
        }
        Ok(self.namespace_export(namespace, key)?.is_none())
    }

    /// [[OwnPropertyKeys]] (`#sec-module-namespace-exotic-objects-ownpropertykeys`): [[Exports]],
    /// then OrdinaryOwnPropertyKeys, which holds the Symbol keys alone (a String key never
    /// reaches the record). A step per export, then the list's bytes, before the list exists.
    pub(crate) fn namespace_own_property_keys(
        &mut self,
        namespace: ObjectRef,
    ) -> Completion<KeyList> {
        let symbols = self.ordinary_own_property_keys(namespace)?;
        let Some(count) = self.exports_of(namespace).map(<[Export]>::len) else {
            self.drop_key_list(symbols);
            return Err(self.fault());
        };
        let listed = self
            .charge_steps(u64::try_from(count).unwrap_or(u64::MAX))
            .and_then(|()| {
                self.own_key_list(
                    count.saturating_add(symbols.len()),
                    |agent, keys| match agent.exports_of(namespace) {
                        Some(exports) => {
                            keys.extend(exports.iter().map(|export| export.key));
                            keys.extend_from_slice(&symbols);
                            Ok(())
                        }
                        None => Err(agent.fault()),
                    },
                )
            });
        self.drop_key_list(symbols);
        listed
    }
}

#[cfg(test)]
mod tests {
    use super::{Export, index_units};
    use crate::host::Source;
    use crate::host::hooks::test_host::{agent_with_realm, enter};
    use crate::module::ModuleAnswer;
    use crate::object::property::Key;
    use core::cmp::Ordering;

    /// A namespace's slots are one box, so the kind and the object record keep the sizes they
    /// had before the namespace kind (`ObjectRecord` 208 bytes, held also by
    /// `module::tests::the_types_that_hold_a_script_or_module_keep_their_sizes`).
    #[test]
    fn the_kind_and_the_record_keep_their_sizes() {
        assert_eq!(size_of::<super::ModuleNamespace>(), 8);
        assert_eq!(size_of::<crate::object::ObjectKind>(), 96);
        assert_eq!(size_of::<crate::object::ObjectRecord>(), 208);
    }

    /// The digits of an array index, the most and the least.
    #[test]
    fn an_index_is_its_decimal_digits() {
        let mut out = [0u16; 10];
        for index in [0_u32, 9, 10, 4_294_967_294] {
            let units: alloc::vec::Vec<u16> = alloc::format!("{index}").encode_utf16().collect();
            assert_eq!(index_units(index, &mut out), units.as_slice());
        }
    }

    /// Keys are ordered by code units, an index by its digits: "10" < "9" < "B" < "a", and an
    /// atom with a code unit past 0x7F (U+00E9, one unit, held in one byte) after them.
    #[test]
    fn keys_are_ordered_by_code_units() {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let keys = ["10", "9", "B", "a", "\u{E9}"].map(|name| agent.name_key(name).unwrap());
        assert!(matches!(keys[0], Key::Index(10)));
        for pair in keys.windows(2) {
            assert_eq!(agent.key_order(pair[0], pair[1]), Some(Ordering::Less));
            assert_eq!(agent.key_order(pair[1], pair[0]), Some(Ordering::Greater));
        }
        assert_eq!(agent.key_order(keys[3], keys[3]), Some(Ordering::Equal));
    }

    /// An agent with a realm entered, and the module of `count` exports `e0` to
    /// `e<count - 1>` parsed in it.
    fn agent_with_module(
        count: usize,
    ) -> (
        crate::host::agent::Agent<crate::host::hooks::test_host::NoHooks>,
        crate::heap::arena::Handle,
    ) {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let realm = agent.heap.roots.get_realm(&realm.0).unwrap();
        let source: alloc::string::String = (0..count)
            .map(|i| alloc::format!("export let e{i} = {i};"))
            .collect();
        let Ok(ModuleAnswer::Module(module)) =
            agent.parse_module_in(realm, Source::Utf8(&source), None)
        else {
            panic!("{source:?} did not parse");
        };
        (agent, module)
    }

    /// The memory budget (the module documentation, "Memory"): what GetModuleNamespace leaves
    /// charged is what an ordinary object with the same `%Symbol.toStringTag%` property leaves,
    /// made in an agent of its own over the same module, and the box of the slots and one
    /// `Export` per name besides, for 0, 1 and 9 names; a second call charges nothing. When the
    /// object is freed, its `Grown` gives the box back, beside what both objects grew.
    #[test]
    fn a_namespace_is_charged_its_box_and_its_exports() {
        for count in [0_usize, 1, 9] {
            let (mut agent, module) = agent_with_module(count);
            let before = agent.heap.accounting.used();
            let namespace = agent.get_module_namespace(module).unwrap();
            let charged = agent.heap.accounting.used() - before;
            assert_eq!(agent.get_module_namespace(module).unwrap(), namespace);
            assert_eq!(agent.heap.accounting.used() - before, charged);
            let queued = agent.credit.get();
            agent.heap.objects.free(namespace.handle).unwrap();
            let credited = agent.credit.get() - queued;

            let (mut agent, _) = agent_with_module(count);
            let before = agent.heap.accounting.used();
            let symbols = agent.well_known().unwrap();
            let plain = agent
                .allocate_object(
                    None,
                    crate::object::ObjectKind::Ordinary(
                        crate::object::ordinary::Ordinary::for_test(),
                    ),
                )
                .unwrap();
            let tag = agent.new_string_str("Module").unwrap();
            agent
                .add_property(
                    plain,
                    Key::Symbol(symbols.to_string_tag),
                    crate::object::property::Property::data(
                        crate::value::Value::String(tag),
                        false,
                        false,
                        false,
                    ),
                )
                .unwrap();
            let plain_charged = agent.heap.accounting.used() - before;
            let queued = agent.credit.get();
            agent.heap.objects.free(plain.handle).unwrap();
            let plain_credited = agent.credit.get() - queued;

            let slots = u64::try_from(size_of::<super::Slots>()).unwrap();
            let exports = u64::try_from(count * size_of::<Export>()).unwrap();
            assert_eq!(charged - plain_charged, slots + exports, "{count} names");
            assert_eq!(credited - plain_credited, slots, "{count} names");
        }
    }

    /// The sort (the module documentation, "[[Exports]]"): the second list of n `Export`s is
    /// the most it holds beside the list, charged and given back when it ends; it charges n
    /// steps before each of its ceil(log2 n) passes; 9 names in reverse order come out sorted.
    #[test]
    fn the_sort_charges_its_buffer_and_n_steps_a_pass() {
        let (mut agent, _) = agent_with_module(0);
        let names = ["i", "h", "g", "f", "e", "d", "c", "b", "a"];
        let mut list = agent.new_charged_vec(names.len()).unwrap();
        for name in names {
            let key = agent.name_key(name).unwrap();
            let export = Export {
                key,
                resolution: crate::module::link::Resolution::Null,
            };
            list.push(export).unwrap();
        }
        let (steps, before) = (agent.steps, agent.heap.accounting.used());
        agent.heap.accounting.reset_high_water();
        agent.sort_exports(&mut list).unwrap();
        assert_eq!(agent.steps - steps, 9 * 4);
        assert_eq!(
            agent.heap.accounting.high_water() - before,
            u64::try_from(9 * size_of::<Export>()).unwrap()
        );
        assert_eq!(agent.heap.accounting.used(), before);
        let sorted: alloc::vec::Vec<Key> = list.iter().map(|export| export.key).collect();
        let mut expected = alloc::vec::Vec::new();
        for name in names.iter().rev() {
            expected.push(agent.name_key(name).unwrap());
        }
        assert_eq!(sorted, expected);
    }

    /// [[OwnPropertyKeys]] spends a step per export and then those of OrdinaryOwnPropertyKeys
    /// (one per property of the record, its `%Symbol.toStringTag%`), and answers the exports,
    /// then the Symbol.
    #[test]
    fn own_property_keys_spends_a_step_per_export() {
        let (mut agent, module) = agent_with_module(5);
        let namespace = agent.get_module_namespace(module).unwrap();
        let steps = agent.steps;
        let keys = agent.own_property_keys(namespace).unwrap();
        assert_eq!(agent.steps - steps, 5 + 1);
        let symbols = agent.well_known().unwrap();
        let mut expected = alloc::vec::Vec::new();
        for name in ["e0", "e1", "e2", "e3", "e4"] {
            expected.push(agent.name_key(name).unwrap());
        }
        expected.push(Key::Symbol(symbols.to_string_tag));
        assert_eq!(keys.keys, expected);
        agent.drop_key_list(keys);
    }
}
