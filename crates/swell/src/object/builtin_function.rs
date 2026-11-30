//! Built-in function objects (ECMA-262 10.3, `#sec-built-in-function-objects`): [[Realm]],
//! [[InitialName]], [[Call]] (10.3.1) and [[Construct]] (10.3.2) of builtins and of host
//! functions (`docs/design/host-interface.md`, decision 14), CreateBuiltinFunction (10.3.4), and
//! the activations of running builtins. Written by `story:object-model-and-realms`.
//!
//! Every call into a function goes through [`Agent::builtin_call`] or the arms of
//! `object/mod.rs`: it charges a step, counts against `reentry_depth`, pushes an activation that
//! holds the callee, `this`, the arguments and `new_target`, and is a safe point (decision 4) once
//! the activation holds them. A builtin that keeps a value across a call into code puts it on the
//! agent's kept stack ([`Agent::keep`]), never only in a Rust local. A holder that reserves room
//! on the kept stack for many values (a sort's list, a list of keys) charges the growth before
//! it is made and, when it ends, gives the stack back the room it had and credits the growth
//! ([`KeptRoom`]).
//!
//! A host function's `Ok` and `Abrupt::Throw` values are checked before the engine uses them
//! (decision 6): a stale handle, a handle of another agent, or a constructor answer that is not
//! an object ends the run in `Terminated(EngineFault)`. What a host function returns in a run that
//! is terminated is not used, and not checked.
//!
//! A built-in function with slots (`Behaviour::Closure`, `story:promise-constructor-then-and-jobs`)
//! runs the steps of a [`BuiltinId`] with the slots an abstract operation gave it ([`Slots`]):
//! the resolving functions of a promise, the executor of NewPromiseCapability, and the two
//! functions of an `await` (`story:async-functions-and-await`). Its slots are boxed and charged
//! with it, as a host function's boxes are.
//!
//! The element functions of `Promise.all`, `allSettled` and `any` and the closures of
//! `Promise.prototype.finally` (`story:promise-statics-finally-and-aggregate-error`) are built-in
//! functions with slots of their own kind (`Behaviour::PromiseClosure`, [`PromiseSlots`]), so
//! that the matches over [`Slots`] in `ops/promise.rs` and `interp/async_function.rs`, which
//! have no wildcard, stay as they are. An element function holds its [[Index]], its
//! [[AlreadyCalled]] flag (shared by the two functions of an element of `allSettled`) and the
//! record of its call in an `Rc` ([`ElementRecord`]); each function is charged its box, the
//! flag's box and the record's box ("counted in the box of each closure").
//!
//! Two sites of the collector: the kind site [`BuiltinFunction::trace`] and the root site
//! [`trace_roots`] (the activations and the kept stack).

use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::vec::Vec;
use core::any::Any;
use core::cell::Cell;

use super::ObjectKind;
use super::property::Property;
use crate::heap::arena::Handle;
use crate::heap::collect::{Item, Mark};
use crate::host::agent::Agent;
use crate::host::host_object::{Brand, HostData, HostObject};
use crate::host::outcome::{Abrupt, Completion};
use crate::host::{Cx, ErrorKind, Host, HostCall, HostFn, Termination};
use crate::realm::intrinsics::Intrinsic;
use crate::value::{ObjectRef, StringRef, Value};

/// The builtins of this part, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BuiltinId {
    /// `%Function.prototype%` (20.2.3): "accepts any arguments and returns undefined".
    FunctionPrototype,
    /// `%ThrowTypeError%` (10.2.4.1).
    ThrowTypeError,
    /// `Error` and the NativeError constructors (20.5.1.1, 20.5.6.1.1).
    ErrorConstructor(ErrorKind),
    /// `Error.prototype.toString` (20.5.3.4).
    ErrorPrototypeToString,
    /// `Error.isError` (20.5.2.1), `story:global-this-uri-functions-and-is-error`.
    ErrorIsError,
    /// The builtins of `story:harness-builtins`, each module of `builtins/` with its own ids.
    Object(crate::builtins::object::ObjectBuiltin),
    Function(crate::builtins::function::FunctionBuiltin),
    Array(crate::builtins::array::ArrayBuiltin),
    String(crate::builtins::string::StringBuiltin),
    Math(crate::builtins::math::MathBuiltin),
    /// The builtins of `Date` (`story:date-object-clock-and-time-value`).
    Date(crate::builtins::date::DateBuiltin),
    Json(crate::builtins::json::JsonBuiltin),
    /// The builtins of `Map` and its iterators (`story:map-and-set`).
    Map(crate::builtins::map::MapBuiltin),
    /// The builtins of `Set` and its iterators (`story:map-and-set`).
    Set(crate::builtins::set::SetBuiltin),
    /// The builtins slice 2 takes early (`story:number-boolean-and-global-functions-early`),
    /// each module of `builtins/` with its own ids.
    Number(crate::builtins::number::NumberBuiltin),
    Boolean(crate::builtins::boolean::BooleanBuiltin),
    Global(crate::builtins::global::GlobalBuiltin),
    /// The builtins of `Symbol` (`story:symbol-constructor-and-well-known-symbols`).
    Symbol(crate::builtins::symbol::SymbolBuiltin),
    /// The builtins of the iterator objects
    /// (`story:iterator-protocol-and-array-string-iterators`).
    Iterator(crate::builtins::iterator::IteratorBuiltin),
    /// The builtins of the generator objects
    /// (`story:generator-functions-and-suspended-frames`).
    Generator(crate::builtins::generator::GeneratorBuiltin),
    /// `GeneratorFunction ( ...paramArgs, bodyArg )` (27.6.1.1),
    /// `story:generator-function-constructor`.
    GeneratorFunction,
    /// The builtins of `RegExp` (`story:regexp-objects-exec-and-literals`).
    RegExp(crate::builtins::regexp::RegExpBuiltin),
    /// The builtins of `Proxy`: the constructor, `Proxy.revocable` and the revoke function it
    /// makes, with the slots [`Slots::Revocable`] (`story:proxy-objects-and-access-traps`).
    Proxy(crate::builtins::proxy::ProxyBuiltin),
    /// The builtins of `Promise` and the built-in functions with slots its abstract operations
    /// make (`story:promise-constructor-then-and-jobs`).
    Promise(crate::builtins::promise::PromiseBuiltin),
    /// The two functions an `await` makes (`#sec-await`, steps 3 to 6:
    /// `ReactionType::Fulfill` for onFulfilled, `ReactionType::Reject` for onRejected), with the
    /// slots [`Slots::Await`] (`story:async-functions-and-await`; `interp/async_function.rs`).
    Await(crate::object::promise::ReactionType),
    /// `AsyncFunction ( ...paramArgs, bodyArg )` (`#sec-async-function-constructor-arguments`),
    /// `story:async-function-constructor`.
    AsyncFunction,
    /// The builtins of `%AsyncIteratorPrototype%` and `%AsyncFromSyncIteratorPrototype%` and
    /// the two functions of AsyncFromSyncIteratorContinuation, with the slots
    /// [`Slots::AsyncFromSync`] (`story:for-await-and-async-from-sync-iterator`).
    AsyncIteration(crate::builtins::async_iteration::AsyncIterationBuiltin),
    /// The statics of `Promise` that take an iterable or a callback, `withResolvers`, and the
    /// element functions of the first three
    /// (`story:promise-statics-finally-and-aggregate-error`).
    PromiseStatics(crate::builtins::promise_statics::PromiseStaticsBuiltin),
    /// `AggregateError ( errors, message [ , options ] )` (20.5.7.1.1), whose steps take
    /// `errors` before `message` (`story:promise-statics-finally-and-aggregate-error`).
    AggregateErrorConstructor,
    /// `SuppressedError ( error, suppressed, message )` (20.5.8.1.1), whose steps take `error`
    /// and `suppressed` before `message`
    /// (`story:resources-symbols-suppressed-error-and-disposal-core`).
    SuppressedErrorConstructor,
    /// The builtins of `%AsyncGeneratorPrototype%` and the two functions of
    /// AsyncGeneratorAwaitReturn, with the slots [`Slots::Await`]
    /// (`story:async-generators-and-their-request-queue`).
    AsyncGenerator(crate::builtins::async_generator::AsyncGeneratorBuiltin),
    /// `AsyncGeneratorFunction ( ...paramArgs, bodyArg )` (`#sec-asyncgeneratorfunction`),
    /// `story:async-generator-function-constructor`.
    AsyncGeneratorFunction,
    /// The two functions an Await of a built-in async function makes (`#sec-await`, steps 3
    /// to 6), with the slots [`Slots::Await`] that hold its activation
    /// (`object/async_builtin.rs`, `story:array-from-async`).
    AsyncBuiltinAwait(crate::object::promise::ReactionType),
    /// The functions of `%Reflect%` (`story:reflect-namespace`), none a constructor.
    Reflect(crate::builtins::reflect::ReflectBuiltin),
    /// `%WeakMap%` and the functions of `%WeakMap.prototype%` (`story:weak-map-and-weak-set`).
    WeakMap(crate::builtins::weak_map::WeakMapBuiltin),
    /// `%WeakSet%` and the functions of `%WeakSet.prototype%` (`story:weak-map-and-weak-set`).
    WeakSet(crate::builtins::weak_set::WeakSetBuiltin),
    /// `%WeakRef%` and `%WeakRef.prototype.deref%` (`story:weak-ref-and-kept-objects`).
    WeakRef(crate::builtins::weak_ref::WeakRefBuiltin),
    /// onFulfilled and onRejected of ExecuteAsyncModule (`#sec-execute-async-module`, steps 3
    /// to 7: `ReactionType::Fulfill` and `ReactionType::Reject`), with the slots
    /// [`Slots::AsyncModule`] that hold the module (`module/async_eval.rs`,
    /// `story:top-level-await`).
    AsyncModule(crate::object::promise::ReactionType),
    /// linkAndEvaluateClosure, fulfilledClosure and rejectedClosure of ContinueDynamicImport
    /// (`#sec-ContinueDynamicImport`), with the slots [`Slots::DynamicImport`] that hold the
    /// module and the promise of the `import()` (`module/dynamic.rs`, `story:dynamic-import`).
    DynamicImport(crate::module::dynamic::DynamicImportStep),
    /// `%BigInt%` and the functions of `%BigInt.prototype%`
    /// (`story:bigint-constructor-and-prototype`).
    BigInt(crate::builtins::bigint::BigIntBuiltin),
    /// `%ArrayBuffer%` and the functions of `%ArrayBuffer.prototype%` (`story:array-buffer`).
    ArrayBuffer(crate::builtins::array_buffer::ArrayBufferBuiltin),
    /// The functions of the typed arrays (stub of `story:array-buffer`, filled by the stories of
    /// `%TypedArray%`).
    #[expect(dead_code, reason = "filled by story:typed-array-ground")]
    TypedArray(crate::builtins::typed_array::TypedArrayBuiltin),
    /// `%DataView%` and the functions of `%DataView.prototype%` (stub of `story:array-buffer`,
    /// filled by `story:data-view-ground`).
    DataView(crate::builtins::data_view::DataViewBuiltin),
    /// `%DisposableStack%` and the functions of `%DisposableStack.prototype%`
    /// (`story:disposable-stack`).
    DisposableStack(crate::builtins::disposable_stack::DisposableStackBuiltin),
    /// `%FinalizationRegistry%` and the functions of `%FinalizationRegistry.prototype%`
    /// (`story:finalization-registry-and-cleanup-jobs`).
    FinalizationRegistry(crate::builtins::finalization_registry::FinalizationRegistryBuiltin),
    /// `%AsyncDisposableStack%` and the functions of `%AsyncDisposableStack.prototype%`
    /// (`story:async-disposable-stack`).
    AsyncDisposableStack(crate::builtins::async_disposable_stack::AsyncDisposableStackBuiltin),
}

