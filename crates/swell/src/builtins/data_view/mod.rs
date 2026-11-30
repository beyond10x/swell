//! The DataView objects (ECMA-262 25.3, `#sec-dataview-objects`), written by
//! `story:data-view-ground`: `%DataView%` (`DataView ( buffer [ , byteOffset [ , byteLength ] ]
//! )`, `#sec-dataview-buffer-byteoffset-bytelength`) and `%DataView.prototype%`
//! (`#sec-properties-of-the-dataview-prototype-object`) with `constructor`, the accessors
//! `buffer`, `byteLength` and `byteOffset`, the `get` and `set` methods of `get_set.rs` (a stub
//! for `story:data-view-get-and-set`) and `[%Symbol.toStringTag%]`. The record and the view
//! records (`IsViewOutOfBounds`, `GetViewByteLength`) are in `object/data_view.rs`.

pub(crate) mod get_set;

use crate::builtins::object::argument;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host, Termination};
use crate::object::builtin_function::BuiltinId;
use crate::object::data_view::DataView;
use crate::object::ordinary::OrdinaryData;
use crate::object::property::{Property, Slot};
use crate::object::{ObjectKind, ObjectRecord};
use crate::realm::intrinsics::{Intrinsic, Making};
use crate::value::{ObjectRef, Value};

/// The builtins of this module, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DataViewBuiltin {
    /// `DataView ( buffer [ , byteOffset [ , byteLength ] ] )` (25.3.2.1).
    Constructor,
    /// `get DataView.prototype.buffer` (25.3.4.1).
    Buffer,
    /// `get DataView.prototype.byteLength` (25.3.4.2).
    ByteLength,
    /// `get DataView.prototype.byteOffset` (25.3.4.3).
    ByteOffset,
    /// The `get` and `set` methods of 25.3.4.5 to 25.3.4.26, `get_set.rs`.
    GetSet(get_set::GetSetBuiltin),
}

impl<H: Host> Agent<H> {
    /// `%DataView%` and `%DataView.prototype%` of the realm being made.
    pub(crate) fn create_data_view_constructor(
        &mut self,
        making: Making,
    ) -> Completion<(ObjectRef, ObjectRef)> {
        // 25.3.4: "is an ordinary object", whose [[Prototype]] is %Object.prototype%.
        let prototype =
            self.ordinary_object_create(Some(making.object_prototype), OrdinaryData::Plain)?;
        // 25.3.3: "length" 1 (25.3.2.1 has one required parameter); its "prototype" (25.3.3.1)
        // and the prototype's "constructor" (25.3.4.4).
        let constructor = self.create_builtin_constructor(
            making,
            "DataView",
            1,
            BuiltinId::DataView(DataViewBuiltin::Constructor),
            prototype,
        )?;
        self.install_data_view_prototype(making, prototype)?;
        Ok((constructor, prototype))
    }

    /// The properties of `%DataView.prototype%` after `constructor`, in the order of the
    /// clauses: the accessors, the methods of `get_set.rs`, `[%Symbol.toStringTag%]`.
    fn install_data_view_prototype(
        &mut self,
        making: Making,
        prototype: ObjectRef,
    ) -> Completion<()> {
        // 25.3.4.1 buffer, 25.3.4.2 byteLength, 25.3.4.3 byteOffset: each has a set accessor
        // function of undefined, { [[Enumerable]]: false, [[Configurable]]: true }.
        for (name, getter, id) in [
            ("buffer", "get buffer", DataViewBuiltin::Buffer),
            ("byteLength", "get byteLength", DataViewBuiltin::ByteLength),
            ("byteOffset", "get byteOffset", DataViewBuiltin::ByteOffset),
        ] {
            let function = self.create_builtin(making, getter, 0, BuiltinId::DataView(id))?;
            let key = self.name_key(name)?;
            self.add_property(
                prototype,
                key,
                Property {
                    slot: Slot::Accessor {
                        get: Some(function),
                        set: None,
                    },
                    enumerable: false,
                    configurable: true,
                },
            )?;
        }
        // 25.3.4.5 to 25.3.4.26: the `get` and `set` methods.
        get_set::install(self, making, prototype)?;
        // 25.3.4.27: "DataView", { [[Writable]]: false, [[Enumerable]]: false, [[Configurable]]:
        // true }.
        self.define_to_string_tag(making, prototype, "DataView")
    }

