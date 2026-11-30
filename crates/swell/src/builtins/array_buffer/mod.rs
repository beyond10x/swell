//! The ArrayBuffer objects (ECMA-262 25.1, `#sec-arraybuffer-objects`), written by
//! `story:array-buffer`: `%ArrayBuffer%` (`ArrayBuffer ( length [ , options ] )`,
//! `#sec-arraybuffer-constructor`, with `ArrayBuffer.isView` and `get ArrayBuffer [
//! %Symbol.species% ]`) and `%ArrayBuffer.prototype%`
//! (`#sec-properties-of-the-arraybuffer-prototype-object`) with `constructor`, the accessors of
//! `accessors.rs`, `slice` (`slice.rs`), `resize` (`resize.rs`), `transfer` and
//! `transferToFixedLength` (`transfer.rs`) and `[%Symbol.toStringTag%]`. The record and its
//! abstract operations are in `object/array_buffer.rs`.

mod accessors;
mod resize;
mod slice;
mod transfer;

use crate::builtins::Method;
use crate::builtins::object::argument;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host};
use crate::object::ObjectKind;
use crate::object::builtin_function::BuiltinId;
use crate::object::ordinary::OrdinaryData;
use crate::realm::intrinsics::{Intrinsic, Making};
use crate::value::{ObjectRef, Value};

/// The builtins of this module, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArrayBufferBuiltin {
    /// `ArrayBuffer ( length [ , options ] )` (25.1.4.1).
    Constructor,
    /// `ArrayBuffer.isView ( arg )` (25.1.5.1).
    IsView,
    /// `get ArrayBuffer [ %Symbol.species% ]` (25.1.5.3).
    Species,
    /// `get ArrayBuffer.prototype.byteLength` (25.1.6.2).
    ByteLength,
    /// `get ArrayBuffer.prototype.maxByteLength` (25.1.6.4).
    MaxByteLength,
    /// `get ArrayBuffer.prototype.resizable` (25.1.6.5).
    Resizable,
    /// `get ArrayBuffer.prototype.detached` (25.1.6.3).
    Detached,
    /// `ArrayBuffer.prototype.slice ( start, end )` (25.1.6.7).
    Slice,
    /// `ArrayBuffer.prototype.resize ( newLength )` (25.1.6.6).
    Resize,
    /// `ArrayBuffer.prototype.transfer ( [ newLength ] )` (25.1.6.8).
    Transfer,
    /// `ArrayBuffer.prototype.transferToFixedLength ( [ newLength ] )` (25.1.6.9).
    TransferToFixedLength,
}

/// The methods of `%ArrayBuffer.prototype%` after `constructor` and the accessors, in the order
/// of the clauses.
const PROTOTYPE_METHODS: &[Method<ArrayBufferBuiltin>] = &[
    ("resize", 1, ArrayBufferBuiltin::Resize),
    ("slice", 2, ArrayBufferBuiltin::Slice),
    ("transfer", 0, ArrayBufferBuiltin::Transfer),
    (
        "transferToFixedLength",
        0,
        ArrayBufferBuiltin::TransferToFixedLength,
    ),
];

/// Whether `kind` is an ArrayBufferView: an object with a [[ViewedArrayBuffer]] internal slot
/// (`#sec-arraybuffer.isview`). The stories `typed-array-ground` and `data-view-ground` each
/// replace the statement of their line by a `matches!` on their own kind.
fn is_view(kind: &ObjectKind) -> bool {
    let _ = kind;
    // typed arrays
    let typed = matches!(kind, ObjectKind::TypedArray(_));
    // DataView
    let data = matches!(kind, ObjectKind::DataView(_));
    typed || data
}

impl<H: Host> Agent<H> {
    /// `%ArrayBuffer%` and `%ArrayBuffer.prototype%` of the realm being made.
    pub(crate) fn create_array_buffer_constructor(
        &mut self,
        making: Making,
    ) -> Completion<(ObjectRef, ObjectRef)> {
        // 25.1.6: "is an ordinary object", whose [[Prototype]] is %Object.prototype%.
        let prototype =
            self.ordinary_object_create(Some(making.object_prototype), OrdinaryData::Plain)?;
        // 25.1.5: "length" 1 (25.1.4.1 has one required parameter); its "prototype" (25.1.5.2)
        // and the prototype's "constructor" (25.1.6.1).
        let constructor = self.create_builtin_constructor(
            making,
            "ArrayBuffer",
            1,
            BuiltinId::ArrayBuffer(ArrayBufferBuiltin::Constructor),
            prototype,
        )?;
        // 25.1.5.1 ArrayBuffer.isView.
        self.define_builtin_method(
            making,
            constructor,
            "isView",
            1,
            BuiltinId::ArrayBuffer(ArrayBufferBuiltin::IsView),
        )?;
        // 25.1.5.3 get ArrayBuffer [ %Symbol.species% ].
        self.define_species_getter(
            making,
            constructor,
            BuiltinId::ArrayBuffer(ArrayBufferBuiltin::Species),
        )?;
        // 25.1.6.2 byteLength, 25.1.6.3 detached, 25.1.6.4 maxByteLength, 25.1.6.5 resizable.
        self.define_array_buffer_accessors(making, prototype)?;
        self.define_group_methods(making, prototype, PROTOTYPE_METHODS, BuiltinId::ArrayBuffer)?;
        // 25.1.6.10: "ArrayBuffer", { [[Writable]]: false, [[Enumerable]]: false,
        // [[Configurable]]: true }.
        self.define_to_string_tag(making, prototype, "ArrayBuffer")?;
        Ok((constructor, prototype))
    }

