//! The disposal core of explicit resource management, `story:resources-symbols-suppressed-error-
//! and-disposal-core`: DisposableResource Records (`#sec-disposableresource-records`),
//! GetDisposeMethod and AddDisposableResource (`#sec-getdisposemethod`,
//! `#sec-adddisposableresource`), DisposeResources (`#sec-disposeresources`) for a sync scope and
//! as a resumable value for an async scope, the creation of a SuppressedError from two errors,
//! and the one body of each method of `DisposableStack` and `AsyncDisposableStack`
//! (`#sec-disposablestack-objects`, `#sec-asyncdisposablestack-objects`), keyed on a flag.
//!
//! A resource is a record of the value, its hint (the kind of the scope that added it) and its
//! dispose method as a [`ResourceMethod`]. The three closures the clauses make (the adopt of a
//! stack, the sync method that an async scope wraps, a plain method) are values of that enum that
//! [`Agent::call_resource_method`] runs, so no function object is made for them. The list is a
//! [`ResourceList`], charged to the memory budget by its capacity; every loop of the core charges
//! one step before each round and each call charges one more.
//!
//! The values a list holds are heap values of their own. A list in a stack object is traced
//! through [`DisposableStack::trace`]; a list outside one (the frame of a scope, the progress of
//! an async disposal) is traced by its owner ([`trace_resources`], [`DisposalProgress::trace`]).
//! [`Agent::dispose_resources_sync`] keeps what it reads for as long as it runs, so its caller
//! needs to keep nothing more than the list itself reachable afterwards.
//!
//! A termination out of a method ends the disposal at once and calls no further method
//! (`docs/design/engine.md`, "A termination closes nothing"); only a throw is chained.

#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "story:disposable-stack, story:async-disposable-stack and the stories of the `using` declarations call the core"
    )
)]

use crate::heap::accounting::ChargedVec;
use crate::heap::collect::Mark;
use crate::host::agent::Agent;
use crate::host::outcome::{Abrupt, Completion};
use crate::host::{ErrorKind, Host, Termination};
use crate::object::property::Key;
use crate::object::{ObjectKind, ObjectRecord};
use crate::realm::intrinsics::Intrinsic;
use crate::value::{ObjectRef, Value};
use alloc::boxed::Box;

/// The [[Kind]] of a DisposableResource Record (Table 14): `sync-dispose` for a resource a
/// `using` declaration or a DisposableStack added, `async-dispose` for an `await using`
/// declaration or an AsyncDisposableStack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DisposeHint {
    Sync,
    Async,
}

/// The [[DisposeMethod]] of a resource, with what its call needs. [`Agent::call_resource_method`]
/// runs each form with the resource's value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ResourceMethod {
    /// A function called with the resource's value as `this` and no argument: the method
    /// `[Symbol.dispose]` or `[Symbol.asyncDispose]` the value has, or the `onDispose` of
    /// `defer` (whose resource value is undefined).
    Function(Value),
    /// The closure of `adopt` (`#sec-disposablestack.prototype.adopt`): `callback` called with
    /// `argument` and an undefined `this`.
    Adopt { callback: Value, argument: Value },
    /// The closure of GetDisposeMethod for `async-dispose` that wraps a sync method
    /// (`#sec-getdisposemethod`): the method is called with the resource's value as `this`, and
    /// the call answers a promise resolved with undefined, or rejected with what the method
    /// threw.
    SyncToAsync(Value),
}

/// A DisposableResource Record (`#sec-disposableresource-records`): [[ResourceValue]] (undefined
/// when there is none), [[Kind]] and [[DisposeMethod]] (`None` for the resource of null or
/// undefined that an `await using` declaration or an AsyncDisposableStack records, which only
/// makes the disposal await). Immutable once made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DisposableResource {
    pub(crate) value: Value,
    pub(crate) hint: DisposeHint,
    pub(crate) method: Option<ResourceMethod>,
}

impl DisposableResource {
    /// The values the record holds: the resource and the values of its method, padded with
    /// undefined.
    fn values(&self) -> [Value; 3] {
        match self.method {
            None => [self.value, Value::Undefined, Value::Undefined],
            Some(ResourceMethod::Function(method) | ResourceMethod::SyncToAsync(method)) => {
                [self.value, method, Value::Undefined]
            }
            Some(ResourceMethod::Adopt { callback, argument }) => [self.value, callback, argument],
        }
    }
}

/// The resources of a scope or a stack, in the order they were added, charged to the memory
/// budget by capacity.
pub(crate) type ResourceList = ChargedVec<DisposableResource>;

/// Report every value of `list` to the collector: the trace function of the owners of a list.
pub(crate) fn trace_resources(list: &ResourceList, mark: &mut Mark) {
    for resource in list {
        for value in resource.values() {
            mark.value(value);
        }
    }
}

/// A DisposableStack or an AsyncDisposableStack object's slots (`#sec-disposablestack`,
/// `#sec-asyncdisposablestack`): [[DisposableState]] or [[AsyncDisposableState]] as `disposed`,
/// and [[DisposeCapability]]'s list as `resources`. One kind of object for both; `asynchronous`
/// says which, and `default_prototype` is the intrinsic prototype that `move` gives the new
/// stack of the same kind. `moved_to` is the stack `move` gave the list to: the draft hands the
/// DisposeCapability record itself to the new stack, so an AddDisposableResource that began
/// before the move (a `use` whose `[Symbol.dispose]` getter calls `move`) appends to the list
/// the new stack holds; [`Agent::push_resource`] follows it.
pub(crate) struct DisposableStack {
    pub(crate) asynchronous: bool,
    pub(crate) disposed: bool,
    pub(crate) resources: ResourceList,
    pub(crate) default_prototype: Intrinsic,
    pub(crate) moved_to: Option<ObjectRef>,
}

impl DisposableStack {
    /// The bytes of the box of the slots an object of this kind owns.
    fn box_bytes() -> u64 {
        u64::try_from(size_of::<DisposableStack>()).unwrap_or(u64::MAX)
    }

    /// Kind site of the collector: every value of the list.
    pub(crate) fn trace(&self, mark: &mut Mark) {
        trace_resources(&self.resources, mark);
        if let Some(moved) = self.moved_to {
            mark.object(moved);
        }
    }
}