    /// The steps of the builtin `id` of this module.
    pub(crate) fn run_data_view_builtin(
        &mut self,
        id: DataViewBuiltin,
        this: Value,
        args: &[Value],
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        match id {
            DataViewBuiltin::Constructor => self.data_view_constructor(
                argument(args, 0),
                argument(args, 1),
                argument(args, 2),
                new_target,
            ),
            DataViewBuiltin::Buffer => self.data_view_buffer_getter(this),
            DataViewBuiltin::ByteLength => self.data_view_byte_length_getter(this),
            DataViewBuiltin::ByteOffset => self.data_view_byte_offset_getter(this),
            DataViewBuiltin::GetSet(id) => self.run_get_set_builtin(id, this, args),
        }
    }

    /// `? RequireInternalSlot(value, [[DataView]])` (`#sec-requireinternalslot`): `value` as a
    /// DataView, or a `TypeError` that `method` names.
    pub(crate) fn data_view_of(&mut self, value: Value, method: &str) -> Completion<ObjectRef> {
        if let Value::Object(object) = value
            && self.data_view_ref(object).is_some()
        {
            return Ok(object);
        }
        let message = alloc::format!("{method} requires that 'this' be a DataView");
        Err(self.throw_error(ErrorKind::TypeError, &message))
    }

    /// `DataView ( buffer [ , byteOffset [ , byteLength ] ] )`
    /// (`#sec-dataview-buffer-byteoffset-bytelength`).
    fn data_view_constructor(
        &mut self,
        buffer: Value,
        byte_offset: Value,
        byte_length: Value,
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        // 1. If NewTarget is undefined, throw a TypeError exception.
        let Some(new_target) = new_target else {
            return Err(
                self.throw_error(ErrorKind::TypeError, "Constructor DataView requires 'new'")
            );
        };
        // 2. Perform ? RequireInternalSlot(buffer, [[ArrayBufferData]]).
        let buffer = self.array_buffer_of(buffer, "Constructor DataView")?;
        // 3. Let offset be ? ToIndex(byteOffset).
        let offset = self.to_index(byte_offset)?;
        // 4. If IsDetachedBuffer(buffer) is true, throw a TypeError exception.
        // 5. Let bufferByteLength be ArrayBufferByteLength(buffer, seq-cst).
        let buffer_length = self.data_view_buffer_bytes(buffer)?;
        // 6. If offset > bufferByteLength, throw a RangeError exception.
        if offset > buffer_length {
            return Err(self.throw_error(
                ErrorKind::RangeError,
                "Start offset is outside the bounds of the buffer",
            ));
        }
        // 7. Let bufferIsFixedLength be IsFixedLengthArrayBuffer(buffer).
        let fixed_length = self.is_fixed_length_array_buffer(buffer)?;
        // 8. If byteLength is undefined, then a. If bufferIsFixedLength is true, then i. Let
        // viewByteLength be bufferByteLength - offset. b. Else, i. Let viewByteLength be auto.
        // 9. Else, a. Let viewByteLength be ? ToIndex(byteLength). b. If offset + viewByteLength
        // > bufferByteLength, throw a RangeError exception. (Both are at most 2^53 - 1: the sum
        // fits a u64.)
        let view_length = if byte_length == Value::Undefined {
            fixed_length.then(|| buffer_length.saturating_sub(offset))
        } else {
            let length = self.to_index(byte_length)?;
            if offset.saturating_add(length) > buffer_length {
                return Err(self.throw_error(ErrorKind::RangeError, "Invalid DataView length"));
            }
            Some(length)
        };
        // 10. Let O be ? OrdinaryCreateFromConstructor(NewTarget, "%DataView.prototype%", ...):
        // the prototype is read here, which may run script that detaches or resizes the buffer,
        // and the record is made after the checks below.
        let prototype =
            self.get_prototype_from_constructor(new_target, Intrinsic::DataViewPrototype)?;
        // 11. If IsDetachedBuffer(buffer) is true, throw a TypeError exception.
        // 12. Set bufferByteLength to ArrayBufferByteLength(buffer, seq-cst).
        let buffer_length = self.data_view_buffer_bytes(buffer)?;
        // 13. If offset > bufferByteLength, throw a RangeError exception.
        if offset > buffer_length {
            return Err(self.throw_error(
                ErrorKind::RangeError,
                "Start offset is outside the bounds of the buffer",
            ));
        }
        // 14. If byteLength is not undefined, then a. If offset + viewByteLength >
        // bufferByteLength, throw a RangeError exception.
        if let Some(length) = view_length
            && byte_length != Value::Undefined
            && offset.saturating_add(length) > buffer_length
        {
            return Err(self.throw_error(ErrorKind::RangeError, "Invalid DataView length"));
        }
        // 15. to 17. Set O.[[ViewedArrayBuffer]] to buffer, O.[[ByteLength]] to viewByteLength
        // and O.[[ByteOffset]] to offset. Both fit a usize: they are at most the length of a
        // block that exists.
        let (Ok(byte_offset), Ok(byte_length)) = (
            usize::try_from(offset),
            view_length.map(usize::try_from).transpose(),
        ) else {
            return Err(self.throw_error(ErrorKind::RangeError, "Invalid DataView length"));
        };
        let record = ObjectRecord::new(
            Some(prototype),
            ObjectKind::DataView(alloc::boxed::Box::new(DataView {
                buffer,
                byte_offset,
                byte_length,
            })),
        );
        // 18. Return O.
        match self.heap.new_object(record, DataView::box_bytes()) {
            Ok(object) => Ok(Value::Object(object)),
            Err(_) => Err(self.terminate(Termination::MemoryBudget)),
        }
    }