/// A part of [`Agent::run_builtin`], which picks it for a [`BuiltinId`] of its groups.
type BuiltinPart<H> = fn(
    &mut Agent<H>,
    BuiltinId,
    ObjectRef,
    Value,
    &[Value],
    Option<ObjectRef>,
) -> Completion<Value>;

/// What a built-in function does when called.
pub(crate) enum Behaviour {
    Builtin(BuiltinId),
    /// A host function: its `HostFn<H>` and its host data.
    Host {
        steps: Box<dyn Any>,
        data: Option<HostObject>,
    },
    /// A built-in function with slots, made by an abstract operation (CreateBuiltinFunction with
    /// a list of additional internal slots, `#sec-createbuiltinfunction`): the builtin whose
    /// steps it runs and its slots, in a box charged with the function
    /// ([`Agent::create_builtin_closure`]).
    Closure {
        id: BuiltinId,
        slots: Box<Slots>,
    },
    /// A built-in function with slots of the statics of `Promise` or of `finally`: the builtin
    /// whose steps it runs and its slots, in a box charged with the function
    /// ([`Agent::create_promise_closure`]).
    PromiseClosure {
        id: BuiltinId,
        slots: Box<PromiseSlots>,
    },
}

/// The slots of an element function or of a closure of `finally`: what the Abstract Closure it
/// was made from captured. Matched without a wildcard.
pub(crate) enum PromiseSlots {
    /// A resolve element function of `Promise.all` or `allSettled`, a reject element function of
    /// `allSettled` or `any` (`#sec-performpromiseall` and the two after it): [[Index]],
    /// [[AlreadyCalled]], and the record the functions of one call share.
    Element {
        index: u32,
        already_called: Rc<Cell<bool>>,
        record: Rc<ElementRecord>,
    },
    /// thenFinally or catchFinally of `Promise.prototype.finally`
    /// (`#sec-promise.prototype.finally`, step 6): onFinally and the constructor.
    Finally {
        on_finally: Value,
        constructor: ObjectRef,
    },
    /// valueThunk or thrower of `finally`: the value it returns or throws.
    Thunk { value: Value },
}

/// What the element functions of one call of `Promise.all`, `allSettled` or `any` share:
/// [[Values]] or [[Errors]], an internal Array of the realm of the call that CreateArrayFromList
/// answers as it is once every element is in (no script reaches it before), the
/// [[Capability]] of the combined promise and [[RemainingElements]].
pub(crate) struct ElementRecord {
    pub(crate) values: ObjectRef,
    pub(crate) capability: crate::host::PromiseCapability,
    pub(crate) remaining: Cell<u64>,
}

impl ElementRecord {
    /// The bytes of the record's reference-counted box.
    pub(crate) fn bytes() -> u64 {
        u64::try_from(size_of::<(Cell<usize>, Cell<usize>, ElementRecord)>()).unwrap_or(u64::MAX)
    }
}

impl PromiseSlots {
    /// Every value the slots hold.
    fn trace(&self, mark: &mut Mark) {
        match self {
            PromiseSlots::Element { record, .. } => {
                mark.object(record.values);
                mark.object(record.capability.promise);
                mark.value(record.capability.resolve);
                mark.value(record.capability.reject);
            }
            PromiseSlots::Finally {
                on_finally,
                constructor,
            } => {
                mark.value(*on_finally);
                mark.object(*constructor);
            }
            PromiseSlots::Thunk { value } => mark.value(*value),
        }
    }

    /// The bytes the function with these slots is charged: the box of the slots, and for an
    /// element function the box of its [[AlreadyCalled]] flag and the box of the shared record,
    /// each counted in every function that holds it.
    pub(crate) fn bytes(&self) -> u64 {
        let shared = match self {
            PromiseSlots::Element { .. } => size_of::<(Cell<usize>, Cell<usize>, Cell<bool>)>()
                .saturating_add(usize::try_from(ElementRecord::bytes()).unwrap_or(usize::MAX)),
            PromiseSlots::Finally { .. } | PromiseSlots::Thunk { .. } => 0,
        };
        u64::try_from(size_of::<PromiseSlots>().saturating_add(shared)).unwrap_or(u64::MAX)
    }
}

/// The slots of a built-in function with slots: what the Abstract Closure it was made from
/// captured. Matched without a wildcard.
pub(crate) enum Slots {
    /// A resolving function of CreateResolvingFunctions (`#sec-createresolvingfunctions`): the
    /// promise to settle, and the flag its resolve and reject functions share, set when either
    /// runs.
    Resolving {
        promise: ObjectRef,
        already_resolved: Rc<Cell<bool>>,
    },
    /// executorClosure of NewPromiseCapability (`#sec-newpromisecapability`): the record
    /// resolvingFuncs, its [[Resolve]] and [[Reject]].
    Executor { resolve: Value, reject: Value },
    /// onFulfilled or onRejected of an `await` (`#sec-await`, steps 3 to 6;
    /// `docs/design/engine.md`, decision 3, "`async` functions on suspended frames", item 3):
    /// the activation of the `async` function that awaits, and the number of the suspension the
    /// function was made for. For an `await` of an async generator, and for the two functions
    /// of AsyncGeneratorAwaitReturn (`#sec-asyncgeneratorawaitreturn`), `activation` is the
    /// async generator object and `suspension` the number of its wait ("Async generators on
    /// suspended frames", item 1). For an Await of a built-in async function
    /// (`BuiltinId::AsyncBuiltinAwait`), `activation` is its activation
    /// (`object/async_builtin.rs`).
    Await {
        activation: ObjectRef,
        suspension: u64,
    },
    /// The unwrap function or the function that closes the sync iterator of
    /// AsyncFromSyncIteratorContinuation (`#sec-asyncfromsynciteratorcontinuation`;
    /// `builtins/async_iteration.rs`).
    AsyncFromSync(crate::builtins::async_iteration::AsyncFromSyncSlots),
    /// revokerClosure of `Proxy.revocable` (`#sec-proxy.revocable`, step 3): [[RevocableProxy]],
    /// the Proxy it revokes, `None` once it has run.
    Revocable { proxy: Option<ObjectRef> },
    /// onFulfilled or onRejected of ExecuteAsyncModule (`#sec-execute-async-module`): the
    /// module whose body's promise they react to (`module/async_eval.rs`).
    AsyncModule { module: Handle },
    /// A closure of ContinueDynamicImport (`#sec-ContinueDynamicImport`): the module loaded
    /// for the `import()` and the promise of its PromiseCapability Record, whose resolving
    /// functions only the engine reaches (`module/dynamic.rs`).
    DynamicImport { module: Handle, promise: ObjectRef },
}

impl Slots {
    /// Every value the slots hold.
    fn trace(&self, mark: &mut Mark) {
        match self {
            Slots::Resolving { promise, .. } => mark.object(*promise),
            Slots::Executor { resolve, reject } => {
                mark.value(*resolve);
                mark.value(*reject);
            }
            Slots::Await { activation, .. } => mark.object(*activation),
            Slots::AsyncFromSync(slots) => slots.trace(mark),
            Slots::Revocable { proxy } => {
                if let Some(proxy) = proxy {
                    mark.object(*proxy);
                }
            }
            Slots::AsyncModule { module } => mark.push(Item::Module(*module)),
            Slots::DynamicImport { module, promise } => {
                mark.push(Item::Module(*module));
                mark.object(*promise);
            }
        }
    }

    /// The bytes the function with these slots is charged: the box of the slots, and for a
    /// resolving function half of the shared flag's reference-counted box, so that the two
    /// functions of a promise are charged the flag once.
    pub(crate) fn bytes(&self) -> u64 {
        let shared = match self {
            Slots::Resolving { .. } => size_of::<(Cell<usize>, Cell<usize>, Cell<bool>)>() / 2,
            Slots::Executor { .. }
            | Slots::Await { .. }
            | Slots::AsyncFromSync(_)
            | Slots::Revocable { .. }
            | Slots::AsyncModule { .. }
            | Slots::DynamicImport { .. } => 0,
        };
        u64::try_from(size_of::<Slots>().saturating_add(shared)).unwrap_or(u64::MAX)
    }
}