/// Which wait a [`DisposalProgress`] is in, for the caller to settle before the next call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Waiting {
    /// None: the next call of `dispose_async_next` may be made.
    No,
    /// The Await of the result of a method: `dispose_async_resume` gets how it settled.
    Method,
    /// An Await of undefined: `dispose_async_resume` gets how it settled and ignores it.
    Undefined,
}

/// The state of an async DisposeResources (`#sec-disposeresources`) between its awaits:
/// `needsAwait`, `hasAwaited`, outputCompletion and the position in the list. The caller (the
/// `disposeAsync` of a stack, the compiled `await using` scope) drives it with
/// [`Agent::dispose_async_next`] and [`Agent::dispose_async_resume`] and keeps it reachable by
/// [`DisposalProgress::trace`] until it is done.
pub(crate) struct DisposalProgress {
    list: ResourceList,
    /// The resources before this index are not disposed yet.
    remaining: usize,
    needs_await: bool,
    has_awaited: bool,
    output: Completion<Value>,
    waiting: Waiting,
}

impl DisposalProgress {
    /// Every value the progress holds, the list's and the pending completion's.
    fn for_each_value(&self, mut each: impl FnMut(Value)) {
        for resource in &self.list {
            for value in resource.values() {
                each(value);
            }
        }
        if let Ok(value) | Err(Abrupt::Throw(value)) = self.output {
            each(value);
        }
    }

    /// Report every value to the collector: the trace function of the owner.
    #[cfg_attr(
        test,
        expect(dead_code, reason = "the owners of a progress are in later stories")
    )]
    pub(crate) fn trace(&self, mark: &mut Mark) {
        self.for_each_value(|value| mark.value(value));
    }
}

/// What the next round of an async disposal asks of its caller.
pub(crate) enum DisposalStep {
    /// Await this value (as `Await(value)` of the clause does), then call
    /// [`Agent::dispose_async_resume`] with how it settled.
    Await(Value),
    /// The disposal is over: the completion DisposeResources returns.
    Done(Completion<Value>),
}

impl<H: Host> Agent<H> {
    /// GetDisposeMethod ( value, kind ) (`#sec-getdisposemethod`): for `sync-dispose` the method
    /// `[Symbol.dispose]`; for `async-dispose` the method `[Symbol.asyncDispose]`, else the method
    /// `[Symbol.dispose]` as [`ResourceMethod::SyncToAsync`]; `None` when there is none. A value
    /// that is not an Object is a `TypeError`. The caller holds `value`.
    pub(crate) fn get_dispose_method(
        &mut self,
        value: Value,
        hint: DisposeHint,
    ) -> Completion<Option<ResourceMethod>> {
        if !matches!(value, Value::Object(_)) {
            return Err(self.throw_error(ErrorKind::TypeError, "the resource is not an object"));
        }
        let Some(symbols) = self.well_known() else {
            return Err(self.fault());
        };
        match hint {
            DisposeHint::Sync => Ok(self
                .get_method(value, Key::Symbol(symbols.dispose))?
                .map(ResourceMethod::Function)),
            DisposeHint::Async => {
                if let Some(method) = self.get_method(value, Key::Symbol(symbols.async_dispose))? {
                    return Ok(Some(ResourceMethod::Function(method)));
                }
                Ok(self
                    .get_method(value, Key::Symbol(symbols.dispose))?
                    .map(ResourceMethod::SyncToAsync))
            }
        }
    }

    /// The DisposableResource Record AddDisposableResource ( disposableResourceStack, value,
    /// kind [ , method ] ) (`#sec-adddisposableresource`) appends, or `None` where it appends
    /// nothing (null or undefined with `sync-dispose`). With a `method` the value is undefined; a
    /// null or undefined value with `async-dispose` makes a resource with no method; any other
    /// value must have a dispose method, else a `TypeError`. The caller holds `value`; what is
    /// answered is not kept.
    pub(crate) fn create_disposable_resource(
        &mut self,
        value: Value,
        hint: DisposeHint,
        method: Option<ResourceMethod>,
    ) -> Completion<Option<DisposableResource>> {
        if method.is_some() {
            return Ok(Some(DisposableResource {
                value: Value::Undefined,
                hint,
                method,
            }));
        }
        if matches!(value, Value::Null | Value::Undefined) {
            if hint == DisposeHint::Sync {
                return Ok(None);
            }
            return Ok(Some(DisposableResource {
                value: Value::Undefined,
                hint: DisposeHint::Async,
                method: None,
            }));
        }
        let Some(method) = self.get_dispose_method(value, hint)? else {
            return Err(
                self.throw_error(ErrorKind::TypeError, "the resource has no dispose method")
            );
        };
        Ok(Some(DisposableResource {
            value,
            hint,
            method: Some(method),
        }))
    }

    /// AddDisposableResource ( disposableResourceStack, value, kind [ , method ] )
    /// (`#sec-adddisposableresource`): the record of [`Agent::create_disposable_resource`]
    /// appended to `list`, its room reserved and charged first.
    pub(crate) fn add_disposable_resource(
        &mut self,
        list: &mut ResourceList,
        value: Value,
        hint: DisposeHint,
        method: Option<ResourceMethod>,
    ) -> Completion<()> {
        match self.create_disposable_resource(value, hint, method)? {
            Some(resource) => self.push_vec(list, resource),
            None => Ok(()),
        }
    }

    /// The call of the dispose method of `resource`, whichever form it has
    /// ([`ResourceMethod`]), charged one step before the call. A resource with no method is an
    /// engine fault. The caller keeps `resource`'s values.
    pub(crate) fn call_resource_method(
        &mut self,
        resource: &DisposableResource,
    ) -> Completion<Value> {
        self.charge_steps(1)?;
        let Some(method) = resource.method else {
            return Err(self.fault());
        };
        match method {
            ResourceMethod::Function(function) => self.call_value(function, resource.value, &[]),
            ResourceMethod::Adopt { callback, argument } => {
                self.call_value(callback, Value::Undefined, &[argument])
            }
            ResourceMethod::SyncToAsync(function) => {
                // The closure of GetDisposeMethod: 2. Let promiseCapability be !
                // NewPromiseCapability(%Promise%). 3. Let result be Completion(Call(syncMethod,
                // obj)). 4. IfAbruptRejectPromise(result, promiseCapability). 5. Perform !
                // Call(promiseCapability.[[Resolve]], undefined, « undefined »). 6. Return
                // promiseCapability.[[Promise]].
                let capability = self.intrinsic_capability()?;
                let mark = self.keep_capability(&capability);
                let answered = match self.call_value(function, resource.value, &[]) {
                    Ok(_) => self.resolve_capability(capability, Value::Undefined),
                    Err(abrupt) => self.reject_capability(capability, abrupt),
                };
                self.release(mark);
                answered
            }
        }
    }

