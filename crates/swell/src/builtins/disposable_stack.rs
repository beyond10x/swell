//! The DisposableStack objects (`#sec-disposablestack-objects`), written by
//! `story:disposable-stack`: `%DisposableStack%` (`DisposableStack ( )`, `#sec-disposablestack`)
//! and `%DisposableStack.prototype%` (`#sec-properties-of-the-disposablestack-prototype-object`)
//! with `adopt`, `constructor`, `defer`, `dispose`, `get disposed`, `move`, `use`,
//! `[%Symbol.dispose%]` (the same function object as `dispose`) and `[%Symbol.toStringTag%]`.
//!
//! The body of each method is the disposal core's, written once for both stacks in
//! `ops/disposal.rs` and keyed on a flag; this file holds the table of the builtins, their
//! lengths and names, and the calls with the flag false. `adopt` adds the core's
//! [`crate::ops::disposal::ResourceMethod::Adopt`], which calls its callback with the value, so no
//! closure object is made. The resource list lives in the stack object's kind, is traced by it
//! and is charged to the memory budget by its capacity, before it grows.

use crate::builtins::object::argument;
use crate::host::Host;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::object::builtin_function::BuiltinId;
use crate::object::ordinary::OrdinaryData;
use crate::object::property::{Key, Property, Slot};
use crate::realm::intrinsics::{Intrinsic, Making};
use crate::value::{ObjectRef, Value};

/// The builtins of this module, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DisposableStackBuiltin {
    /// `DisposableStack ( )` (`#sec-disposablestack`).
    Constructor,
    /// `DisposableStack.prototype.adopt ( value, onDispose )` (`#sec-disposablestack.prototype.adopt`).
    Adopt,
    /// `DisposableStack.prototype.defer ( onDispose )` (`#sec-disposablestack.prototype.defer`).
    Defer,
    /// `DisposableStack.prototype.dispose ( )` (`#sec-disposablestack.prototype.dispose`).
    Dispose,
    /// `DisposableStack.prototype.move ( )` (`#sec-disposablestack.prototype.move`).
    Move,
    /// `DisposableStack.prototype.use ( value )` (`#sec-disposablestack.prototype.use`).
    Use,
    /// `get DisposableStack.prototype.disposed` (`#sec-get-disposablestack.prototype.disposed`).
    Disposed,
}

impl<H: Host> Agent<H> {
    /// `%DisposableStack%` and `%DisposableStack.prototype%` of the realm being made.
    pub(crate) fn create_disposable_stack_constructor(
        &mut self,
        making: Making,
    ) -> Completion<(ObjectRef, ObjectRef)> {
        // `#sec-properties-of-the-disposablestack-prototype-object`: an ordinary object whose
        // [[Prototype]] is %Object.prototype%; `adopt` comes before `constructor`.
        let prototype =
            self.ordinary_object_create(Some(making.object_prototype), OrdinaryData::Plain)?;
        self.define_builtin_method(
            making,
            prototype,
            "adopt",
            2,
            BuiltinId::DisposableStack(DisposableStackBuiltin::Adopt),
        )?;
        // `#sec-properties-of-the-disposablestack-constructor`: "length" 0 (the constructor takes
        // no parameter); its "prototype" is { [[Writable]]: false, [[Enumerable]]: false,
        // [[Configurable]]: false } and the prototype's "constructor" is the constructor.
        let constructor = self.create_builtin_constructor(
            making,
            "DisposableStack",
            0,
            BuiltinId::DisposableStack(DisposableStackBuiltin::Constructor),
            prototype,
        )?;
        self.define_builtin_method(
            making,
            prototype,
            "defer",
            1,
            BuiltinId::DisposableStack(DisposableStackBuiltin::Defer),
        )?;
        let dispose = self.define_builtin_method(
            making,
            prototype,
            "dispose",
            0,
            BuiltinId::DisposableStack(DisposableStackBuiltin::Dispose),
        )?;
        // `get disposed`: an accessor whose set accessor function is undefined, named "get
        // disposed", { [[Enumerable]]: false, [[Configurable]]: true }.
        let disposed = self.create_builtin(
            making,
            "get disposed",
            0,
            BuiltinId::DisposableStack(DisposableStackBuiltin::Disposed),
        )?;
        let key = self.name_key("disposed")?;
        self.add_property(
            prototype,
            key,
            Property {
                slot: Slot::Accessor {
                    get: Some(disposed),
                    set: None,
                },
                enumerable: false,
                configurable: true,
            },
        )?;
        for (name, length, id) in [
            ("move", 0, DisposableStackBuiltin::Move),
            ("use", 1, DisposableStackBuiltin::Use),
        ] {
            self.define_builtin_method(
                making,
                prototype,
                name,
                length,
                BuiltinId::DisposableStack(id),
            )?;
        }
        // `#sec-disposablestack.prototype-%symbol.dispose%`: "The initial value of the
        // %Symbol.dispose% property is %DisposableStack.prototype.dispose%", { [[Writable]]: true,
        // [[Enumerable]]: false, [[Configurable]]: true }.
        self.add_property(
            prototype,
            Key::Symbol(making.symbols.dispose),
            Property::data(Value::Object(dispose), true, false, true),
        )?;
        // `#sec-disposablestack.prototype-%symbol.tostringtag%`: "DisposableStack", {
        // [[Writable]]: false, [[Enumerable]]: false, [[Configurable]]: true }.
        self.define_to_string_tag(making, prototype, "DisposableStack")?;
        Ok((constructor, prototype))
    }

    /// The steps of the builtin `id` of this module.
    pub(crate) fn run_disposable_stack_builtin(
        &mut self,
        id: DisposableStackBuiltin,
        this: Value,
        args: &[Value],
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        let value = argument(args, 0);
        match id {
            DisposableStackBuiltin::Constructor => {
                self.stack_construct(new_target, Intrinsic::DisposableStackPrototype, false)
            }
            DisposableStackBuiltin::Adopt => {
                self.stack_adopt(this, value, argument(args, 1), false)
            }
            DisposableStackBuiltin::Defer => self.stack_defer(this, value, false),
            DisposableStackBuiltin::Dispose => self.disposable_stack_dispose(this),
            DisposableStackBuiltin::Move => self.stack_move(this, false),
            DisposableStackBuiltin::Use => self.stack_use(this, value, false),
            DisposableStackBuiltin::Disposed => self.stack_disposed(this, false),
        }
    }

    /// `DisposableStack.prototype.dispose ( )` (`#sec-disposablestack.prototype.dispose`): 1. Let
    /// disposableStack be the this value. 2. Perform ? RequireInternalSlot(disposableStack,
    /// [[DisposableState]]). 3. If disposableStack.[[DisposableState]] is disposed, return
    /// undefined. 4. Set disposableStack.[[DisposableState]] to disposed. 5. Return ?
    /// DisposeResources(disposableStack.[[DisposeCapability]], NormalCompletion(undefined)). The
    /// list leaves the stack with the state, and `dispose_resources_sync` keeps what it holds for
    /// as long as it runs; a termination out of a method is the answer and no further method is
    /// called.
    fn disposable_stack_dispose(&mut self, this: Value) -> Completion<Value> {
        let Some(list) = self.stack_begin_dispose(this, false)? else {
            return Ok(Value::Undefined);
        };
        self.dispose_resources_sync(&list, Ok(Value::Undefined))
    }
}