/// The slots of a built-in function object.
pub(crate) struct BuiltinFunction {
    /// [[Realm]].
    pub(crate) realm: Option<Handle>,
    /// [[InitialName]].
    pub(crate) initial_name: Option<StringRef>,
    pub(crate) behaviour: Behaviour,
    /// Whether it has a [[Construct]].
    pub(crate) constructor: bool,
}

impl BuiltinFunction {
    /// Kind site of the collector: [[Realm]], [[InitialName]], what a host function's data
    /// lists, and the slots of a built-in function with slots.
    #[inline]
    pub(crate) fn trace(&self, mark: &mut Mark) {
        mark.count("object/builtin_function.rs BuiltinFunction::trace");
        if let Some(realm) = self.realm {
            mark.push(Item::Realm(realm));
        }
        if let Some(name) = self.initial_name {
            mark.value(Value::String(name));
        }
        match &self.behaviour {
            Behaviour::Builtin(_) | Behaviour::Host { data: None, .. } => {}
            Behaviour::Host {
                data: Some(data), ..
            } => data.trace(mark),
            Behaviour::Closure { slots, .. } => slots.trace(mark),
            Behaviour::PromiseClosure { slots, .. } => slots.trace(mark),
        }
    }

    /// A built-in function object, for the tests of the collector.
    #[cfg(test)]
    pub(crate) fn for_test() -> BuiltinFunction {
        BuiltinFunction {
            realm: None,
            initial_name: None,
            behaviour: Behaviour::Builtin(BuiltinId::FunctionPrototype),
            constructor: false,
        }
    }
}

/// Host data of a host function, kept as the data of a [`HostObject`] so that its `trace` is
/// called the one way host data is.
struct FunctionData(Box<dyn HostData>);

impl HostData for FunctionData {
    fn trace(&self, tracer: &mut crate::host::host_object::Tracer<'_>) {
        self.0.trace(tracer);
    }
}

/// The room a holder made on the kept stack (a sort's list, a list of keys and what is kept
/// with it): the capacity the stack had before ([`Agent::kept_room`]), which
/// [`Agent::end_kept_room`] gives back, and the charge of its growth ([`Agent::reserve_kept`]),
/// credited when the room drops.
pub(crate) struct KeptRoom {
    pub(crate) capacity: usize,
    pub(crate) charge: crate::heap::accounting::Charge,
}

/// The execution context of a running builtin (9.4): what the collector keeps while it runs.
pub(crate) struct Activation {
    pub(crate) callee: ObjectRef,
    pub(crate) this: Value,
    pub(crate) args: Vec<Value>,
    pub(crate) new_target: Option<ObjectRef>,
    /// The callee's [[Realm]], the current realm while it runs.
    pub(crate) realm: Option<Handle>,
}

/// Root site of the collector: the execution contexts, that is what the running builtins hold,
/// their activations and the values they keep across calls into code, and the realm of the
/// entry.
pub(crate) fn trace_roots<H: Host>(agent: &Agent<H>, mark: &mut Mark) {
    mark.count("object/builtin_function.rs trace_roots");
    for activation in &agent.activations {
        mark.object(activation.callee);
        mark.value(activation.this);
        for &arg in &activation.args {
            mark.value(arg);
        }
        if let Some(new_target) = activation.new_target {
            mark.object(new_target);
        }
        if let Some(realm) = activation.realm {
            mark.push(Item::Realm(realm));
        }
    }
    for &value in &agent.kept {
        mark.value(value);
    }
    // The realm the entry names (decision 7) is held by the host's `Realm` for the whole entry,
    // but the one `create_realm` sets is not yet: it is reported here, under the activations.
    if let Some(realm) = agent.entry_realm {
        mark.push(Item::Realm(realm));
    }
}

#[cfg(test)]
std::thread_local! {
    /// The values [`Agent::keep`] was called with in this thread, for the library tests that
    /// hold the work of an operation to a count linear in its input.
    pub(crate) static KEPT_VALUES: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
}

impl<H: Host> Agent<H> {
    /// Keep `value` alive until [`Agent::release`] of the mark this answers.
    pub(crate) fn keep(&mut self, value: Value) -> usize {
        #[cfg(test)]
        KEPT_VALUES.with(|count| count.set(count.get() + 1));
        let mark = self.kept.len();
        self.kept.push(value);
        mark
    }

    /// Drop what was kept since `mark`.
    pub(crate) fn release(&mut self, mark: usize) {
        self.kept.truncate(mark);
    }

    /// The room of the kept stack now, before a holder reserves more on it.
    pub(crate) fn kept_room(&self) -> KeptRoom {
        KeptRoom {
            capacity: self.kept.capacity(),
            charge: crate::heap::accounting::Charge::default(),
        }
    }

    /// Take a room of the kept stack, run `body` with it, and end the room on every way out:
    /// what `body` kept is released, the kept stack gets back the room it had, and the room's
    /// charge is given back.
    pub(crate) fn with_kept_room<T>(
        &mut self,
        body: impl FnOnce(&mut Self, &mut KeptRoom) -> Completion<T>,
    ) -> Completion<T> {
        let mark = self.kept.len();
        let mut room = self.kept_room();
        let answer = body(self, &mut room);
        self.end_kept_room(mark, &room);
        answer
    }