    /// A SuppressedError of the current realm for DisposeResources (`#sec-disposeresources`):
    /// the own properties `error` and `suppressed` and no `message`. Runs no code; the two
    /// values are kept while it is made.
    pub(crate) fn create_suppressed_error(
        &mut self,
        error: Value,
        suppressed: Value,
    ) -> Completion<ObjectRef> {
        let realm = self.current_realm()?;
        self.create_suppressed_error_in(realm, None, error, suppressed)
    }

    /// The error DisposeResources leaves pending when a method throws `error`: `error` itself
    /// when nothing was pending, else a SuppressedError with [[error]] `error` and [[suppressed]]
    /// the `pending` value. The caller keeps both.
    fn chain_disposal_error(&mut self, error: Value, pending: Option<Value>) -> Completion<Value> {
        match pending {
            None => Ok(error),
            Some(suppressed) => Ok(Value::Object(
                self.create_suppressed_error(error, suppressed)?,
            )),
        }
    }

    /// DisposeResources ( disposableResourceStack, completion ) (`#sec-disposeresources`) for a
    /// sync scope: the methods of `list` called in reverse order, each with its value as `this`
    /// and no argument; a throw while another error is pending becomes a SuppressedError of the
    /// new one and the pending one; the answer is the pending completion. A termination ends it
    /// at once. Everything the list and the completion hold is kept until it returns; a round
    /// charges a step before it, and each call charges one more.
    pub(crate) fn dispose_resources_sync(
        &mut self,
        list: &ResourceList,
        completion: Completion<Value>,
    ) -> Completion<Value> {
        let room = list.len().saturating_mul(5).saturating_add(2);
        self.with_kept_room(|agent, kept| {
            agent.reserve_kept(kept, room)?;
            for resource in list {
                for value in resource.values() {
                    agent.keep(value);
                }
            }
            if let Ok(value) | Err(Abrupt::Throw(value)) = completion {
                agent.keep(value);
            }
            let mut output = completion;
            for resource in list.iter().rev() {
                agent.charge_steps(1)?;
                // A sync scope holds only `sync-dispose` resources, each with a method.
                if resource.hint != DisposeHint::Sync || resource.method.is_none() {
                    return Err(agent.fault());
                }
                match agent.call_resource_method(resource) {
                    Ok(_) => {}
                    Err(Abrupt::Throw(error)) => {
                        agent.keep(error);
                        let pending = match output {
                            Err(Abrupt::Throw(pending)) => Some(pending),
                            _ => None,
                        };
                        let thrown = agent.chain_disposal_error(error, pending)?;
                        agent.keep(thrown);
                        output = Err(Abrupt::Throw(thrown));
                    }
                    Err(terminated) => return Err(terminated),
                }
            }
            output
        })
    }

    /// The start of DisposeResources for an async scope: the progress over `list` with the
    /// pending `completion`. Nothing runs yet.
    pub(crate) fn dispose_async_begin(
        &mut self,
        list: ResourceList,
        completion: Completion<Value>,
    ) -> DisposalProgress {
        DisposalProgress {
            remaining: list.len(),
            list,
            needs_await: false,
            has_awaited: false,
            output: completion,
            waiting: Waiting::No,
        }
    }

    /// The next round of an async DisposeResources: it runs methods until one must be awaited and
    /// answers [`DisposalStep::Await`], or until the list is over and answers
    /// [`DisposalStep::Done`]. The caller settles the await, calls
    /// [`Agent::dispose_async_resume`], then calls this again; it keeps `progress` reachable
    /// ([`DisposalProgress::trace`]) across every call. A round charges a step before it, and each
    /// call charges one more. A termination out of a method is the answer and no further method
    /// is called.
    pub(crate) fn dispose_async_next(
        &mut self,
        progress: &mut DisposalProgress,
    ) -> Completion<DisposalStep> {
        if progress.waiting != Waiting::No {
            return Err(self.fault());
        }
        loop {
            self.charge_steps(1)?;
            let Some(index) = progress.remaining.checked_sub(1) else {
                // 9. If needsAwait is true and hasAwaited is false, then perform ! Await(undefined).
                // 11. Return ? outputCompletion.
                if progress.needs_await && !progress.has_awaited {
                    progress.has_awaited = true;
                    progress.waiting = Waiting::Undefined;
                    return Ok(DisposalStep::Await(Value::Undefined));
                }
                return Ok(DisposalStep::Done(progress.output));
            };
            let Some(&resource) = progress.list.get(index) else {
                return Err(self.fault());
            };
            // d. If kind is sync-dispose, needsAwait is true, and hasAwaited is false, then i.
            // Perform ! Await(undefined). ii. Set needsAwait to false.
            if resource.hint == DisposeHint::Sync && progress.needs_await && !progress.has_awaited {
                progress.needs_await = false;
                progress.waiting = Waiting::Undefined;
                return Ok(DisposalStep::Await(Value::Undefined));
            }
            progress.remaining = index;
            if resource.method.is_none() {
                // e. Else (no method), i. Assert: kind is async-dispose. ii. Set needsAwait to
                // true.
                progress.needs_await = true;
                continue;
            }
            match self.call_resource_method(&resource) {
                Ok(result) => {
                    // 1. If result is a normal completion and kind is async-dispose, then
                    // Set result to Completion(Await(result.[[Value]])), and hasAwaited to true.
                    if resource.hint == DisposeHint::Async {
                        progress.has_awaited = true;
                        progress.waiting = Waiting::Method;
                        return Ok(DisposalStep::Await(result));
                    }
                }
                Err(Abrupt::Throw(error)) => self.chain_pending(progress, error)?,
                Err(terminated) => return Err(terminated),
            }
        }
    }