    /// Steps 4 and 5 (and 11 and 12) of the constructor: the byte length of `buffer`, or the
    /// `TypeError` of a detached one.
    fn data_view_buffer_bytes(&mut self, buffer: ObjectRef) -> Completion<u64> {
        if self.is_detached_buffer(buffer)? {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "Cannot construct a DataView on a detached ArrayBuffer",
            ));
        }
        let length = self.array_buffer_byte_length(buffer)?;
        Ok(u64::try_from(length).unwrap_or(u64::MAX))
    }

    /// `get DataView.prototype.buffer` (`#sec-get-dataview.prototype.buffer`).
    fn data_view_buffer_getter(&mut self, this: Value) -> Completion<Value> {
        // 2. Perform ? RequireInternalSlot(obj, [[DataView]]).
        let view = self.data_view_of(this, "DataView.prototype.buffer")?;
        // 4. Let buffer be obj.[[ViewedArrayBuffer]]. 5. Return buffer.
        match self.data_view_ref(view) {
            Some(record) => Ok(Value::Object(record.buffer)),
            None => Err(self.fault()),
        }
    }

    /// `get DataView.prototype.byteLength` (`#sec-get-dataview.prototype.bytelength`).
    fn data_view_byte_length_getter(&mut self, this: Value) -> Completion<Value> {
        // 2. Perform ? RequireInternalSlot(obj, [[DataView]]).
        let view = self.data_view_of(this, "DataView.prototype.byteLength")?;
        // 4. If IsViewOutOfBounds(viewRecord) is true, return +0𝔽. 5. Let size be
        // GetViewByteLength(viewRecord). 6. Return 𝔽(size).
        let size = self.view_byte_length(view).unwrap_or(0);
        Ok(Value::Number(size as f64))
    }

    /// `get DataView.prototype.byteOffset` (`#sec-get-dataview.prototype.byteoffset`).
    fn data_view_byte_offset_getter(&mut self, this: Value) -> Completion<Value> {
        // 2. Perform ? RequireInternalSlot(obj, [[DataView]]).
        let view = self.data_view_of(this, "DataView.prototype.byteOffset")?;
        // 4. If IsViewOutOfBounds(viewRecord) is true, return +0𝔽.
        if self.is_view_out_of_bounds(view) {
            return Ok(Value::Number(0.0));
        }
        // 5. Let offset be obj.[[ByteOffset]]. 6. Return 𝔽(offset).
        match self.data_view_ref(view) {
            Some(record) => Ok(Value::Number(record.byte_offset as f64)),
            None => Err(self.fault()),
        }
    }
}