    /// Room on the kept stack for `more` values beyond its length: when it has none, its
    /// capacity grows to twice what it was, at least 16 and at least what is needed, charged
    /// to the memory budget into the charge of `room` before it is made; over the budget the
    /// run ends in `Terminated(MemoryBudget)`.
    pub(crate) fn reserve_kept(&mut self, room: &mut KeptRoom, more: usize) -> Completion<()> {
        let needed = self.kept.len().saturating_add(more);
        let capacity = self.kept.capacity();
        if needed <= capacity {
            return Ok(());
        }
        let wanted = capacity.saturating_mul(2).max(16).max(needed);
        let slots = u64::try_from(wanted - capacity).unwrap_or(u64::MAX);
        let slot = u64::try_from(size_of::<Value>()).unwrap_or(u64::MAX);
        let bytes = slots.saturating_mul(slot);
        if room.charge.grow(&mut self.heap.accounting, bytes).is_err() {
            return Err(self.terminate(Termination::MemoryBudget));
        }
        let length = self.kept.len();
        #[expect(
            clippy::disallowed_methods,
            reason = "charged to the room's `Charge` by `Charge::grow` before it grows"
        )]
        if self.kept.try_reserve_exact(wanted - length).is_err() {
            room.charge.release(bytes);
            return Err(self.terminate(Termination::MemoryBudget));
        }
        Ok(())
    }

    /// The end of a holder of the kept stack, whatever its completion: what was kept since
    /// `mark` is released and the kept stack is given back the room it had when `room` was
    /// taken; what its growth was charged is credited when `room` drops.
    pub(crate) fn end_kept_room(&mut self, mark: usize, room: &KeptRoom) {
        self.release(mark);
        let capacity = room.capacity.max(self.kept.len());
        self.kept.shrink_to(capacity);
    }

    /// CreateBuiltinFunction (`#sec-createbuiltinfunction`) with SetFunctionLength
    /// (`#sec-setfunctionlength`) and SetFunctionName (`#sec-setfunctionname`): `length` then
    /// `name`, each { [[Writable]]: false, [[Enumerable]]: false, [[Configurable]]: true }.
    /// `prototype` is `%Function.prototype%` of `realm` when `None`.
    pub(crate) fn create_builtin_function(
        &mut self,
        behaviour: Behaviour,
        length: u32,
        name: &str,
        realm: Handle,
        prototype: Option<ObjectRef>,
        constructor: bool,
    ) -> Completion<ObjectRef> {
        let prototype = match prototype {
            Some(prototype) => prototype,
            None => self.intrinsic(realm, Intrinsic::FunctionPrototype)?,
        };
        let name = self.new_string_str(name)?;
        let keep = self.keep(Value::String(name));
        let made = self.allocate_object(
            Some(prototype),
            ObjectKind::BuiltinFunction(BuiltinFunction {
                realm: Some(realm),
                initial_name: Some(name),
                behaviour,
                constructor,
            }),
        );
        self.release(keep);
        let function = made?;
        let length_key = self.name_key("length")?;
        self.add_property(
            function,
            length_key,
            Property::data(Value::Number(f64::from(length)), false, false, true),
        )?;
        let name_key = self.name_key("name")?;
        self.add_property(
            function,
            name_key,
            Property::data(Value::String(name), false, false, true),
        )?;
        Ok(function)
    }

    /// A host function (decision 14): CreateBuiltinFunction with the host's steps and data. The
    /// boxes of its steps and of its data (the box of `FunctionData` and what the host's box
    /// holds) are charged to the memory budget before the engine boxes anything; over the budget
    /// the run ends in `Terminated(MemoryBudget)`. The function records them in [`Grown`], so
    /// the sweep that frees it credits them; when no function is made they are credited at once.
    ///
    /// [`Grown`]: super::Grown
    pub(crate) fn create_host_function(
        &mut self,
        realm: Handle,
        name: &str,
        length: u32,
        steps: HostFn<H>,
        constructor: bool,
        data: Option<Box<dyn HostData>>,
    ) -> Completion<ObjectRef> {
        let data_bytes = data.as_deref().map_or(0, |data| {
            size_of::<FunctionData>().saturating_add(size_of_val(data))
        });
        let bytes =
            u64::try_from(size_of::<HostFn<H>>().saturating_add(data_bytes)).unwrap_or(u64::MAX);
        if self.heap.accounting.charge(bytes).is_err() {
            return Err(self.terminate(Termination::MemoryBudget));
        }
        let data = data.map(|data| HostObject {
            brand: Brand(0),
            data: Some(Box::new(FunctionData(data))),
            error_kind: None,
            is_html_dda: false,
        });
        let made = self.create_builtin_function(
            Behaviour::Host {
                steps: Box::new(steps),
                data,
            },
            length,
            name,
            realm,
            None,
            constructor,
        );
        let recorded = made.and_then(|function| {
            self.record_grown(function, bytes)?;
            Ok(function)
        });
        if recorded.is_err() {
            self.heap.accounting.credit(bytes);
        }
        recorded
    }

    /// Gives the host function `function` the [[IsHTMLDDA]] internal slot
    /// (`#sec-IsHTMLDDA-internal-slot`): sets the flag of the record in its
    /// [`Behaviour::Host`], making the record (brand 0, no data) when the function has none.
    /// The record sits inline in the behaviour, so the byte charge of the function does not
    /// change. A function that is not a host function is a broken invariant.
    pub(crate) fn set_host_function_html_dda(&mut self, function: ObjectRef) -> Completion<()> {
        let set = match &mut self.engine_object_mut(function)?.kind {
            ObjectKind::BuiltinFunction(BuiltinFunction {
                behaviour: Behaviour::Host { data, .. },
                ..
            }) => {
                data.get_or_insert_with(|| HostObject {
                    brand: Brand(0),
                    data: None,
                    error_kind: None,
                    is_html_dda: false,
                })
                .is_html_dda = true;
                true
            }
            _ => false,
        };
        if set { Ok(()) } else { Err(self.fault()) }
    }

    /// A built-in function with slots (CreateBuiltinFunction ( behaviour, length, "", « ... »
    /// ), `#sec-createbuiltinfunction`) in `realm`, which runs the steps of `id` with `slots`:
    /// not a constructor, its `name` the empty String. The box of its slots
    /// ([`Slots::bytes`]) is charged to the memory budget before it is made and recorded in the
    /// function's [`Grown`] as a host function's boxes are, so the sweep that frees it credits
    /// them; over the budget the run ends in `Terminated(MemoryBudget)`.
    ///
    /// [`Grown`]: super::Grown
    pub(crate) fn create_builtin_closure(
        &mut self,
        id: BuiltinId,
        slots: Slots,
        length: u32,
        realm: Handle,
    ) -> Completion<ObjectRef> {
        let bytes = slots.bytes();
        self.create_charged_closure(
            bytes,
            || Behaviour::Closure {
                id,
                slots: Box::new(slots),
            },
            length,
            realm,
        )
    }

    /// As [`Agent::create_builtin_closure`], for the slots of an element function or of a
    /// closure of `finally` ([`PromiseSlots::bytes`]).
    pub(crate) fn create_promise_closure(
        &mut self,
        id: BuiltinId,
        slots: PromiseSlots,
        length: u32,
        realm: Handle,
    ) -> Completion<ObjectRef> {
        let bytes = slots.bytes();
        self.create_charged_closure(
            bytes,
            || Behaviour::PromiseClosure {
                id,
                slots: Box::new(slots),
            },
            length,
            realm,
        )
    }

    /// A built-in function with slots whose box of `bytes` is charged before `behaviour` makes
    /// it and is recorded in the function's [`Grown`].
    ///
    /// [`Grown`]: super::Grown
    fn create_charged_closure(
        &mut self,
        bytes: u64,
        behaviour: impl FnOnce() -> Behaviour,
        length: u32,
        realm: Handle,
    ) -> Completion<ObjectRef> {
        if self.heap.accounting.charge(bytes).is_err() {
            return Err(self.terminate(Termination::MemoryBudget));
        }
        let made = self.create_builtin_function(behaviour(), length, "", realm, None, false);
        let recorded = made.and_then(|function| {
            self.record_grown(function, bytes)?;
            Ok(function)
        });
        if recorded.is_err() {
            self.heap.accounting.credit(bytes);
        }
        recorded
    }

    /// The slots of the built-in function with slots `function`; any other object is a broken
    /// invariant.
    pub(crate) fn closure_slots(&mut self, function: ObjectRef) -> Completion<&Slots> {
        if !matches!(
            self.engine_object(function)?.kind,
            ObjectKind::BuiltinFunction(BuiltinFunction {
                behaviour: Behaviour::Closure { .. },
                ..
            })
        ) {
            return Err(self.fault());
        }
        match &self.engine_object(function)?.kind {
            ObjectKind::BuiltinFunction(BuiltinFunction {
                behaviour: Behaviour::Closure { slots, .. },
                ..
            }) => Ok(slots.as_ref()),
            _ => Err(Abrupt::Terminated(Termination::EngineFault)),
        }
    }

    /// As [`Agent::closure_slots`], to change.
    pub(crate) fn closure_slots_mut(&mut self, function: ObjectRef) -> Completion<&mut Slots> {
        if !matches!(
            self.engine_object(function)?.kind,
            ObjectKind::BuiltinFunction(BuiltinFunction {
                behaviour: Behaviour::Closure { .. },
                ..
            })
        ) {
            return Err(self.fault());
        }
        match &mut self.engine_object_mut(function)?.kind {
            ObjectKind::BuiltinFunction(BuiltinFunction {
                behaviour: Behaviour::Closure { slots, .. },
                ..
            }) => Ok(slots.as_mut()),
            _ => Err(Abrupt::Terminated(Termination::EngineFault)),
        }
    }

    /// The slots of the element function or closure of `finally` `function`; any other object
    /// is a broken invariant.
    pub(crate) fn promise_closure_slots(
        &mut self,
        function: ObjectRef,
    ) -> Completion<&PromiseSlots> {
        if !matches!(
            self.engine_object(function)?.kind,
            ObjectKind::BuiltinFunction(BuiltinFunction {
                behaviour: Behaviour::PromiseClosure { .. },
                ..
            })
        ) {
            return Err(self.fault());
        }
        match &self.engine_object(function)?.kind {
            ObjectKind::BuiltinFunction(BuiltinFunction {
                behaviour: Behaviour::PromiseClosure { slots, .. },
                ..
            }) => Ok(slots.as_ref()),
            _ => Err(Abrupt::Terminated(Termination::EngineFault)),
        }
    }

    /// The bookkeeping of every call into a function (decision 2): the sticky termination, a
    /// step, and the re-entry count, whose bound throws a `RangeError` in the current realm.
    fn enter_function(&mut self) -> Completion<()> {
        #[cfg(test)]
        crate::object::string::copies::entered();
        self.running()?;
        self.charge_steps(1)?;
        let depth = u32::try_from(self.activations.len()).unwrap_or(u32::MAX);
        if depth > self.limits.reentry_depth {
            return Err(self.throw_error(ErrorKind::RangeError, "reentry_depth exceeded"));
        }
        Ok(())
    }

    /// [[Call]] (10.3.1) when `new_target` is `None`, [[Construct]] (10.3.2) otherwise, of the
    /// built-in function object `function`.
    pub(crate) fn builtin_call(
        &mut self,
        function: ObjectRef,
        this: Value,
        args: &[Value],
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        let (realm, id) = match &self.engine_object(function)?.kind {
            ObjectKind::BuiltinFunction(builtin) => (
                builtin.realm,
                match builtin.behaviour {
                    Behaviour::Builtin(id)
                    | Behaviour::Closure { id, .. }
                    | Behaviour::PromiseClosure { id, .. } => Some(id),
                    Behaviour::Host { .. } => None,
                },
            ),
            _ => return Err(self.fault()),
        };
        self.enter_function()?;
        // The activation's copy of the arguments lives while the builtin runs: charged before
        // it is made and credited after the activation is popped.
        let bytes = u64::try_from(size_of_val(args)).unwrap_or(u64::MAX);
        self.charge_bytes(bytes)?;
        #[cfg(test)]
        ACTIVATION_ARGUMENTS_COPIED.with(|copied| {
            let count = u64::try_from(args.len()).unwrap_or(u64::MAX);
            copied.set(copied.get().saturating_add(count));
        });
        self.activations.push(Activation {
            callee: function,
            this,
            args: args.to_vec(),
            new_target,
            realm,
        });
        let sites = self.throw_sites;
        let result = if self.safe_point().is_err() {
            Err(self.fault())
        } else {
            match id {
                Some(id) => self.run_builtin(id, function, this, args, new_target),
                None => self.run_host_function(function, this, args, new_target),
            }
        };
        self.activations.pop();
        self.heap.accounting.credit(bytes);
        // A normal answer after a throw recorded inside the builtin or host function: it caught
        // that throw (decision 13).
        if result.is_ok() && self.throw_sites != sites {
            self.end_throw_site();
        }
        result
    }

    /// The steps of a builtin of this part: picks the part of the groups of builtins `id` is in
    /// and calls it, through one call.
    ///
    /// Every re-entry through a builtin passes this frame and the frame of one part. In an
    /// unoptimised build an arm that calls a function holds copies of `function`, `this` and
    /// `new_target` of its own in its function's frame, about 40 bytes an arm: with all 35 arms
    /// in one match that frame was 1,424 bytes in the profile `stack-debug`, and the route through
    /// `toJSON` needed more than seven eighths of `min_stack_bytes()`. Here the match only picks
    /// a function pointer, so this frame holds one set of copies (192 bytes in `stack-debug`), and
    /// each part holds the arms of at most nine groups (432 to 544 bytes), so a route passes at
    /// most 736 bytes of dispatch where it passed 1,360 before the groups of `impl/weak`
    /// (measured on x86_64 with rustc 1.99.1). The groups are in the parts in the order of
    /// [`BuiltinId`]; a new group goes into the last part while it holds fewer than nine, else
    /// into a new part with an arm of its own here: nine arms keep a part and this frame within
    /// the 1,360 bytes every route passed before. Part d holds nine groups, part e eight
    /// (`DynamicImport`, `BigInt`, `ArrayBuffer`, `TypedArray`, `DataView`, `DisposableStack`,
    /// `FinalizationRegistry` and `AsyncDisposableStack`).
    fn run_builtin(
        &mut self,
        id: BuiltinId,
        function: ObjectRef,
        this: Value,
        args: &[Value],
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        let part: BuiltinPart<H> = match id {
            BuiltinId::FunctionPrototype
            | BuiltinId::ThrowTypeError
            | BuiltinId::ErrorConstructor(_)
            | BuiltinId::ErrorPrototypeToString
            | BuiltinId::ErrorIsError
            | BuiltinId::Object(_)
            | BuiltinId::Function(_)
            | BuiltinId::Array(_)
            | BuiltinId::String(_) => Self::run_builtin_part_a,
            BuiltinId::Math(_)
            | BuiltinId::Date(_)
            | BuiltinId::Json(_)
            | BuiltinId::Map(_)
            | BuiltinId::Set(_)
            | BuiltinId::Number(_)
            | BuiltinId::Boolean(_)
            | BuiltinId::Global(_)
            | BuiltinId::Symbol(_) => Self::run_builtin_part_b,
            BuiltinId::Iterator(_)
            | BuiltinId::RegExp(_)
            | BuiltinId::Proxy(_)
            | BuiltinId::Generator(_)
            | BuiltinId::GeneratorFunction
            | BuiltinId::Promise(_)
            | BuiltinId::Await(_)
            | BuiltinId::AsyncFunction
            | BuiltinId::AsyncIteration(_) => Self::run_builtin_part_c,
            BuiltinId::PromiseStatics(_)
            | BuiltinId::AggregateErrorConstructor
            | BuiltinId::SuppressedErrorConstructor
            | BuiltinId::AsyncGenerator(_)
            | BuiltinId::AsyncGeneratorFunction
            | BuiltinId::AsyncBuiltinAwait(_)
            | BuiltinId::Reflect(_)
            | BuiltinId::WeakMap(_)
            | BuiltinId::WeakSet(_)
            | BuiltinId::WeakRef(_)
            | BuiltinId::AsyncModule(_) => Self::run_builtin_part_d,
            BuiltinId::DynamicImport(_)
            | BuiltinId::BigInt(_)
            | BuiltinId::ArrayBuffer(_)
            | BuiltinId::TypedArray(_)
            | BuiltinId::DataView(_)
            | BuiltinId::DisposableStack(_)
            | BuiltinId::FinalizationRegistry(_)
            | BuiltinId::AsyncDisposableStack(_) => Self::run_builtin_part_e,
        };
        part(self, id, function, this, args, new_target)
    }

    /// A part of [`Agent::run_builtin`]: the steps of the builtins of its groups, an engine fault
    /// for an `id` of another part.
    #[inline(never)]
    fn run_builtin_part_a(
        &mut self,
        id: BuiltinId,
        function: ObjectRef,
        this: Value,
        args: &[Value],
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        match id {
            BuiltinId::FunctionPrototype => Ok(Value::Undefined),
            BuiltinId::ThrowTypeError => Err(self.throw_error(
                ErrorKind::TypeError,
                "'caller', 'callee' and 'arguments' may not be accessed",
            )),
            BuiltinId::ErrorConstructor(kind) => {
                self.error_constructor(kind, function, args, new_target)
            }
            BuiltinId::ErrorPrototypeToString => self.error_prototype_to_string(this),
            BuiltinId::ErrorIsError => self.error_is_error(args),
            BuiltinId::Object(id) => self.run_object_builtin(id, function, this, args, new_target),
            BuiltinId::Function(id) => {
                self.run_function_builtin(id, function, this, args, new_target)
            }
            BuiltinId::Array(id) => self.run_array_builtin(id, function, this, args, new_target),
            BuiltinId::String(id) => self.run_string_builtin(id, function, this, args, new_target),
            BuiltinId::Math(_)
            | BuiltinId::Date(_)
            | BuiltinId::Json(_)
            | BuiltinId::Map(_)
            | BuiltinId::Set(_)
            | BuiltinId::Number(_)
            | BuiltinId::Boolean(_)
            | BuiltinId::Global(_)
            | BuiltinId::Symbol(_)
            | BuiltinId::Iterator(_)
            | BuiltinId::RegExp(_)
            | BuiltinId::Proxy(_)
            | BuiltinId::Generator(_)
            | BuiltinId::GeneratorFunction
            | BuiltinId::Promise(_)
            | BuiltinId::Await(_)
            | BuiltinId::AsyncFunction
            | BuiltinId::AsyncIteration(_)
            | BuiltinId::PromiseStatics(_)
            | BuiltinId::AggregateErrorConstructor
            | BuiltinId::SuppressedErrorConstructor
            | BuiltinId::AsyncGenerator(_)
            | BuiltinId::AsyncGeneratorFunction
            | BuiltinId::AsyncBuiltinAwait(_)
            | BuiltinId::Reflect(_)
            | BuiltinId::WeakMap(_)
            | BuiltinId::WeakSet(_)
            | BuiltinId::WeakRef(_)
            | BuiltinId::AsyncModule(_)
            | BuiltinId::DynamicImport(_)
            | BuiltinId::BigInt(_)
            | BuiltinId::ArrayBuffer(_)
            | BuiltinId::TypedArray(_)
            | BuiltinId::DataView(_)
            | BuiltinId::DisposableStack(_)
            | BuiltinId::FinalizationRegistry(_)
            | BuiltinId::AsyncDisposableStack(_) => Err(self.fault()),
        }
    }

    /// A part of [`Agent::run_builtin`]: the steps of the builtins of its groups, an engine fault
    /// for an `id` of another part.
    #[inline(never)]
    fn run_builtin_part_b(
        &mut self,
        id: BuiltinId,
        function: ObjectRef,
        this: Value,
        args: &[Value],
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        match id {
            BuiltinId::Math(id) => self.run_math_builtin(id, function, this, args, new_target),
            BuiltinId::Date(id) => self.run_date_builtin(id, &this, args, &new_target),
            BuiltinId::Json(id) => self.run_json_builtin(id, function, this, args, new_target),
            BuiltinId::Map(id) => self.run_map_builtin(id, function, this, args, new_target),
            BuiltinId::Set(id) => self.run_set_builtin(id, function, this, args, new_target),
            BuiltinId::Number(id) => self.run_number_builtin(id, function, this, args, new_target),
            BuiltinId::Boolean(id) => {
                self.run_boolean_builtin(id, function, this, args, new_target)
            }
            BuiltinId::Global(id) => self.run_global_builtin(id, function, this, args, new_target),
            BuiltinId::Symbol(id) => self.run_symbol_builtin(id, function, this, args, new_target),
            BuiltinId::FunctionPrototype
            | BuiltinId::ThrowTypeError
            | BuiltinId::ErrorConstructor(_)
            | BuiltinId::ErrorPrototypeToString
            | BuiltinId::ErrorIsError
            | BuiltinId::Object(_)
            | BuiltinId::Function(_)
            | BuiltinId::Array(_)
            | BuiltinId::String(_)
            | BuiltinId::Iterator(_)
            | BuiltinId::RegExp(_)
            | BuiltinId::Proxy(_)
            | BuiltinId::Generator(_)
            | BuiltinId::GeneratorFunction
            | BuiltinId::Promise(_)
            | BuiltinId::Await(_)
            | BuiltinId::AsyncFunction
            | BuiltinId::AsyncIteration(_)
            | BuiltinId::PromiseStatics(_)
            | BuiltinId::AggregateErrorConstructor
            | BuiltinId::SuppressedErrorConstructor
            | BuiltinId::AsyncGenerator(_)
            | BuiltinId::AsyncGeneratorFunction
            | BuiltinId::AsyncBuiltinAwait(_)
            | BuiltinId::Reflect(_)
            | BuiltinId::WeakMap(_)
            | BuiltinId::WeakSet(_)
            | BuiltinId::WeakRef(_)
            | BuiltinId::AsyncModule(_)
            | BuiltinId::DynamicImport(_)
            | BuiltinId::BigInt(_)
            | BuiltinId::ArrayBuffer(_)
            | BuiltinId::TypedArray(_)
            | BuiltinId::DataView(_)
            | BuiltinId::DisposableStack(_)
            | BuiltinId::FinalizationRegistry(_)
            | BuiltinId::AsyncDisposableStack(_) => Err(self.fault()),
        }
    }

    /// A part of [`Agent::run_builtin`]: the steps of the builtins of its groups, an engine fault
    /// for an `id` of another part.
    #[inline(never)]
    fn run_builtin_part_c(
        &mut self,
        id: BuiltinId,
        function: ObjectRef,
        this: Value,
        args: &[Value],
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        match id {
            BuiltinId::Iterator(id) => {
                self.run_iterator_builtin(id, function, this, args, new_target)
            }
            BuiltinId::RegExp(id) => self.run_regexp_builtin(id, function, this, args, new_target),
            BuiltinId::Proxy(id) => self.run_proxy_builtin(id, function, args, new_target),
            BuiltinId::Generator(id) => {
                self.run_generator_builtin(id, function, this, args, new_target)
            }
            BuiltinId::GeneratorFunction => self.generator_function(function, args, new_target),
            BuiltinId::Promise(id) => {
                self.run_promise_builtin(id, function, this, args, new_target)
            }
            BuiltinId::Await(kind) => self.await_function(
                kind,
                function,
                args.first().copied().unwrap_or(Value::Undefined),
            ),
            BuiltinId::AsyncFunction => self.async_function(function, args, new_target),
            BuiltinId::AsyncIteration(id) => {
                self.run_async_iteration_builtin(id, function, this, args)
            }
            BuiltinId::FunctionPrototype
            | BuiltinId::ThrowTypeError
            | BuiltinId::ErrorConstructor(_)
            | BuiltinId::ErrorPrototypeToString
            | BuiltinId::ErrorIsError
            | BuiltinId::Object(_)
            | BuiltinId::Function(_)
            | BuiltinId::Array(_)
            | BuiltinId::String(_)
            | BuiltinId::Math(_)
            | BuiltinId::Date(_)
            | BuiltinId::Json(_)
            | BuiltinId::Map(_)
            | BuiltinId::Set(_)
            | BuiltinId::Number(_)
            | BuiltinId::Boolean(_)
            | BuiltinId::Global(_)
            | BuiltinId::Symbol(_)
            | BuiltinId::PromiseStatics(_)
            | BuiltinId::AggregateErrorConstructor
            | BuiltinId::SuppressedErrorConstructor
            | BuiltinId::AsyncGenerator(_)
            | BuiltinId::AsyncGeneratorFunction
            | BuiltinId::AsyncBuiltinAwait(_)
            | BuiltinId::Reflect(_)
            | BuiltinId::WeakMap(_)
            | BuiltinId::WeakSet(_)
            | BuiltinId::WeakRef(_)
            | BuiltinId::AsyncModule(_)
            | BuiltinId::DynamicImport(_)
            | BuiltinId::BigInt(_)
            | BuiltinId::ArrayBuffer(_)
            | BuiltinId::TypedArray(_)
            | BuiltinId::DataView(_)
            | BuiltinId::DisposableStack(_)
            | BuiltinId::FinalizationRegistry(_)
            | BuiltinId::AsyncDisposableStack(_) => Err(self.fault()),
        }
    }

    /// A part of [`Agent::run_builtin`]: the steps of the builtins of its groups, an engine fault
    /// for an `id` of another part.
    #[inline(never)]
    fn run_builtin_part_d(
        &mut self,
        id: BuiltinId,
        function: ObjectRef,
        this: Value,
        args: &[Value],
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        match id {
            BuiltinId::PromiseStatics(id) => {
                self.run_promise_statics_builtin(id, function, this, args)
            }
            BuiltinId::AggregateErrorConstructor | BuiltinId::SuppressedErrorConstructor => {
                self.extra_error_constructor(id, function, args, new_target)
            }
            BuiltinId::AsyncGenerator(id) => {
                self.run_async_generator_builtin(id, function, this, args)
            }
            BuiltinId::AsyncGeneratorFunction => {
                self.async_generator_function(function, args, new_target)
            }
            BuiltinId::AsyncBuiltinAwait(kind) => {
                self.async_builtin_await_function(kind, function, args)
            }
            BuiltinId::Reflect(id) => self.run_reflect_builtin(id, args),
            BuiltinId::WeakMap(id) => self.run_weak_map_builtin(id, this, args, new_target),
            BuiltinId::WeakSet(id) => self.run_weak_set_builtin(id, this, args, new_target),
            BuiltinId::WeakRef(id) => self.run_weak_ref_builtin(id, this, args, new_target),
            BuiltinId::AsyncModule(kind) => self.async_module_function(kind, function, args),
            BuiltinId::FunctionPrototype
            | BuiltinId::ThrowTypeError
            | BuiltinId::ErrorConstructor(_)
            | BuiltinId::ErrorPrototypeToString
            | BuiltinId::ErrorIsError
            | BuiltinId::Object(_)
            | BuiltinId::Function(_)
            | BuiltinId::Array(_)
            | BuiltinId::String(_)
            | BuiltinId::Math(_)
            | BuiltinId::Date(_)
            | BuiltinId::Json(_)
            | BuiltinId::Map(_)
            | BuiltinId::Set(_)
            | BuiltinId::Number(_)
            | BuiltinId::Boolean(_)
            | BuiltinId::Global(_)
            | BuiltinId::Symbol(_)
            | BuiltinId::Iterator(_)
            | BuiltinId::RegExp(_)
            | BuiltinId::Proxy(_)
            | BuiltinId::Generator(_)
            | BuiltinId::GeneratorFunction
            | BuiltinId::Promise(_)
            | BuiltinId::Await(_)
            | BuiltinId::AsyncFunction
            | BuiltinId::AsyncIteration(_)
            | BuiltinId::DynamicImport(_)
            | BuiltinId::BigInt(_)
            | BuiltinId::ArrayBuffer(_)
            | BuiltinId::TypedArray(_)
            | BuiltinId::DataView(_)
            | BuiltinId::DisposableStack(_)
            | BuiltinId::FinalizationRegistry(_)
            | BuiltinId::AsyncDisposableStack(_) => Err(self.fault()),
        }
    }

    /// A part of [`Agent::run_builtin`]: the steps of the builtins of its groups, an engine fault
    /// for an `id` of another part.
    #[inline(never)]
    fn run_builtin_part_e(
        &mut self,
        id: BuiltinId,
        function: ObjectRef,
        this: Value,
        args: &[Value],
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        match id {
            BuiltinId::DynamicImport(step) => self.dynamic_import_function(step, function, args),
            BuiltinId::BigInt(id) => self.run_bigint_builtin(id, this, args, new_target),
            BuiltinId::ArrayBuffer(id) => self.run_array_buffer_builtin(id, this, args, new_target),
            BuiltinId::TypedArray(id) => self.run_typed_array_builtin(id, this, args, new_target),
            BuiltinId::DataView(id) => self.run_data_view_builtin(id, this, args, new_target),
            BuiltinId::DisposableStack(id) => {
                self.run_disposable_stack_builtin(id, this, args, new_target)
            }
            BuiltinId::FinalizationRegistry(id) => {
                self.run_finalization_registry_builtin(id, this, args, new_target)
            }
            BuiltinId::AsyncDisposableStack(id) => {
                self.run_async_disposable_stack_builtin(id, this, args, new_target)
            }
            BuiltinId::FunctionPrototype
            | BuiltinId::ThrowTypeError
            | BuiltinId::ErrorConstructor(_)
            | BuiltinId::ErrorPrototypeToString
            | BuiltinId::ErrorIsError
            | BuiltinId::Object(_)
            | BuiltinId::Function(_)
            | BuiltinId::Array(_)
            | BuiltinId::String(_)
            | BuiltinId::Math(_)
            | BuiltinId::Date(_)
            | BuiltinId::Json(_)
            | BuiltinId::Map(_)
            | BuiltinId::Set(_)
            | BuiltinId::Number(_)
            | BuiltinId::Boolean(_)
            | BuiltinId::Global(_)
            | BuiltinId::Symbol(_)
            | BuiltinId::Iterator(_)
            | BuiltinId::RegExp(_)
            | BuiltinId::Proxy(_)
            | BuiltinId::Generator(_)
            | BuiltinId::GeneratorFunction
            | BuiltinId::Promise(_)
            | BuiltinId::Await(_)
            | BuiltinId::AsyncFunction
            | BuiltinId::AsyncIteration(_)
            | BuiltinId::PromiseStatics(_)
            | BuiltinId::AggregateErrorConstructor
            | BuiltinId::SuppressedErrorConstructor
            | BuiltinId::AsyncGenerator(_)
            | BuiltinId::AsyncGeneratorFunction
            | BuiltinId::AsyncBuiltinAwait(_)
            | BuiltinId::Reflect(_)
            | BuiltinId::WeakMap(_)
            | BuiltinId::WeakSet(_)
            | BuiltinId::WeakRef(_)
            | BuiltinId::AsyncModule(_) => Err(self.fault()),
        }
    }

    /// The steps of a host function: the `HostFn` with a `Cx`, then the check of what it
    /// returned (decision 6), then the interrupt check after its return or throw
    /// ([`Agent::check_interrupt_after`], decision 12): every caller from Rust, a getter, a
    /// setter, a conversion or an iterator's `next` as well as `Call` and `New`, sees a set flag
    /// end the run before it uses the answer (HOST-221).
    fn run_host_function(
        &mut self,
        function: ObjectRef,
        this: Value,
        args: &[Value],
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        let steps = match &self.engine_object(function)?.kind {
            ObjectKind::BuiltinFunction(BuiltinFunction {
                behaviour: Behaviour::Host { steps, .. },
                ..
            }) => steps.downcast_ref::<HostFn<H>>().copied(),
            _ => None,
        };
        let Some(steps) = steps else {
            return Err(self.fault());
        };
        let start = self.scope.len();
        let answer = steps(
            &mut Cx { agent: self },
            HostCall {
                this,
                args,
                new_target,
                callee: function,
            },
        );
        self.scope.truncate(start);
        // A terminated run ignores what the host function returned (decision 10).
        self.running()?;
        let answer = match answer {
            Ok(value) => {
                if self.heap.check_value(value).is_err() {
                    return Err(self.fault());
                }
                if new_target.is_some() && !matches!(value, Value::Object(_)) {
                    return Err(self.fault());
                }
                Ok(value)
            }
            Err(Abrupt::Throw(value)) => {
                if self.heap.check_value(value).is_err() {
                    return Err(self.fault());
                }
                Err(Abrupt::Throw(value))
            }
            Err(Abrupt::Terminated(termination)) => Err(self.terminate(termination)),
        };
        self.check_interrupt_after(answer)
    }
}