    /// The settlement of the await `dispose_async_next` asked for: `Ok` with the value it
    /// fulfilled with, or `Err` with the reason it rejected with. A rejection of a method's
    /// result is a throw completion of that method (`#sec-disposeresources`, step c.ii), chained
    /// to the pending error; the await of undefined cannot reject. A call with no await pending is
    /// an engine fault.
    pub(crate) fn dispose_async_resume(
        &mut self,
        progress: &mut DisposalProgress,
        settled: Result<Value, Value>,
    ) -> Completion<()> {
        let waiting = progress.waiting;
        if waiting == Waiting::No {
            return Err(self.fault());
        }
        progress.waiting = Waiting::No;
        match (waiting, settled) {
            (Waiting::Method, Err(reason)) => self.chain_pending(progress, reason),
            _ => Ok(()),
        }
    }

    /// Make `error`, thrown by a method, the pending error of `progress`: a SuppressedError over
    /// the one pending, else `error` itself.
    fn chain_pending(&mut self, progress: &mut DisposalProgress, error: Value) -> Completion<()> {
        let pending = match progress.output {
            Err(Abrupt::Throw(pending)) => Some(pending),
            _ => None,
        };
        let mark = self.keep(error);
        let thrown = self.chain_disposal_error(error, pending);
        self.release(mark);
        progress.output = Err(Abrupt::Throw(thrown?));
        Ok(())
    }

    /// The stack object `this` is, or the `TypeError` of RequireInternalSlot ( this,
    /// [[DisposableState]] ) or ( this, [[AsyncDisposableState]] ) (`#sec-requireinternalslot`):
    /// `asynchronous` names the kind the method belongs to.
    fn stack_object(&mut self, this: Value, asynchronous: bool) -> Completion<ObjectRef> {
        if let Value::Object(object) = this
            && matches!(
                &self.engine_object(object)?.kind,
                ObjectKind::DisposableStack(stack) if stack.asynchronous == asynchronous
            )
        {
            return Ok(object);
        }
        let message = if asynchronous {
            "'this' is not an AsyncDisposableStack"
        } else {
            "'this' is not a DisposableStack"
        };
        Err(self.throw_error(ErrorKind::TypeError, message))
    }

    /// Run `operation` on the slots of the stack `object`, checked by the caller; any other object
    /// is a broken invariant. The operation runs no code.
    fn with_stack<T>(
        &mut self,
        object: ObjectRef,
        operation: impl FnOnce(&mut DisposableStack) -> T,
    ) -> Completion<T> {
        let answer = match self.heap.objects.get_mut(object.handle) {
            Ok(ObjectRecord {
                kind: ObjectKind::DisposableStack(stack),
                ..
            }) => Some(operation(stack)),
            _ => None,
        };
        answer.ok_or_else(|| self.fault())
    }

    /// Append `resource` to the list that the stack `object` held when the method began, its room
    /// reserved and charged first: that list is the DisposeCapability record, which `move` hands to
    /// the new stack, so the stack is found by following `moved_to` to the end of the chain. A
    /// stack disposed meanwhile holds a new empty list; the resource goes to it and is never
    /// disposed, as the draft appends to a capability that was run and emptied. The list is out of
    /// the object only while no code runs.
    fn push_resource(&mut self, object: ObjectRef, resource: DisposableResource) -> Completion<()> {
        let mut holder = object;
        while let Some(next) = self.with_stack(holder, |stack| stack.moved_to)? {
            holder = next;
        }
        let mut list = self.with_stack(holder, |stack| core::mem::take(&mut stack.resources))?;
        let pushed = self.push_vec(&mut list, resource);
        self.with_stack(holder, move |stack| stack.resources = list)?;
        pushed
    }

    /// A new stack object of `asynchronous`'s kind with the [[Prototype]] `prototype` and the
    /// resources `resources`: the box of its slots is charged with the object; over the budget
    /// the run ends in `Terminated(MemoryBudget)`.
    fn new_stack_object(
        &mut self,
        prototype: ObjectRef,
        default_prototype: Intrinsic,
        asynchronous: bool,
        resources: ResourceList,
    ) -> Completion<ObjectRef> {
        let stack = DisposableStack {
            asynchronous,
            disposed: false,
            resources,
            default_prototype,
            moved_to: None,
        };
        let record = ObjectRecord::new(
            Some(prototype),
            ObjectKind::DisposableStack(Box::new(stack)),
        );
        match self.heap.new_object(record, DisposableStack::box_bytes()) {
            Ok(object) => Ok(object),
            Err(_) => Err(self.terminate(Termination::MemoryBudget)),
        }
    }

    /// `DisposableStack ( )` and `AsyncDisposableStack ( )` (`#sec-disposablestack`,
    /// `#sec-asyncdisposablestack`): a call without NewTarget is a `TypeError`;
    /// OrdinaryCreateFromConstructor ( NewTarget, `default_prototype`, ... ) with a pending state
    /// and an empty list.
    pub(crate) fn stack_construct(
        &mut self,
        new_target: Option<ObjectRef>,
        default_prototype: Intrinsic,
        asynchronous: bool,
    ) -> Completion<Value> {
        let Some(new_target) = new_target else {
            return Err(self.throw_error(ErrorKind::TypeError, "the constructor requires 'new'"));
        };
        let prototype = self.get_prototype_from_constructor(new_target, default_prototype)?;
        let object = self.new_stack_object(
            prototype,
            default_prototype,
            asynchronous,
            ChargedVec::new(),
        )?;
        Ok(Value::Object(object))
    }

    /// The brand check and the state check every method that adds or moves resources begins
    /// with: the stack `this` is, and a `ReferenceError` when it is disposed. Charges one step.
    fn pending_stack(&mut self, this: Value, asynchronous: bool) -> Completion<ObjectRef> {
        let object = self.stack_object(this, asynchronous)?;
        self.charge_steps(1)?;
        if self.with_stack(object, |stack| stack.disposed)? {
            return Err(self.throw_error(ErrorKind::ReferenceError, "the stack is disposed"));
        }
        Ok(object)
    }

    /// The hint of the resources a stack of this kind adds.
    fn stack_hint(asynchronous: bool) -> DisposeHint {
        if asynchronous {
            DisposeHint::Async
        } else {
            DisposeHint::Sync
        }
    }

