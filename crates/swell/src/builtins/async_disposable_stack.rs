//! The AsyncDisposableStack objects (ECMA-262 27.4, `#sec-asyncdisposablestack-objects`), written
//! by `story:async-disposable-stack`: `%AsyncDisposableStack%` (`AsyncDisposableStack ( )`,
//! `#sec-asyncdisposablestack`) and `%AsyncDisposableStack.prototype%`
//! (`#sec-properties-of-the-asyncdisposablestack-prototype-object`) with `adopt`, `constructor`,
//! `defer`, `disposeAsync`, the getter `disposed`, `move`, `use`, `[%Symbol.asyncDispose%]` (the
//! function object of `disposeAsync`) and `[%Symbol.toStringTag%]`.
//!
//! The bodies of every method but `disposeAsync` are the disposal core's, written once for both
//! stacks (`ops/disposal.rs`, `stack_construct`, `stack_use`, `stack_adopt`, `stack_defer`,
//! `stack_move`, `stack_disposed`), called here with `asynchronous` true: the object is the
//! core's `ObjectKind::DisposableStack`. This file holds the table of the builtins and the calls.
//!
//! `disposeAsync` is an async method of the draft (`#sec-asyncdisposablestack.prototype.disposeasync`:
//! "This async method performs the following steps when called"), so it runs as a built-in async
//! function (`docs/design/engine.md`, "A built-in async function"; `object/async_builtin.rs`),
//! the second after `Array.fromAsync`. Its steps drive the core's resumable async DisposeResources
//! (`#sec-disposeresources`): [`DisposeAsyncState`] holds the [`DisposalProgress`] in the box of
//! the activation, [`Agent::dispose_async_next`] runs methods until one result must be awaited,
//! and each Await the core asks for is an Await of the activation (`async_builtin_await`); the
//! continuation hands the settlement to [`Agent::dispose_async_resume`] and asks for the next
//! round. The end of the disposal resolves the promise of the call with the completion
//! DisposeResources returns (`Return ? DisposeResources(...)`): undefined, or a rejection with
//! the error or the SuppressedError chain.
//!
//! What keeps the values alive: the progress lies in the box of the activation for the whole
//! disposal, while it waits at an Await and while a round of the core runs, and
//! `AsyncBuiltinActivation::trace` traces it there ([`DisposeAsyncState::trace`]). A round reaches
//! it through the agent each time it needs it (`dispose_async_next_in`) and keeps only the error
//! a method threw, so that the work of a disposal is linear in its list. `dispose_async_resume`
//! runs no code, so the progress is out of the box for it with no safe point in between, and it
//! keeps what it makes. A termination out of a round leaves the progress in the box, which the
//! collector frees with the activation, credited then: the activation stays running, no dispose
//! method is called again and the promise of the call stays pending for good ("A built-in async
//! function", item 3, HOST-282).

use crate::builtins::object::argument;
use crate::heap::collect::Mark;
use crate::host::Host;
use crate::host::agent::Agent;
use crate::host::outcome::{Abrupt, Completion};
use crate::object::async_builtin::{AsyncBuiltinSteps, Reached};
use crate::object::builtin_function::BuiltinId;
use crate::object::ordinary::OrdinaryData;
use crate::object::promise::ReactionType;
use crate::object::property::{Key, Property, Slot};
use crate::ops::disposal::{DisposalProgress, DisposalStep};
use crate::realm::intrinsics::{Intrinsic, Making};
use crate::value::{ObjectRef, Value};
use alloc::boxed::Box;

/// The builtins of this module, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AsyncDisposableStackBuiltin {
    /// `AsyncDisposableStack ( )` (27.4.1.1).
    Constructor,
    /// `AsyncDisposableStack.prototype.adopt ( value, onDisposeAsync )` (27.4.3.1).
    Adopt,
    /// `AsyncDisposableStack.prototype.defer ( onDisposeAsync )` (27.4.3.3).
    Defer,
    /// `AsyncDisposableStack.prototype.disposeAsync ( )` (27.4.3.4): a built-in async function.
    DisposeAsync,
    /// `AsyncDisposableStack.prototype.move ( )` (27.4.3.6).
    Move,
    /// `AsyncDisposableStack.prototype.use ( value )` (27.4.3.7).
    Use,
    /// `get AsyncDisposableStack.prototype.disposed` (27.4.3.5).
    Disposed,
}

/// The state of a call of `disposeAsync`, in a box of its own inside the box of its activation:
/// the progress of the async DisposeResources, `None` before the steps took the list out of the
/// stack, and for the length of one `dispose_async_resume`.
pub(crate) struct DisposeAsyncState {
    progress: Option<DisposalProgress>,
}

impl DisposeAsyncState {
    /// The state of a call whose steps have not begun.
    pub(crate) fn new() -> DisposeAsyncState {
        DisposeAsyncState { progress: None }
    }

    /// The bytes of this box, charged with the activation that owns it
    /// ([`AsyncBuiltinSteps::extra_bytes`]).
    pub(crate) fn box_bytes() -> u64 {
        u64::try_from(size_of::<DisposeAsyncState>()).unwrap_or(u64::MAX)
    }