#[cfg(test)]
std::thread_local! {
    /// The argument values the activations of builtin calls copied, in the counting build of the
    /// tests; a test resets it before it reads it.
    pub(crate) static ACTIVATION_ARGUMENTS_COPIED: core::cell::Cell<u64> =
        const { core::cell::Cell::new(0) };
}

#[cfg(test)]
mod tests {
    use super::ACTIVATION_ARGUMENTS_COPIED;
    use crate::host::agent::Agent;
    use crate::host::hooks::test_host::{NoHooks, agent_with_realm_and, enter, limits};
    use crate::host::outcome::Abrupt;
    use crate::realm::intrinsics::Intrinsic;
    use crate::value::Value;
    use crate::{Realm, Termination};
    use alloc::format;
    use alloc::string::ToString;
    use alloc::vec::Vec;

    /// An agent with no step budget to speak of and a memory budget of what its realm holds
    /// plus 256 MiB, with its realm entered.
    fn roomy() -> (Agent<NoHooks>, Realm, u64) {
        let mut limits = limits();
        limits.steps_per_entry = u64::MAX;
        limits.memory_bytes = 1 << 30;
        let (mut agent, realm) = agent_with_realm_and(limits);
        let roomy_limit = agent.heap.bytes() + (1 << 28);
        agent.heap.accounting.set_limit(roomy_limit);
        enter(&mut agent, &realm);
        (agent, realm, roomy_limit)
    }