    /// `use ( value )` (`#sec-disposablestack.prototype.use`,
    /// `#sec-asyncdisposablestack.prototype.use`): AddDisposableResource with the hint of the
    /// kind; answers `value`.
    pub(crate) fn stack_use(
        &mut self,
        this: Value,
        value: Value,
        asynchronous: bool,
    ) -> Completion<Value> {
        let object = self.pending_stack(this, asynchronous)?;
        let hint = Self::stack_hint(asynchronous);
        if let Some(resource) = self.create_disposable_resource(value, hint, None)? {
            self.push_resource(object, resource)?;
        }
        Ok(value)
    }

    /// `adopt ( value, onDispose )` (`#sec-disposablestack.prototype.adopt`,
    /// `#sec-asyncdisposablestack.prototype.adopt`): a `TypeError` unless `on_dispose` is
    /// callable; the resource is [`ResourceMethod::Adopt`] of it and `value`; answers `value`.
    pub(crate) fn stack_adopt(
        &mut self,
        this: Value,
        value: Value,
        on_dispose: Value,
        asynchronous: bool,
    ) -> Completion<Value> {
        let object = self.pending_stack(this, asynchronous)?;
        if !self.is_callable(on_dispose)? {
            return Err(self.throw_error(ErrorKind::TypeError, "onDispose is not a function"));
        }
        let method = ResourceMethod::Adopt {
            callback: on_dispose,
            argument: value,
        };
        let hint = Self::stack_hint(asynchronous);
        if let Some(resource) =
            self.create_disposable_resource(Value::Undefined, hint, Some(method))?
        {
            self.push_resource(object, resource)?;
        }
        Ok(value)
    }

    /// `defer ( onDispose )` (`#sec-disposablestack.prototype.defer`,
    /// `#sec-asyncdisposablestack.prototype.defer`): a `TypeError` unless `on_dispose` is
    /// callable; the resource is `on_dispose` itself, called with no `this` and no argument;
    /// answers undefined.
    pub(crate) fn stack_defer(
        &mut self,
        this: Value,
        on_dispose: Value,
        asynchronous: bool,
    ) -> Completion<Value> {
        let object = self.pending_stack(this, asynchronous)?;
        if !self.is_callable(on_dispose)? {
            return Err(self.throw_error(ErrorKind::TypeError, "onDispose is not a function"));
        }
        let hint = Self::stack_hint(asynchronous);
        let method = Some(ResourceMethod::Function(on_dispose));
        if let Some(resource) = self.create_disposable_resource(Value::Undefined, hint, method)? {
            self.push_resource(object, resource)?;
        }
        Ok(Value::Undefined)
    }

    /// `move ( )` (`#sec-disposablestack.prototype.move`,
    /// `#sec-asyncdisposablestack.prototype.move`): a new stack of the same kind, its [[Prototype]]
    /// the default one of the current realm, that holds the resources; this one is disposed with
    /// none.
    pub(crate) fn stack_move(&mut self, this: Value, asynchronous: bool) -> Completion<Value> {
        let object = self.pending_stack(this, asynchronous)?;
        let default_prototype = self.with_stack(object, |stack| stack.default_prototype)?;
        let prototype = self.current_intrinsic(default_prototype)?;
        let resources = self.with_stack(object, |stack| {
            stack.disposed = true;
            core::mem::take(&mut stack.resources)
        })?;
        let moved = self.new_stack_object(prototype, default_prototype, asynchronous, resources)?;
        self.with_stack(object, |stack| stack.moved_to = Some(moved))?;
        Ok(Value::Object(moved))
    }

    /// `get disposed` (`#sec-get-disposablestack.prototype.disposed`,
    /// `#sec-get-asyncdisposablestack.prototype.disposed`): whether the state is disposed.
    pub(crate) fn stack_disposed(&mut self, this: Value, asynchronous: bool) -> Completion<Value> {
        let object = self.stack_object(this, asynchronous)?;
        self.charge_steps(1)?;
        let disposed = self.with_stack(object, |stack| stack.disposed)?;
        Ok(Value::Boolean(disposed))
    }

