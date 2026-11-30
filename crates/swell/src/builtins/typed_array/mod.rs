//! The typed array builtins (ECMA-262 23.2, `#sec-typedarray-objects`), written by
//! `story:typed-array-ground`: `%TypedArray%` (`#sec-%typedarray%-intrinsic-object`) with
//! `get %TypedArray% [ %Symbol.species% ]`, the twelve concrete constructors (`constructor.rs`,
//! `#sec-typedarray-constructors`, with `BYTES_PER_ELEMENT`), `%TypedArray.prototype%`
//! (`#sec-properties-of-the-%typedarrayprototype%-object`) with `constructor`, the accessors
//! `buffer`, `byteLength`, `byteOffset`, `length` and `[ %Symbol.toStringTag% ]`
//! (`accessors.rs`), and `entries`, `keys`, `values` and `[ %Symbol.iterator% ]`
//! (`iteration.rs`); the prototypes of the twelve constructors. The abstract operations the
//! method stories call are in `create.rs`, which documents them as their contract. The record
//! of a typed array and its internal methods are in `object/typed_array.rs`.
//!
//! The ten files `from_of.rs`, `search.rs`, `callbacks.rs`, `find.rs`, `map_filter.rs`,
//! `slice_subarray.rs`, `set.rs`, `fill_copy_reverse.rs`, `sort_copies.rs` and `base64.rs` are
//! stubs: each stands for the group of methods one story of the slice fills, with its enum of
//! builtins, its `run_*_builtin` and its `install`, which this file calls in the order of the
//! walk of the realm.

#[cfg(test)]
mod adversary_create;
pub(crate) mod accessors;
pub(crate) mod base64;
pub(crate) mod callbacks;
pub(crate) mod constructor;
pub(crate) mod create;
pub(crate) mod fill_copy_reverse;
pub(crate) mod find;
pub(crate) mod from_of;
pub(crate) mod iteration;
pub(crate) mod map_filter;
pub(crate) mod search;
pub(crate) mod set;
pub(crate) mod slice_subarray;
pub(crate) mod sort_copies;

use swell_num::element::ElementType;

use crate::builtins::iterator::ArrayIterationKind;
use crate::host::Host;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::object::builtin_function::{Behaviour, BuiltinId};
use crate::object::ordinary::OrdinaryData;
use crate::object::property::{Key, Property};
use crate::realm::intrinsics::Making;
use crate::value::{ObjectRef, Value};

/// The builtins of this module, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TypedArrayBuiltin {
    /// `%TypedArray% ( )` (23.2.1.1): always a `TypeError`.
    AbstractConstructor,
    /// `TypedArray ( ...args )` (23.2.5.1) of the constructor of the element type.
    Constructor(ElementType),
    /// `get %TypedArray%.prototype.buffer` (23.2.3.2).
    Buffer,
    /// `get %TypedArray%.prototype.byteLength` (23.2.3.3).
    ByteLength,
    /// `get %TypedArray%.prototype.byteOffset` (23.2.3.4).
    ByteOffset,
    /// `get %TypedArray%.prototype.length` (23.2.3.21).
    Length,
    /// `get %TypedArray%.prototype [ %Symbol.toStringTag% ]` (23.2.3.38).
    ToStringTag,
    /// `get %TypedArray% [ %Symbol.species% ]` (23.2.2.2).
    Species,
    /// `%TypedArray%.prototype.values ( )` (23.2.3.35), also `[ %Symbol.iterator% ]`.
    Values,
    /// `%TypedArray%.prototype.keys ( )` (23.2.3.19).
    Keys,
    /// `%TypedArray%.prototype.entries ( )` (23.2.3.7).
    Entries,
    /// `%TypedArray%.from` and `.of`, `story:typed-array-from-and-of`.
    From(from_of::FromOfBuiltin),
    /// `includes`, `indexOf`, `join`, ..., `story:typed-array-search-and-join`.
    Search(search::SearchBuiltin),
    /// `every`, `forEach`, ..., `story:typed-array-callback-methods`.
    Callbacks(callbacks::CallbacksBuiltin),
    /// `find`, `findIndex`, ..., `story:typed-array-find-methods`.
    Find(find::FindBuiltin),
    /// `map` and `filter`, `story:typed-array-map-and-filter`.
    MapFilter(map_filter::MapFilterBuiltin),
    /// `slice` and `subarray`, `story:typed-array-slice-and-subarray`.
    SliceSubarray(slice_subarray::SliceSubarrayBuiltin),
    /// `set`, `story:typed-array-set`.
    Set(set::SetBuiltin),
    /// `fill`, `copyWithin` and `reverse`, `story:typed-array-fill-copywithin-reverse`.
    FillCopyReverse(fill_copy_reverse::FillCopyReverseBuiltin),
    /// `sort`, `toSorted`, `toReversed` and `with`, `story:typed-array-sort-and-copies`.
    SortCopies(sort_copies::SortCopiesBuiltin),
    /// The base64 and hex functions of `Uint8Array`, `story:uint8-array-base64-and-hex`.
    Base64(base64::Base64Builtin),
}