    /// A room of the kept stack ([`Agent::reserve_kept`], [`Agent::end_kept_room`]): a
    /// reservation of more than twice the capacity and more than 16 grows the stack to exactly
    /// the values reserved, and the room is charged the bytes of that growth before it is made,
    /// the account rising by them; keeping the values reserved grows nothing more; the end of
    /// the room gives the stack back its length and its capacity, and the drop of the room gives
    /// the account back its reading.
    #[test]
    fn a_room_of_the_kept_stack_is_charged_for_the_capacity_it_reserved() {
        let (mut agent, _realm, _) = roomy();
        agent.kept.shrink_to_fit();
        let mark = agent.kept.len();
        let capacity = agent.kept.capacity();
        let used = agent.heap.accounting.used();
        let slot = u64::try_from(size_of::<Value>()).unwrap();
        let mut room = agent.kept_room();
        let more = 2 * capacity + 17;
        agent.reserve_kept(&mut room, more).unwrap();
        let grown = agent.kept.capacity();
        assert_eq!(grown, mark + more);
        assert_eq!(
            room.charge.bytes(),
            u64::try_from(grown - capacity).unwrap() * slot
        );
        assert_eq!(agent.heap.accounting.used(), used + room.charge.bytes());
        for i in 0..more {
            agent.keep(Value::Number(f64::from(u32::try_from(i).unwrap())));
        }
        assert_eq!(agent.kept.capacity(), grown);
        agent.end_kept_room(mark, &room);
        assert_eq!((agent.kept.len(), agent.kept.capacity()), (mark, capacity));
        drop(room);
        assert_eq!(agent.heap.accounting.used(), used);
    }