    /// The first steps of `dispose ( )` and `disposeAsync ( )` (`#sec-disposablestack.prototype.dispose`,
    /// `#sec-asyncdisposablestack.prototype.disposeasync`): `None` for a stack that is disposed
    /// already; else it is marked disposed and its list taken out of it, for DisposeResources.
    /// The list is no longer reachable from the stack: the caller keeps it reachable.
    pub(crate) fn stack_begin_dispose(
        &mut self,
        this: Value,
        asynchronous: bool,
    ) -> Completion<Option<ResourceList>> {
        let object = self.stack_object(this, asynchronous)?;
        self.charge_steps(1)?;
        self.with_stack(object, |stack| {
            if stack.disposed {
                None
            } else {
                stack.disposed = true;
                Some(core::mem::take(&mut stack.resources))
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{DisposalProgress, DisposalStep, DisposeHint, ResourceList};
    use crate::builtins::error::error_data;
    use crate::heap::accounting::ChargedVec;
    use crate::host::ErrorKind;
    use crate::host::agent::Agent;
    use crate::host::hooks::test_host::{
        NoHooks, agent_with_realm, agent_with_realm_and, enter, limits,
    };
    use crate::host::limits::Limits;
    use crate::host::outcome::{Abrupt, Completion};
    use crate::realm::intrinsics::Intrinsic;
    use crate::value::{ObjectRef, Realm, Value};
    use crate::{AgentState, Outcome, Parsed, Source, Termination};
    use alloc::string::String;

    /// Run `source` as a script of `realm`; it must complete normally.
    fn run(agent: &mut Agent<NoHooks>, realm: &Realm, source: &str) {
        let Ok(Parsed::Parsed(script)) = agent.parse_script(realm, Source::Utf8(source), None)
        else {
            panic!("{source} did not parse");
        };
        assert!(
            matches!(agent.evaluate_script(&script), Ok(Outcome::Normal(_))),
            "{source}"
        );
    }

    /// The text of the script `source` of `realm`, a normal completion's String.
    fn text_of(agent: &mut Agent<NoHooks>, realm: &Realm, source: &str) -> String {
        let Ok(Parsed::Parsed(script)) = agent.parse_script(realm, Source::Utf8(source), None)
        else {
            panic!("{source} did not parse");
        };
        let Ok(Outcome::Normal(root)) = agent.evaluate_script(&script) else {
            panic!("{source} did not complete normally");
        };
        let value = agent.with_cx(realm, |cx| cx.get(&root).unwrap()).unwrap();
        match value {
            Value::String(string) => agent
                .with_cx(realm, |cx| cx.to_rust_string_lossy(string).unwrap())
                .unwrap(),
            other => panic!("{source} answered {other:?}"),
        }
    }

    /// The global object of `realm`, and the realm entered for the operations of the test.
    fn enter_realm(agent: &mut Agent<NoHooks>, realm: &Realm) -> ObjectRef {
        enter(agent, realm);
        let handle = agent.heap.roots.get_realm(&realm.0).unwrap();
        agent.realm_record(handle).unwrap().global.unwrap()
    }

    /// The property `name` of `object`.
    fn read(agent: &mut Agent<NoHooks>, object: ObjectRef, name: &str) -> Value {
        let key = agent.name_key(name).unwrap();
        agent.get(object, key).unwrap()
    }

    /// Set the global `name` to `value`.
    fn publish(agent: &mut Agent<NoHooks>, global: ObjectRef, name: &str, value: Value) {
        let key = agent.name_key(name).unwrap();
        assert_eq!(agent.set(global, key, value, true), Ok(true));
    }

    /// The kind of the error `completion` threw.
    fn thrown_kind<T>(agent: &mut Agent<NoHooks>, completion: Completion<T>) -> Option<ErrorKind> {
        match completion {
            Err(Abrupt::Throw(Value::Object(error))) => {
                error_data(&agent.engine_object(error).unwrap().kind)
            }
            _ => panic!("expected a throw"),
        }
    }

    /// Keep every value `progress` holds, so that a collection in the next call cannot free it.
    fn keep_progress(agent: &mut Agent<NoHooks>, progress: &DisposalProgress) {
        progress.for_each_value(|value| {
            agent.keep(value);
        });
    }

    /// A stack helper refuses a stack of the other kind (`#sec-properties-of-the-disposablestack-prototype-object`,
    /// RequireInternalSlot of [[DisposableState]] or [[AsyncDisposableState]]): two stack objects made by
    /// `stack_construct`, one of each kind, and each helper called on the other throws a `TypeError`;
    /// on its own kind each answers, and a construct without a new target is a `TypeError`.
    #[test]
    fn a_stack_helper_refuses_a_stack_of_the_other_kind() {
        let (mut agent, realm) = agent_with_realm();
        let _global = enter_realm(&mut agent, &realm);
        let handle = agent.heap.roots.get_realm(&realm.0).unwrap();
        let constructor = agent.intrinsic(handle, Intrinsic::Object).unwrap();
        let sync = agent
            .stack_construct(Some(constructor), Intrinsic::ObjectPrototype, false)
            .unwrap();
        agent.keep(sync);
        let asynchronous = agent
            .stack_construct(Some(constructor), Intrinsic::ObjectPrototype, true)
            .unwrap();
        agent.keep(asynchronous);
        let callback = Value::Object(constructor);
        for (stack, other) in [(sync, true), (asynchronous, false)] {
            let completion = agent.stack_use(stack, Value::Undefined, other);
            assert_eq!(
                thrown_kind(&mut agent, completion),
                Some(ErrorKind::TypeError)
            );
            let completion = agent.stack_adopt(stack, Value::Undefined, callback, other);
            assert_eq!(
                thrown_kind(&mut agent, completion),
                Some(ErrorKind::TypeError)
            );
            let completion = agent.stack_defer(stack, callback, other);
            assert_eq!(
                thrown_kind(&mut agent, completion),
                Some(ErrorKind::TypeError)
            );
            let completion = agent.stack_move(stack, other);
            assert_eq!(
                thrown_kind(&mut agent, completion),
                Some(ErrorKind::TypeError)
            );
            let completion = agent.stack_disposed(stack, other);
            assert_eq!(
                thrown_kind(&mut agent, completion),
                Some(ErrorKind::TypeError)
            );
            let completion = agent.stack_begin_dispose(stack, other);
            assert_eq!(
                thrown_kind(&mut agent, completion),
                Some(ErrorKind::TypeError)
            );
        }
        let completion = agent.stack_construct(None, Intrinsic::ObjectPrototype, false);
        assert_eq!(
            thrown_kind(&mut agent, completion),
            Some(ErrorKind::TypeError)
        );
        for (stack, flag) in [(sync, false), (asynchronous, true)] {
            assert_eq!(agent.stack_disposed(stack, flag), Ok(Value::Boolean(false)));
            assert_eq!(
                agent.stack_defer(stack, callback, flag),
                Ok(Value::Undefined)
            );
            let list = agent.stack_begin_dispose(stack, flag).unwrap().unwrap();
            assert_eq!(list.len(), 1);
            assert_eq!(agent.stack_disposed(stack, flag), Ok(Value::Boolean(true)));
            assert!(agent.stack_begin_dispose(stack, flag).unwrap().is_none());
            let completion = agent.stack_defer(stack, callback, flag);
            assert_eq!(
                thrown_kind(&mut agent, completion),
                Some(ErrorKind::ReferenceError)
            );
        }
    }

    /// DisposeResources (`#sec-disposeresources`) for a sync scope: three objects whose
    /// `[Symbol.dispose]` methods log, the last two throw; the list built by
    /// `add_disposable_resource`, with null and undefined adding nothing and a value without the
    /// method a `TypeError`; `dispose_resources_sync` with a throw completion calls the methods
    /// in reverse order and answers a SuppressedError whose `error` is the later throw and whose
    /// `suppressed` is the one pending, chained as the specification gives.
    #[test]
    fn dispose_resources_runs_in_reverse_and_chains_suppressed_errors() {
        let (mut agent, realm) = agent_with_realm();
        run(
            &mut agent,
            &realm,
            "var log = [], first = 'first', eb = 'eb', ec = 'ec';\n\
             var a = { [Symbol.dispose]() { log.push('a'); } };\n\
             var b = { [Symbol.dispose]() { log.push('b'); throw eb; } };\n\
             var c = { [Symbol.dispose]() { log.push('c'); throw ec; } };\n\
             var plain = {};",
        );
        let global = enter_realm(&mut agent, &realm);
        let mut list: ResourceList = ChargedVec::new();
        for name in ["a", "b", "c"] {
            let value = read(&mut agent, global, name);
            agent
                .add_disposable_resource(&mut list, value, DisposeHint::Sync, None)
                .unwrap();
        }
        assert_eq!(list.len(), 3);
        for value in [Value::Null, Value::Undefined] {
            agent
                .add_disposable_resource(&mut list, value, DisposeHint::Sync, None)
                .unwrap();
        }
        assert_eq!(list.len(), 3);
        for value in [read(&mut agent, global, "plain"), Value::Number(1.0)] {
            let added = agent.add_disposable_resource(&mut list, value, DisposeHint::Sync, None);
            assert_eq!(thrown_kind(&mut agent, added), Some(ErrorKind::TypeError));
        }
        assert_eq!(list.len(), 3);
        let first = read(&mut agent, global, "first");
        let result = agent.dispose_resources_sync(&list, Err(Abrupt::Throw(first)));
        let Err(Abrupt::Throw(error)) = result else {
            panic!("{result:?}");
        };
        publish(&mut agent, global, "result", error);
        assert_eq!(
            text_of(
                &mut agent,
                &realm,
                "var s2 = result, s1 = s2.suppressed;\n\
                 [log.join(), s2 instanceof SuppressedError, s2.error === eb,\n\
                  s1 instanceof SuppressedError, s1.error === ec, s1.suppressed === first,\n\
                  Object.getOwnPropertyNames(s2).join('+')].join('|');"
            ),
            "c,b,a|true|true|true|true|true|error+suppressed"
        );
        let mut empty = ChargedVec::new();
        agent
            .add_disposable_resource(&mut empty, Value::Null, DisposeHint::Async, None)
            .unwrap();
        assert_eq!(empty.len(), 1);
        assert_eq!(empty[0].method, None);
        // With nothing to dispose the completion passes through.
        let none: ResourceList = ChargedVec::new();
        assert_eq!(
            agent.dispose_resources_sync(&none, Ok(Value::Number(7.0))),
            Ok(Value::Number(7.0))
        );
        // A round charges a step and each call charges one more: the builtin
        // `%Iterator.prototype%[@@dispose]` is the cheapest method a script can hand over (five
        // steps a resource: the round, the call, and three of the builtin).
        run(
            &mut agent,
            &realm,
            "var it = Object.create(Object.getPrototypeOf(Object.getPrototypeOf([][Symbol.iterator]())));",
        );
        let global = enter_realm(&mut agent, &realm);
        let mut cheap: ResourceList = ChargedVec::new();
        for _ in 0..3 {
            let value = read(&mut agent, global, "it");
            agent
                .add_disposable_resource(&mut cheap, value, DisposeHint::Sync, None)
                .unwrap();
        }
        let steps = agent.steps;
        assert_eq!(
            agent.dispose_resources_sync(&cheap, Ok(Value::Undefined)),
            Ok(Value::Undefined)
        );
        assert_eq!(agent.steps - steps, 15);
    }

    /// DisposeResources (`#sec-disposeresources`) for an async scope, as the resumable form:
    /// `dispose_async_next` answers `Await` for each resource with a method, in reverse order,
    /// and `Done` after the last; `dispose_async_resume` with a rejection chains a
    /// SuppressedError as `dispose_resources_sync` does; a resource with no method (null or
    /// undefined of `await using`) makes one `Await(undefined)` at the end unless a method was
    /// awaited, and a sync resource after it makes that await first.
    #[test]
    fn dispose_resources_async_form_awaits_each_result_in_turn() {
        let (mut agent, realm) = agent_with_realm();
        run(
            &mut agent,
            &realm,
            "var log = [], ez = 'ez', ep = 'ep', eq = 'eq', rx = 'rx';\n\
             var x = { [Symbol.asyncDispose]() { log.push('x'); return rx; } };\n\
             var y = { [Symbol.dispose]() { log.push('y'); } };\n\
             var z = { [Symbol.asyncDispose]() { log.push('z'); return Promise.reject(ez); } };\n\
             var p = { [Symbol.asyncDispose]() { log.push('p'); } };\n\
             var q = { [Symbol.asyncDispose]() { log.push('q'); } };\n\
             var s = { [Symbol.dispose]() { log.push('s'); } };",
        );
        let global = enter_realm(&mut agent, &realm);
        let mut list: ResourceList = ChargedVec::new();
        for name in ["x", "y"] {
            let value = read(&mut agent, global, name);
            agent
                .add_disposable_resource(&mut list, value, DisposeHint::Async, None)
                .unwrap();
        }
        agent
            .add_disposable_resource(&mut list, Value::Undefined, DisposeHint::Async, None)
            .unwrap();
        let z = read(&mut agent, global, "z");
        agent
            .add_disposable_resource(&mut list, z, DisposeHint::Async, None)
            .unwrap();
        assert_eq!(list.len(), 4);
        let mut progress = agent.dispose_async_begin(list, Ok(Value::Undefined));
        keep_progress(&mut agent, &progress);
        let ez = read(&mut agent, global, "ez");
        let rx = read(&mut agent, global, "rx");
        // z: its method answers a rejected promise, which the caller awaits.
        let Ok(DisposalStep::Await(Value::Object(_))) = agent.dispose_async_next(&mut progress)
        else {
            panic!("z");
        };
        assert_eq!(agent.dispose_async_resume(&mut progress, Err(ez)), Ok(()));
        keep_progress(&mut agent, &progress);
        // The resource of undefined has no method, y is a sync method turned async: a promise.
        let Ok(DisposalStep::Await(Value::Object(_))) = agent.dispose_async_next(&mut progress)
        else {
            panic!("y");
        };
        assert_eq!(
            agent.dispose_async_resume(&mut progress, Ok(Value::Undefined)),
            Ok(())
        );
        let Ok(DisposalStep::Await(answer)) = agent.dispose_async_next(&mut progress) else {
            panic!("x");
        };
        assert_eq!(answer, rx);
        assert_eq!(agent.dispose_async_resume(&mut progress, Ok(rx)), Ok(()));
        match agent.dispose_async_next(&mut progress) {
            Ok(DisposalStep::Done(Err(Abrupt::Throw(thrown)))) => assert_eq!(thrown, ez),
            _ => panic!("done"),
        }
        assert_eq!(text_of(&mut agent, &realm, "log.join();"), "z,y,x");

        // Two rejections chain: q's is pending when p's arrives.
        run(&mut agent, &realm, "log.length = 0;");
        let global = enter_realm(&mut agent, &realm);
        let mut list: ResourceList = ChargedVec::new();
        for name in ["p", "q"] {
            let value = read(&mut agent, global, name);
            agent
                .add_disposable_resource(&mut list, value, DisposeHint::Async, None)
                .unwrap();
        }
        let mut progress = agent.dispose_async_begin(list, Ok(Value::Undefined));
        let (ep, eq) = (
            read(&mut agent, global, "ep"),
            read(&mut agent, global, "eq"),
        );
        keep_progress(&mut agent, &progress);
        assert!(matches!(
            agent.dispose_async_next(&mut progress),
            Ok(DisposalStep::Await(_))
        ));
        assert_eq!(agent.dispose_async_resume(&mut progress, Err(eq)), Ok(()));
        keep_progress(&mut agent, &progress);
        assert!(matches!(
            agent.dispose_async_next(&mut progress),
            Ok(DisposalStep::Await(_))
        ));
        assert_eq!(agent.dispose_async_resume(&mut progress, Err(ep)), Ok(()));
        keep_progress(&mut agent, &progress);
        let Ok(DisposalStep::Done(Err(Abrupt::Throw(error)))) =
            agent.dispose_async_next(&mut progress)
        else {
            panic!("chain");
        };
        publish(&mut agent, global, "result", error);
        assert_eq!(
            text_of(
                &mut agent,
                &realm,
                "[log.join(), result instanceof SuppressedError, result.error === ep,\n\
                  result.suppressed === eq].join('|');"
            ),
            "q,p|true|true|true"
        );

        // Only resources with no method: one Await(undefined), then the completion.
        let mut list: ResourceList = ChargedVec::new();
        for _ in 0..3 {
            agent
                .add_disposable_resource(&mut list, Value::Null, DisposeHint::Async, None)
                .unwrap();
        }
        let mut progress = agent.dispose_async_begin(list, Ok(Value::Number(3.0)));
        // Each round charges a step before it, though no method runs: three resources and the
        // closing round are four.
        let steps = agent.steps;
        assert!(matches!(
            agent.dispose_async_next(&mut progress),
            Ok(DisposalStep::Await(Value::Undefined))
        ));
        assert_eq!(agent.steps - steps, 4);
        assert_eq!(
            agent.dispose_async_resume(&mut progress, Ok(Value::Undefined)),
            Ok(())
        );
        assert!(matches!(
            agent.dispose_async_next(&mut progress),
            Ok(DisposalStep::Done(Ok(Value::Number(3.0))))
        ));

        // A sync resource after a resource with no method: the Await(undefined) comes before its
        // method runs.
        run(&mut agent, &realm, "log.length = 0;");
        let global = enter_realm(&mut agent, &realm);
        let mut list: ResourceList = ChargedVec::new();
        let sync = read(&mut agent, global, "s");
        agent
            .add_disposable_resource(&mut list, sync, DisposeHint::Sync, None)
            .unwrap();
        agent
            .add_disposable_resource(&mut list, Value::Null, DisposeHint::Async, None)
            .unwrap();
        let mut progress = agent.dispose_async_begin(list, Ok(Value::Undefined));
        assert!(matches!(
            agent.dispose_async_next(&mut progress),
            Ok(DisposalStep::Await(Value::Undefined))
        ));
        assert_eq!(text_of(&mut agent, &realm, "log.length + '';"), "0");
        let _ = enter_realm(&mut agent, &realm);
        assert_eq!(
            agent.dispose_async_resume(&mut progress, Ok(Value::Undefined)),
            Ok(())
        );
        assert!(matches!(
            agent.dispose_async_next(&mut progress),
            Ok(DisposalStep::Done(Ok(Value::Undefined)))
        ));
        assert_eq!(text_of(&mut agent, &realm, "log.join();"), "s");
    }

    /// `dispose_resources_sync` over `[second, first]` where `first` loops for ever and `second`
    /// bumps a counter: the termination it answers, with the counter read in the next entry. With
    /// `interrupt` a thread interrupts the loop after a pause; otherwise `limits` end it.
    fn dispose_with_endless_first(limits: Limits, interrupt: bool) -> (Abrupt, String) {
        let (mut agent, realm) = agent_with_realm_and(limits);
        run(
            &mut agent,
            &realm,
            "var counter = 0;\n\
             var second = { [Symbol.dispose]() { counter++; } };\n\
             var first = { [Symbol.dispose]() { for (;;) {} } };",
        );
        let global = enter_realm(&mut agent, &realm);
        let mut list: ResourceList = ChargedVec::new();
        for name in ["second", "first"] {
            let value = read(&mut agent, global, name);
            agent
                .add_disposable_resource(&mut list, value, DisposeHint::Sync, None)
                .unwrap();
        }
        let handle = agent.interrupt_handle();
        let interrupter = interrupt.then(|| {
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(30));
                handle.interrupt();
            })
        });
        let result = agent.dispose_resources_sync(&list, Ok(Value::Undefined));
        if let Some(interrupter) = interrupter {
            interrupter.join().unwrap();
        }
        assert_eq!(agent.state(), AgentState::Alive);
        let Err(abrupt) = result else {
            panic!("{result:?}");
        };
        (abrupt, text_of(&mut agent, &realm, "counter + '';"))
    }

    /// A termination in a dispose method ends the disposal at once and calls no further method
    /// (`docs/design/engine.md`, "A termination closes nothing"): with `steps_per_entry` small
    /// enough for the endless loop of the first method to exhaust it, `dispose_resources_sync`
    /// answers `Terminated(StepBudget)`; with the loop interrupted from another thread (an
    /// interrupt ends only the step it meets, so a later method could run) it answers
    /// `Terminated(Interrupted)`. Either way the counter the second method would bump reads 0 in
    /// the next entry, and the agent stays alive.
    #[test]
    fn a_termination_in_a_dispose_method_runs_no_further_method() {
        let mut small = limits();
        small.steps_per_entry = if cfg!(feature = "collect-every-safe-point") {
            1_000
        } else {
            20_000
        };
        let (abrupt, counter) = dispose_with_endless_first(small, false);
        assert_eq!(abrupt, Abrupt::Terminated(Termination::StepBudget));
        assert_eq!(counter, "0");
        let mut endless = limits();
        endless.steps_per_entry = u64::MAX;
        let (abrupt, counter) = dispose_with_endless_first(endless, true);
        assert_eq!(abrupt, Abrupt::Terminated(Termination::Interrupted));
        assert_eq!(counter, "0");
    }
}