/// The conversion of the enum of a group into its variant of [`TypedArrayBuiltin`]. A group
/// whose story has not filled its enum has no value to make the variant from, and the
/// conversion, a trait impl, keeps the variant in use until it has.
macro_rules! group_id {
    ($($builtin:ty => $variant:ident),+ $(,)?) => {
        $(impl From<$builtin> for TypedArrayBuiltin {
            fn from(id: $builtin) -> Self {
                TypedArrayBuiltin::$variant(id)
            }
        })+
    };
}

group_id! {
    from_of::FromOfBuiltin => From,
    search::SearchBuiltin => Search,
    callbacks::CallbacksBuiltin => Callbacks,
    find::FindBuiltin => Find,
    map_filter::MapFilterBuiltin => MapFilter,
    slice_subarray::SliceSubarrayBuiltin => SliceSubarray,
    set::SetBuiltin => Set,
    fill_copy_reverse::FillCopyReverseBuiltin => FillCopyReverse,
    sort_copies::SortCopiesBuiltin => SortCopies,
    base64::Base64Builtin => Base64,
}

/// The twelve element types, in the order of `#table-the-typedarray-constructors`: the order
/// of the arrays of intrinsics.
pub(crate) const ELEMENT_TYPES: [ElementType; 12] = [
    ElementType::Int8,
    ElementType::Uint8,
    ElementType::Uint8Clamped,
    ElementType::Int16,
    ElementType::Uint16,
    ElementType::Int32,
    ElementType::Uint32,
    ElementType::BigInt64,
    ElementType::BigUint64,
    ElementType::Float16,
    ElementType::Float32,
    ElementType::Float64,
];

/// The place of `element` in [`ELEMENT_TYPES`].
pub(crate) fn element_index(element: ElementType) -> usize {
    match element {
        ElementType::Int8 => 0,
        ElementType::Uint8 => 1,
        ElementType::Uint8Clamped => 2,
        ElementType::Int16 => 3,
        ElementType::Uint16 => 4,
        ElementType::Int32 => 5,
        ElementType::Uint32 => 6,
        ElementType::BigInt64 => 7,
        ElementType::BigUint64 => 8,
        ElementType::Float16 => 9,
        ElementType::Float32 => 10,
        ElementType::Float64 => 11,
    }
}

/// The intrinsics of the typed arrays of a realm: `%TypedArray%`, `%TypedArray.prototype%`, the
/// twelve constructors and their twelve prototypes, the last two in the order of
/// [`ELEMENT_TYPES`].
pub(crate) struct TypedArrayIntrinsics {
    pub(crate) typed_array: ObjectRef,
    pub(crate) typed_array_prototype: ObjectRef,
    pub(crate) constructors: [ObjectRef; 12],
    pub(crate) prototypes: [ObjectRef; 12],
}