    /// `docs/design/engine.md`, "Memory budget" (storage is charged before it is allocated and
    /// credited where its holder drops it), and the execution context of a built-in function's
    /// [[Call]] (BuiltinCallOrConstruct, `#sec-builtincallorconstruct`, step 8, the push of
    /// calleeContext):
    /// `Function.prototype` called with 100,000 Numbers under a budget of the reading after a
    /// collection plus half of their bytes ends in `Terminated(MemoryBudget)` before the
    /// arguments are copied into an activation, with no activation pushed. With the budget
    /// raised the call answers `undefined` and copies each argument once, and after a
    /// collection the reading is the one before.
    #[test]
    fn the_arguments_of_a_builtin_call_are_charged_before_they_are_recorded() {
        const N: u32 = 100_000;
        let (mut agent, realm, roomy_limit) = roomy();
        let realm_handle = agent.heap.roots.get_realm(&realm.0).unwrap();
        let prototype = agent
            .intrinsic(realm_handle, Intrinsic::FunctionPrototype)
            .unwrap();
        assert!(agent.collect().is_ok());
        let before = agent.heap_bytes().unwrap();
        let arguments: Vec<Value> = (0..N).map(|i| Value::Number(f64::from(i))).collect();
        let bytes = u64::from(N) * size_of::<Value>() as u64;
        agent.heap.accounting.set_limit(before + bytes / 2);
        ACTIVATION_ARGUMENTS_COPIED.with(|copied| copied.set(0));
        let depth = agent.activations.len();
        let answer = agent.builtin_call(prototype, Value::Undefined, &arguments, None);
        assert!(
            matches!(answer, Err(Abrupt::Terminated(Termination::MemoryBudget))),
            "{answer:?}"
        );
        assert_eq!(
            ACTIVATION_ARGUMENTS_COPIED.with(core::cell::Cell::get),
            0,
            "arguments copied before the memory budget ended the run"
        );
        assert_eq!(agent.activations.len(), depth, "an activation was pushed");
        agent.termination = None;
        agent.heap.accounting.set_limit(roomy_limit);
        let answer = agent.builtin_call(prototype, Value::Undefined, &arguments, None);
        assert!(matches!(answer, Ok(Value::Undefined)), "{answer:?}");
        assert_eq!(
            ACTIVATION_ARGUMENTS_COPIED.with(core::cell::Cell::get),
            u64::from(N)
        );
        assert!(agent.collect().is_ok());
        assert_eq!(agent.heap_bytes().unwrap(), before, "after the call");
    }

    /// `docs/design/engine.md`, "Memory budget" and "Collector" (a credit does not lower the
    /// bytes counted since the last collection, so a transient charge brings a collection
    /// forward): 12,500 calls of `Math.max` with eight arguments each, 100,000 arguments in all,
    /// under a roomy budget run at most one more collection per `MIN_TRIGGER_BYTES` of the
    /// arguments the calls charge than the collections counted on the base of the change, which
    /// charged nothing per call. Not with the feature `collect-every-safe-point`, where every
    /// safe point collects.
    #[cfg(not(feature = "collect-every-safe-point"))]
    #[test]
    fn a_loop_of_builtin_calls_collects_within_its_bound() {
        use crate::heap::MIN_TRIGGER_BYTES;
        use crate::{Outcome, Parsed, Source};
        const ARGUMENTS: u64 = 100_000;
        const ON_THE_BASE: u64 = 0;
        const SOURCE: &str = "for (var i = 0; i < 12500; i++) Math.max(i, i, i, i, i, i, i, i); i";
        let (mut agent, realm, _) = roomy();
        let Ok(Parsed::Parsed(script)) = agent.parse_script(&realm, Source::Utf8(SOURCE), None)
        else {
            panic!("{SOURCE} did not parse");
        };
        agent.heap.collections = 0;
        let outcome = agent.evaluate_script(&script);
        let Ok(Outcome::Normal(answer)) = outcome else {
            panic!("{outcome:?}");
        };
        let answer = agent.heap.roots.get(&answer);
        assert!(
            matches!(answer, Ok(Value::Number(n)) if n == 12_500.0),
            "{answer:?}"
        );
        let collections = agent.heap.collections;
        let charged = ARGUMENTS * size_of::<Value>() as u64;
        let bound = ON_THE_BASE + charged.div_ceil(MIN_TRIGGER_BYTES);
        assert!(
            collections <= bound,
            "{collections} collections, at most {bound}"
        );
    }

    /// The twin of `a_loop_of_builtin_calls_collects_within_its_bound` for `Math.min`, which
    /// shares the argument loop of `Math.max`: 12,500 calls with eight arguments each under a
    /// roomy budget run at most one more collection per `MIN_TRIGGER_BYTES` of the arguments
    /// the calls charge. Not with the feature `collect-every-safe-point`, where every safe
    /// point collects.
    #[cfg(not(feature = "collect-every-safe-point"))]
    #[test]
    fn a_loop_of_math_min_calls_collects_within_its_bound() {
        use crate::heap::MIN_TRIGGER_BYTES;
        use crate::{Outcome, Parsed, Source};
        const ARGUMENTS: u64 = 100_000;
        const ON_THE_BASE: u64 = 0;
        const SOURCE: &str = "for (var i = 0; i < 12500; i++) Math.min(i, i, i, i, i, i, i, i); i";
        let (mut agent, realm, _) = roomy();
        let Ok(Parsed::Parsed(script)) = agent.parse_script(&realm, Source::Utf8(SOURCE), None)
        else {
            panic!("{SOURCE} did not parse");
        };
        agent.heap.collections = 0;
        let outcome = agent.evaluate_script(&script);
        let Ok(Outcome::Normal(answer)) = outcome else {
            panic!("{outcome:?}");
        };
        let answer = agent.heap.roots.get(&answer);
        assert!(
            matches!(answer, Ok(Value::Number(n)) if n == 12_500.0),
            "{answer:?}"
        );
        let collections = agent.heap.collections;
        let charged = ARGUMENTS * size_of::<Value>() as u64;
        let bound = ON_THE_BASE + charged.div_ceil(MIN_TRIGGER_BYTES);
        assert!(
            collections <= bound,
            "{collections} collections, at most {bound}"
        );
    }

    /// The twin of `a_loop_of_math_min_calls_collects_within_its_bound` for `Math.hypot`, which
    /// shares the argument loop of `Math.max` and `Math.min`: 12,500 calls with eight arguments
    /// each under a roomy budget run at most one more collection per `MIN_TRIGGER_BYTES` of the
    /// arguments the calls charge. Not with the feature `collect-every-safe-point`, where every
    /// safe point collects. The script names the function `Math["hypot"]`: `libm-check` reads
    /// every line under `src/`, and `.hypot(` is the call of a method it refuses.
    #[cfg(not(feature = "collect-every-safe-point"))]
    #[test]
    fn a_loop_of_math_hypot_calls_collects_within_its_bound() {
        use crate::heap::MIN_TRIGGER_BYTES;
        use crate::{Outcome, Parsed, Source};
        const ARGUMENTS: u64 = 100_000;
        const ON_THE_BASE: u64 = 0;
        const SOURCE: &str =
            "for (var i = 0; i < 12500; i++) Math[\"hypot\"](i, i, i, i, i, i, i, i); i";
        let (mut agent, realm, _) = roomy();
        let Ok(Parsed::Parsed(script)) = agent.parse_script(&realm, Source::Utf8(SOURCE), None)
        else {
            panic!("{SOURCE} did not parse");
        };
        agent.heap.collections = 0;
        let outcome = agent.evaluate_script(&script);
        let Ok(Outcome::Normal(answer)) = outcome else {
            panic!("{outcome:?}");
        };
        let answer = agent.heap.roots.get(&answer);
        assert!(
            matches!(answer, Ok(Value::Number(n)) if n == 12_500.0),
            "{answer:?}"
        );
        let collections = agent.heap.collections;
        let charged = ARGUMENTS * size_of::<Value>() as u64;
        let bound = ON_THE_BASE + charged.div_ceil(MIN_TRIGGER_BYTES);
        assert!(
            collections <= bound,
            "{collections} collections, at most {bound}"
        );
    }