    /// The steps of the builtin `id` of this module.
    pub(crate) fn run_array_buffer_builtin(
        &mut self,
        id: ArrayBufferBuiltin,
        this: Value,
        args: &[Value],
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        match id {
            ArrayBufferBuiltin::Constructor => {
                self.array_buffer_constructor(argument(args, 0), argument(args, 1), new_target)
            }
            ArrayBufferBuiltin::IsView => self.array_buffer_is_view(argument(args, 0)),
            ArrayBufferBuiltin::Species => Ok(this),
            ArrayBufferBuiltin::ByteLength => self.array_buffer_byte_length_getter(this),
            ArrayBufferBuiltin::MaxByteLength => self.array_buffer_max_byte_length_getter(this),
            ArrayBufferBuiltin::Resizable => self.array_buffer_resizable_getter(this),
            ArrayBufferBuiltin::Detached => self.array_buffer_detached_getter(this),
            ArrayBufferBuiltin::Slice => {
                self.array_buffer_slice(this, argument(args, 0), argument(args, 1))
            }
            ArrayBufferBuiltin::Resize => self.array_buffer_resize(this, argument(args, 0)),
            ArrayBufferBuiltin::Transfer => self.array_buffer_transfer(this, argument(args, 0)),
            ArrayBufferBuiltin::TransferToFixedLength => {
                self.array_buffer_transfer_to_fixed_length(this, argument(args, 0))
            }
        }
    }

    /// `ArrayBuffer ( length [ , options ] )` (`#sec-arraybuffer-length`).
    fn array_buffer_constructor(
        &mut self,
        length: Value,
        options: Value,
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        // 1. If NewTarget is undefined, throw a TypeError exception.
        let Some(new_target) = new_target else {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "Constructor ArrayBuffer requires 'new'",
            ));
        };
        // 2. Let byteLength be ? ToIndex(length).
        let byte_length = self.to_index(length)?;
        // 3. Let requestedMaxByteLength be ? GetArrayBufferMaxByteLengthOption(options).
        let requested_max = self.get_array_buffer_max_byte_length_option(options)?;
        // 4. Return ? AllocateArrayBuffer(NewTarget, byteLength, requestedMaxByteLength).
        let buffer = self.allocate_array_buffer(new_target, byte_length, requested_max)?;
        Ok(Value::Object(buffer))
    }

    /// GetArrayBufferMaxByteLengthOption ( options )
    /// (`#sec-getarraybuffermaxbytelengthoption`): `None` for the spec's empty.
    fn get_array_buffer_max_byte_length_option(
        &mut self,
        options: Value,
    ) -> Completion<Option<u64>> {
        // 1. If options is not an Object, return empty.
        let Value::Object(options) = options else {
            return Ok(None);
        };
        // 2. Let maxByteLength be ? Get(options, "maxByteLength").
        let key = self.name_key("maxByteLength")?;
        let max = self.get(options, key)?;
        // 3. If maxByteLength is undefined, return empty.
        if max == Value::Undefined {
            return Ok(None);
        }
        // 4. Return ? ToIndex(maxByteLength).
        Ok(Some(self.to_index(max)?))
    }

    /// `ArrayBuffer.isView ( arg )` (`#sec-arraybuffer.isview`).
    fn array_buffer_is_view(&mut self, arg: Value) -> Completion<Value> {
        // 1. If arg is not an Object, return false.
        let Value::Object(object) = arg else {
            return Ok(Value::Boolean(false));
        };
        // 2. If arg has a [[ViewedArrayBuffer]] internal slot, return true. 3. Return false.
        let view = is_view(&self.engine_object(object)?.kind);
        Ok(Value::Boolean(view))
    }

    /// The %ArrayBuffer% of the current realm, the default of the species lookups.
    fn default_array_buffer_constructor(&mut self) -> Completion<ObjectRef> {
        self.current_intrinsic(Intrinsic::ArrayBuffer)
    }
}