impl<H: Host> Agent<H> {
    /// `%TypedArray%`, `%TypedArray.prototype%`, the twelve constructors and their prototypes of
    /// the realm being made (`#sec-typedarray-objects`). Called after
    /// `create_array_buffer_constructor`.
    pub(crate) fn create_typed_array_constructors(
        &mut self,
        making: Making,
    ) -> Completion<TypedArrayIntrinsics> {
        // 23.2.3: %TypedArray.prototype% is an ordinary object whose [[Prototype]] is
        // %Object.prototype%.
        let prototype =
            self.ordinary_object_create(Some(making.object_prototype), OrdinaryData::Plain)?;
        // 23.2.2: %TypedArray% has "length" 0, "name" "TypedArray", its "prototype" (23.2.2.3)
        // and the prototype's "constructor" (23.2.3.5).
        let typed_array = self.create_builtin_constructor(
            making,
            "TypedArray",
            0,
            BuiltinId::TypedArray(TypedArrayBuiltin::AbstractConstructor),
            prototype,
        )?;
        // 23.2.2.2 get %TypedArray% [ %Symbol.species% ].
        self.define_species_getter(
            making,
            typed_array,
            BuiltinId::TypedArray(TypedArrayBuiltin::Species),
        )?;
        // 23.2.3.2 to 23.2.3.38, the properties of this story, then the groups of the method
        // stories.
        self.install_typed_array_prototype(making, prototype)?;
        // 23.2.6, 23.2.7: the twelve constructors, each with its prototype.
        let mut constructors = [typed_array; 12];
        let mut prototypes = [prototype; 12];
        for (index, element) in ELEMENT_TYPES.into_iter().enumerate() {
            let (constructor, element_prototype) =
                self.create_typed_array_constructor(making, element, typed_array, prototype)?;
            if let (Some(slot), Some(proto_slot)) =
                (constructors.get_mut(index), prototypes.get_mut(index))
            {
                *slot = constructor;
                *proto_slot = element_prototype;
            }
        }
        // `%TypedArray%.from` and `.of`, after the statics of the constructors.
        from_of::install(self, making, typed_array)?;
        // `fromBase64` and the rest of the Uint8Array functions, last.
        let uint8 = element_index(ElementType::Uint8);
        if let (Some(&constructor), Some(&element_prototype)) =
            (constructors.get(uint8), prototypes.get(uint8))
        {
            base64::install(self, making, constructor, element_prototype)?;
        }
        Ok(TypedArrayIntrinsics {
            typed_array,
            typed_array_prototype: prototype,
            constructors,
            prototypes,
        })
    }

    /// The constructor of `element` and its prototype (`#sec-typedarray-constructors`): a
    /// constructor named after the type of "length" 3 whose [[Prototype]] is `%TypedArray%`,
    /// with "prototype" and `BYTES_PER_ELEMENT`; its prototype, an ordinary object whose
    /// [[Prototype]] is `%TypedArray.prototype%`, with "constructor" and `BYTES_PER_ELEMENT`
    /// ({ [[Writable]]: false, [[Enumerable]]: false, [[Configurable]]: false }, 23.2.6.1 and
    /// 23.2.7.1).
    fn create_typed_array_constructor(
        &mut self,
        making: Making,
        element: ElementType,
        typed_array: ObjectRef,
        typed_array_prototype: ObjectRef,
    ) -> Completion<(ObjectRef, ObjectRef)> {
        let prototype =
            self.ordinary_object_create(Some(typed_array_prototype), OrdinaryData::Plain)?;
        let constructor = self.create_builtin_function(
            Behaviour::Builtin(BuiltinId::TypedArray(TypedArrayBuiltin::Constructor(
                element,
            ))),
            3,
            element.name(),
            making.realm,
            Some(typed_array),
            true,
        )?;
        let key = self.name_key("prototype")?;
        self.add_property(
            constructor,
            key,
            Property::data(Value::Object(prototype), false, false, false),
        )?;
        let size = Value::Number(element.size() as f64);
        let key = self.name_key("BYTES_PER_ELEMENT")?;
        self.add_property(constructor, key, Property::data(size, false, false, false))?;
        self.define_builtin_property(prototype, "constructor", Value::Object(constructor))?;
        self.add_property(prototype, key, Property::data(size, false, false, false))?;
        Ok((constructor, prototype))
    }