    /// The bytes a built-in function with slots is charged for its slots, which
    /// `tests/promises.rs` states as `RESOLVING_BOX_BYTES` and `EXECUTOR_BOX_BYTES`: the box of
    /// the slots, and for a resolving function half of the box of the flag it shares.
    #[test]
    fn the_slots_of_a_closure_are_charged_their_box() {
        use super::Slots;
        let (mut agent, realm, _) = roomy();
        let realm_handle = agent.heap.roots.get_realm(&realm.0).unwrap();
        let object = agent
            .intrinsic(realm_handle, Intrinsic::FunctionPrototype)
            .unwrap();
        let resolving = Slots::Resolving {
            promise: object,
            already_resolved: alloc::rc::Rc::new(core::cell::Cell::new(false)),
        };
        let executor = Slots::Executor {
            resolve: Value::Undefined,
            reject: Value::Undefined,
        };
        let awaiting = Slots::Await {
            activation: object,
            suspension: 1,
        };
        use crate::builtins::async_iteration::AsyncFromSyncSlots;
        let unwrap = Slots::AsyncFromSync(AsyncFromSyncSlots::Unwrap { done: false });
        let close = Slots::AsyncFromSync(AsyncFromSyncSlots::Close { iterator: object });
        let module = Slots::AsyncModule {
            module: crate::heap::arena::Handle {
                key: 0,
                index: 0,
                generation: 0,
            },
        };
        let size = size_of::<Slots>();
        assert_eq!(resolving.bytes(), 44, "the slots are {size} bytes");
        assert_eq!(executor.bytes(), 32, "the slots are {size} bytes");
        assert_eq!(awaiting.bytes(), 32, "the slots are {size} bytes");
        assert_eq!(unwrap.bytes(), 32, "the slots are {size} bytes");
        assert_eq!(close.bytes(), 32, "the slots are {size} bytes");
        assert_eq!(module.bytes(), 32, "the slots are {size} bytes");
    }

    /// The bytes an element function and a closure of `finally` are charged for their slots,
    /// which `tests/promise_statics.rs` states as `ELEMENT_BOX_BYTES`: the box of the slots, and
    /// for an element function the boxes of its flag and of the record of its call.
    #[test]
    fn the_slots_of_an_element_function_are_charged_their_boxes() {
        use super::{ElementRecord, PromiseSlots};
        let (mut agent, realm, _) = roomy();
        let realm_handle = agent.heap.roots.get_realm(&realm.0).unwrap();
        let object = agent
            .intrinsic(realm_handle, Intrinsic::FunctionPrototype)
            .unwrap();
        let element = PromiseSlots::Element {
            index: 0,
            already_called: alloc::rc::Rc::new(core::cell::Cell::new(false)),
            record: alloc::rc::Rc::new(ElementRecord {
                values: object,
                capability: crate::host::PromiseCapability {
                    promise: object,
                    resolve: Value::Undefined,
                    reject: Value::Undefined,
                },
                remaining: core::cell::Cell::new(1),
            }),
        };
        let finally = PromiseSlots::Finally {
            on_finally: Value::Undefined,
            constructor: object,
        };
        let thunk = PromiseSlots::Thunk {
            value: Value::Undefined,
        };
        let size = size_of::<PromiseSlots>();
        assert_eq!(ElementRecord::bytes(), 88, "the record's box");
        assert_eq!(element.bytes(), 144, "the slots are {size} bytes");
        assert_eq!(finally.bytes(), 32, "the slots are {size} bytes");
        assert_eq!(thunk.bytes(), 32, "the slots are {size} bytes");
    }

    /// One run of `source` in `across` after a collection, and its answer with `used()` read
    /// after a collection before and after it.
    fn collected_run(
        across: &mut crate::object::string::across::Across,
        source: &str,
    ) -> (crate::builtins::string::transform::tests::Answer, u64, u64) {
        let script = across.parse(source);
        across.agent.collect().unwrap();
        let before = across.used();
        let answer = across.evaluate(&script);
        across.agent.collect().unwrap();
        let after = across.used();
        drop(script);
        (answer, before, after)
    }

    /// `docs/design/engine.md`, "Memory budget": a holder of a room of the kept stack ends it
    /// on every way out (`Agent::with_kept_room`), so the kept stack gets back the capacity it
    /// had and the growth's charge is given back. Each holder, in an agent of its own, runs
    /// once with 1 element, then with 300: `apply` (`#sec-function.prototype.apply`),
    /// `JSON.parse` with a reviver (`#sec-json.parse`), `Function` with 300 parameters
    /// (`#sec-createdynamicfunction`) and `flat` of an array nested 300 deep
    /// (`#sec-array.prototype.flat`). After the call the kept stack has the capacity it had
    /// after the first run, and on a normal end and on a throw at element 150 `used()` reads
    /// what it read before (each read in a second round, the arenas keeping their capacity).
    /// `JSON.stringify` with a list of 300 property names holds the same.
    #[test]
    fn holders_give_the_kept_stack_back_its_room_across_a_call() {
        use crate::builtins::string::transform::tests::Answer;
        use crate::object::string::across::Across;
        let names = (0..300).map(|n| format!("\"a{n}\"")).collect::<Vec<_>>();
        let mut thrown_names = names.clone();
        thrown_names[150] = "t".to_string();
        let holders = [
            (
                "apply",
                "function f() { return 0; } var a = []; for (var i = 0; i < 300; i++) \
                 a.push(i); var b = a.slice(); Object.defineProperty(b, 150, { get: function \
                 () { throw 1; } });"
                    .to_string(),
                "f.apply(null, [1])".to_string(),
                "f.apply(null, a)".to_string(),
                "f.apply(null, b)".to_string(),
            ),
            (
                "JSON.parse",
                "var a = []; for (var i = 0; i < 300; i++) a.push(i); var t = \"[\" + \
                 a.join(\",\") + \"]\"; function r(k, v) { return v; } function q(k, v) { if \
                 (k === \"150\") throw 1; return v; }"
                    .to_string(),
                "JSON.parse(\"[1]\", r).length".to_string(),
                "JSON.parse(t, r).length".to_string(),
                "JSON.parse(t, q)".to_string(),
            ),
            (
                "Function",
                "var t = { toString: function () { throw 1; } };".to_string(),
                "Function(\"a0\", \"\").length".to_string(),
                format!("Function({}, \"\").length", names.join(", ")),
                format!("Function({}, \"\")", thrown_names.join(", ")),
            ),
            (
                "flat",
                "function deep(n, bad) { var x = [1]; for (var i = 1; i < n; i++) { if (i == \
                 bad) { var y = []; Object.defineProperty(y, 0, { get: function () { throw 1; \
                 } }); x = y; } else { x = [x]; } } return x; } var deepA = deep(300, -1); var \
                 deepB = deep(300, 150);"
                    .to_string(),
                "[1].flat(Infinity).length".to_string(),
                "deepA.flat(Infinity).length".to_string(),
                "deepB.flat(Infinity)".to_string(),
            ),
            (
                "JSON.stringify",
                "var l = []; for (var i = 0; i < 300; i++) l.push(\"k\" + i); var m = \
                 l.slice(); Object.defineProperty(m, 150, { get: function () { throw 1; } });"
                    .to_string(),
                "JSON.stringify({}, [\"k\"])".to_string(),
                "JSON.stringify({}, l)".to_string(),
                "JSON.stringify({}, m)".to_string(),
            ),
        ];
        for (name, setup, warm, measured, thrown) in holders {
            let mut across = Across::with_steps(1_000_000);
            assert!(matches!(across.run(&setup), Answer::Normal(_)), "{name}");
            assert!(matches!(across.run(&warm), Answer::Normal(_)), "{name}");
            let warm_capacity = across.agent.kept.capacity();
            assert!(warm_capacity < 300, "{name}: {warm_capacity}");
            for (source, normal) in [(&measured, true), (&thrown, false)] {
                for round in 0..2 {
                    let (answer, before, after) = collected_run(&mut across, source);
                    assert_eq!(
                        matches!(answer, Answer::Normal(_)),
                        normal,
                        "{name}: {answer:?}"
                    );
                    assert_eq!(
                        across.agent.kept.capacity(),
                        warm_capacity,
                        "{name}: {source}"
                    );
                    if round == 1 {
                        assert_eq!(after, before, "{name}: {source}");
                    }
                }
            }
        }
    }

    /// `docs/design/engine.md`, "Memory budget": a room of the kept stack whose growth the
    /// budget refuses ends the run in `Terminated(MemoryBudget)`, and `with_kept_room` ends the
    /// room on that way out too: `used()` and the kept stack's capacity read what they read
    /// before.
    #[test]
    fn a_kept_room_past_the_budget_ends_across_a_call() {
        let (mut agent, realm) =
            agent_with_realm_and(crate::object::string::across::story_limits());
        enter(&mut agent, &realm);
        let used = agent.heap.accounting.used();
        let capacity = agent.kept.capacity();
        agent.heap.accounting.set_limit(used + 64 * 1_024);
        let answer = agent.with_kept_room(|agent, room| {
            agent.reserve_kept(room, 200)?;
            for _ in 0..200 {
                agent.keep(Value::Undefined);
            }
            agent.reserve_kept(room, 100_000)
        });
        assert_eq!(answer, Err(Abrupt::Terminated(Termination::MemoryBudget)));
        assert_eq!(agent.heap.accounting.used(), used);
        assert_eq!(agent.kept.capacity(), capacity);
    }
}