    /// Every value the state holds: those of the progress while the disposal waits.
    pub(crate) fn trace(&self, mark: &mut Mark) {
        if let Some(progress) = &self.progress {
            progress.trace(mark);
        }
    }
}

impl<H: Host> Agent<H> {
    /// `%AsyncDisposableStack%` and `%AsyncDisposableStack.prototype%` of the realm being made.
    pub(crate) fn create_async_disposable_stack_constructor(
        &mut self,
        making: Making,
    ) -> Completion<(ObjectRef, ObjectRef)> {
        // 27.4.3: "is an ordinary object", whose [[Prototype]] is %Object.prototype%.
        let prototype =
            self.ordinary_object_create(Some(making.object_prototype), OrdinaryData::Plain)?;
        // 27.4.3.1 `adopt` (length 2: `value` and `onDisposeAsync`), then 27.4.3.2 `constructor`.
        self.define_builtin_method(
            making,
            prototype,
            "adopt",
            2,
            BuiltinId::AsyncDisposableStack(AsyncDisposableStackBuiltin::Adopt),
        )?;
        // 27.4.2: "length" 0 (27.4.1.1 has no parameter); its "prototype" (27.4.2.1) and the
        // prototype's "constructor" (27.4.3.2).
        let constructor = self.create_builtin_constructor(
            making,
            "AsyncDisposableStack",
            0,
            BuiltinId::AsyncDisposableStack(AsyncDisposableStackBuiltin::Constructor),
            prototype,
        )?;
        // 27.4.3.3 `defer`, 27.4.3.4 `disposeAsync`.
        self.define_builtin_method(
            making,
            prototype,
            "defer",
            1,
            BuiltinId::AsyncDisposableStack(AsyncDisposableStackBuiltin::Defer),
        )?;
        let dispose_async = self.define_builtin_method(
            making,
            prototype,
            "disposeAsync",
            0,
            BuiltinId::AsyncDisposableStack(AsyncDisposableStackBuiltin::DisposeAsync),
        )?;
        // 27.4.3.5: an accessor whose set accessor function is undefined, "get disposed",
        // { [[Enumerable]]: false, [[Configurable]]: true }.
        let disposed = self.create_builtin(
            making,
            "get disposed",
            0,
            BuiltinId::AsyncDisposableStack(AsyncDisposableStackBuiltin::Disposed),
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
        // 27.4.3.6 `move`, 27.4.3.7 `use`.
        for (name, id) in [
            ("move", AsyncDisposableStackBuiltin::Move),
            ("use", AsyncDisposableStackBuiltin::Use),
        ] {
            let length = u32::from(id == AsyncDisposableStackBuiltin::Use);
            self.define_builtin_method(
                making,
                prototype,
                name,
                length,
                BuiltinId::AsyncDisposableStack(id),
            )?;
        }
        // 27.4.3.8: the initial value of `[%Symbol.asyncDispose%]` is the function object of
        // `disposeAsync`, { [[Writable]]: true, [[Enumerable]]: false, [[Configurable]]: true }.
        self.add_property(
            prototype,
            Key::Symbol(making.symbols.async_dispose),
            Property::data(Value::Object(dispose_async), true, false, true),
        )?;
        // 27.4.3.9: "AsyncDisposableStack", { [[Writable]]: false, [[Enumerable]]: false,
        // [[Configurable]]: true }.
        self.define_to_string_tag(making, prototype, "AsyncDisposableStack")?;
        Ok((constructor, prototype))
    }

    /// The steps of the builtin `id` of this module.
    pub(crate) fn run_async_disposable_stack_builtin(
        &mut self,
        id: AsyncDisposableStackBuiltin,
        this: Value,
        args: &[Value],
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        match id {
            AsyncDisposableStackBuiltin::Constructor => {
                self.stack_construct(new_target, Intrinsic::AsyncDisposableStackPrototype, true)
            }
            AsyncDisposableStackBuiltin::Adopt => {
                self.stack_adopt(this, argument(args, 0), argument(args, 1), true)
            }
            AsyncDisposableStackBuiltin::Defer => self.stack_defer(this, argument(args, 0), true),
            AsyncDisposableStackBuiltin::DisposeAsync => {
                self.async_disposable_stack_dispose_async(this)
            }
            AsyncDisposableStackBuiltin::Move => self.stack_move(this, true),
            AsyncDisposableStackBuiltin::Use => self.stack_use(this, argument(args, 0), true),
            AsyncDisposableStackBuiltin::Disposed => self.stack_disposed(this, true),
        }
    }

    /// `AsyncDisposableStack.prototype.disposeAsync ( )` (`#sec-asyncdisposablestack.prototype.disposeasync`):
    /// its activation made with the promise of the call, its steps run to the first Await or their
    /// end, and the promise answered. `this` is held by the activation of the call.
    fn async_disposable_stack_dispose_async(&mut self, this: Value) -> Completion<Value> {
        let state = Box::new(DisposeAsyncState::new());
        self.start_async_builtin(
            AsyncBuiltinSteps::DisposeAsync(state),
            |agent, activation| agent.dispose_async_steps(activation, this),
        )
    }

    /// The steps of the call, from step 1 to the first Await.
    fn dispose_async_steps(&mut self, activation: ObjectRef, this: Value) -> Completion<Reached> {
        // 1. Let asyncDisposableStack be the this value. 2. Perform ? RequireInternalSlot(
        // asyncDisposableStack, [[AsyncDisposableState]]): a TypeError here is a throw
        // completion of the steps, which rejects the promise of the call. 3. If
        // asyncDisposableStack.[[AsyncDisposableState]] is disposed, return undefined. 4. Set it
        // to disposed.
        let Some(list) = self.stack_begin_dispose(this, true)? else {
            return Ok(Reached::Return(Value::Undefined));
        };
        // 5. Return ? DisposeResources(asyncDisposableStack.[[DisposableResourceStack]],
        // NormalCompletion(undefined)). The list is reachable again through the activation as
        // soon as the box holds it: no safe point lies between the two.
        let progress = self.dispose_async_begin(list, Ok(Value::Undefined));
        self.dispose_async_put(activation, progress)?;
        self.dispose_async_run(activation)
    }

    /// The continuation of the steps of `activation` from the Await it waited at, with the value
    /// it was fulfilled with (`Fulfill`) or the reason it was rejected with (`Reject`).
    pub(crate) fn dispose_async_continue(
        &mut self,
        activation: ObjectRef,
        kind: ReactionType,
        value: Value,
    ) -> Completion<Reached> {
        let settled = match kind {
            ReactionType::Fulfill => Ok(value),
            ReactionType::Reject => Err(value),
        };
        self.dispose_async_settle(activation, settled)?;
        self.dispose_async_run(activation)
    }

    /// The rounds of the disposal from where the progress stands: each round of the core, and
    /// each Await it asks for, until one Await suspends the activation or the disposal is over.
    fn dispose_async_run(&mut self, activation: ObjectRef) -> Completion<Reached> {
        loop {
            match self.dispose_async_next_in(activation, dispose_async_progress::<H>)? {
                // The end of DisposeResources: `Return ? outputCompletion`, which resolves the
                // promise of the call or, for a throw completion, rejects it.
                DisposalStep::Done(completion) => return completion.map(Reached::Return),
                DisposalStep::Await(value) => {
                    match self.async_builtin_await(activation, value) {
                        Ok(()) => return Ok(Reached::Await),
                        // `Completion(Await(...))` of the clause: a throw of the PromiseResolve of
                        // the await is the result of the method, settled as a rejection.
                        Err(Abrupt::Throw(reason)) => {
                            self.dispose_async_settle(activation, Err(reason))?;
                        }
                        Err(other) => return Err(other),
                    }
                }
            }
        }
    }

    /// The settlement `settled` of the await the core asked for, handed to it. The core's
    /// `dispose_async_resume` runs no code, so no collection falls while the progress is out of
    /// the box; it keeps the reason and the pending error itself.
    fn dispose_async_settle(
        &mut self,
        activation: ObjectRef,
        settled: Result<Value, Value>,
    ) -> Completion<()> {
        let mut progress = self.dispose_async_take(activation)?;
        let resumed = self.dispose_async_resume(&mut progress, settled);
        self.dispose_async_put(activation, progress)?;
        resumed
    }

    /// Put `progress` into the box of the activation, where the collector traces it.
    fn dispose_async_put(
        &mut self,
        activation: ObjectRef,
        progress: DisposalProgress,
    ) -> Completion<()> {
        match self.async_builtin_mut(activation)?.steps.as_mut() {
            AsyncBuiltinSteps::DisposeAsync(state) => {
                state.progress = Some(progress);
                Ok(())
            }
            AsyncBuiltinSteps::FromAsync(_) => Err(self.fault()),
        }
    }

    /// Take the progress out of the box of the activation, for a call that runs no code.
    fn dispose_async_take(&mut self, activation: ObjectRef) -> Completion<DisposalProgress> {
        let taken = match self.async_builtin_mut(activation)?.steps.as_mut() {
            AsyncBuiltinSteps::DisposeAsync(state) => state.progress.take(),
            AsyncBuiltinSteps::FromAsync(_) => None,
        };
        taken.ok_or_else(|| self.fault())
    }
}

/// The progress in the box of `activation`, for the rounds of the core
/// ([`Agent::dispose_async_next_in`]): they reach it through the agent each time they need it, so
/// that it stays in the box, where the collector traces it, while a dispose method runs.
fn dispose_async_progress<H: Host>(
    agent: &mut Agent<H>,
    activation: ObjectRef,
) -> Option<&mut DisposalProgress> {
    match agent.async_builtin_mut(activation).ok()?.steps.as_mut() {
        AsyncBuiltinSteps::DisposeAsync(state) => state.progress.as_mut(),
        AsyncBuiltinSteps::FromAsync(_) => None,
    }
}