    /// The properties of `%TypedArray.prototype%` after "constructor": the accessors, `entries`,
    /// `keys`, `values` and `[ %Symbol.iterator% ]` (the function of `values`), then the groups
    /// of the method stories, in the order of the walk of the realm: `search`, `callbacks`,
    /// `find`, `map_filter`, `slice_subarray`, `set`, `fill_copy_reverse`, `sort_copies`.
    fn install_typed_array_prototype(
        &mut self,
        making: Making,
        prototype: ObjectRef,
    ) -> Completion<()> {
        self.define_typed_array_accessors(making, prototype)?;
        for (name, id) in [
            ("entries", TypedArrayBuiltin::Entries),
            ("keys", TypedArrayBuiltin::Keys),
        ] {
            self.define_builtin_method(making, prototype, name, 0, BuiltinId::TypedArray(id))?;
        }
        // 23.2.3.35 values, and 23.2.3.37: the initial value of the `%Symbol.iterator%`
        // property is the same function object as the initial value of "values".
        let values = self.define_builtin_method(
            making,
            prototype,
            "values",
            0,
            BuiltinId::TypedArray(TypedArrayBuiltin::Values),
        )?;
        self.add_property(
            prototype,
            Key::Symbol(making.symbols.iterator),
            Property::data(Value::Object(values), true, false, true),
        )?;
        search::install(self, making, prototype)?;
        callbacks::install(self, making, prototype)?;
        find::install(self, making, prototype)?;
        map_filter::install(self, making, prototype)?;
        slice_subarray::install(self, making, prototype)?;
        set::install(self, making, prototype)?;
        fill_copy_reverse::install(self, making, prototype)?;
        sort_copies::install(self, making, prototype)?;
        Ok(())
    }

    /// The steps of the builtin `id` of this module.
    pub(crate) fn run_typed_array_builtin(
        &mut self,
        id: TypedArrayBuiltin,
        this: Value,
        args: &[Value],
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        match id {
            TypedArrayBuiltin::AbstractConstructor => self.typed_array_abstract_constructor(),
            TypedArrayBuiltin::Constructor(element) => {
                self.typed_array_constructor(element, args, new_target)
            }
            TypedArrayBuiltin::Buffer => self.typed_array_buffer_getter(this),
            TypedArrayBuiltin::ByteLength => self.typed_array_byte_length_getter(this),
            TypedArrayBuiltin::ByteOffset => self.typed_array_byte_offset_getter(this),
            TypedArrayBuiltin::Length => self.typed_array_length_getter(this),
            TypedArrayBuiltin::ToStringTag => self.typed_array_to_string_tag_getter(this),
            TypedArrayBuiltin::Species => Ok(this),
            TypedArrayBuiltin::Values => {
                self.typed_array_iterator_of(this, ArrayIterationKind::Value)
            }
            TypedArrayBuiltin::Keys => self.typed_array_iterator_of(this, ArrayIterationKind::Key),
            TypedArrayBuiltin::Entries => {
                self.typed_array_iterator_of(this, ArrayIterationKind::KeyValue)
            }
            TypedArrayBuiltin::From(id) => self.run_from_of_builtin(id, this, args, new_target),
            TypedArrayBuiltin::Search(id) => self.run_search_builtin(id, this, args, new_target),
            TypedArrayBuiltin::Callbacks(id) => {
                self.run_callbacks_builtin(id, this, args, new_target)
            }
            TypedArrayBuiltin::Find(id) => self.run_find_builtin(id, this, args, new_target),
            TypedArrayBuiltin::MapFilter(id) => {
                self.run_map_filter_builtin(id, this, args, new_target)
            }
            TypedArrayBuiltin::SliceSubarray(id) => {
                self.run_slice_subarray_builtin(id, this, args, new_target)
            }
            TypedArrayBuiltin::Set(id) => {
                self.run_typed_array_set_builtin(id, this, args, new_target)
            }
            TypedArrayBuiltin::FillCopyReverse(id) => {
                self.run_fill_copy_reverse_builtin(id, this, args, new_target)
            }
            TypedArrayBuiltin::SortCopies(id) => {
                self.run_sort_copies_builtin(id, this, args, new_target)
            }
            TypedArrayBuiltin::Base64(id) => self.run_base64_builtin(id, this, args, new_target),
        }
    }
}
