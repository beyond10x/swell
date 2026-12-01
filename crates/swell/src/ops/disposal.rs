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

/// How [`Agent::dispose_async_next_in`] reaches the progress of its owner: the progress `owner`
/// holds, or `None` when it holds none.
pub(crate) type ProgressAccess<H> =
    for<'a> fn(&'a mut Agent<H>, ObjectRef) -> Option<&'a mut DisposalProgress>;

/// How [`Agent::dispose_async_next_in_frame`] reaches the progress a frame holds: the progress of
/// the entry at `entry` of the operand stack of the frame at `frame` of the agent's frames (the
/// frame of the activation that runs the disposal, which a method it calls leaves below its own),
/// or `None` when that entry holds none.
pub(crate) type FrameProgressAccess<H> =
    for<'a> fn(&'a mut Agent<H>, usize, usize) -> Option<&'a mut DisposalProgress>;

/// The values a call of [`Agent::dispose_async_next_in`] keeps at once: the error a method threw,
/// and the three the SuppressedError holds while it is made, one more for the room's margin.
const OWNED_ROOM: usize = 5;

/// Where a round finds the progress it works on.
enum Place<'p, H: Host> {
    /// A progress the caller lends for the call; the call keeps its values.
    Local(&'p mut DisposalProgress),
    /// A progress an owner holds where the collector traces it.
    Owner(ObjectRef, ProgressAccess<H>),
    /// A progress a frame's operand stack holds, at frame index and stack index, where the
    /// collector traces it.
    Frame(usize, usize, FrameProgressAccess<H>),
}

impl<H: Host> Place<'_, H> {
    /// The progress, borrowed from the place or from `agent`; `None` when an owner holds none.
    fn get<'a>(&'a mut self, agent: &'a mut Agent<H>) -> Option<&'a mut DisposalProgress> {
        match self {
            Place::Local(progress) => Some(&mut **progress),
            Place::Owner(owner, access) => access(agent, *owner),
            Place::Frame(frame, entry, access) => access(agent, *frame, *entry),
        }
    }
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
    /// at once: one handed in as `completion` is answered with no method called, one out of a
    /// method calls no further method. Everything the list and the completion hold is kept until
    /// it returns; a round charges a step before it, and each call charges one more.
    pub(crate) fn dispose_resources_sync(
        &mut self,
        list: &ResourceList,
        completion: Completion<Value>,
    ) -> Completion<Value> {
        if let Err(terminated @ Abrupt::Terminated(_)) = completion {
            return Err(terminated);
        }
        // The most kept at once is in the last round, when it throws over a pending throw: three
        // values of each of the `n` resources, the completion's value, the error and the new
        // pending error of each of the `n - 1` rounds before it, the error of that round, and
        // the three the SuppressedError holds while it is made: 3n + 1 + 2(n - 1) + 1 + 3 = 5n + 3.
        let room = list.len().saturating_mul(5).saturating_add(3);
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
    /// [`Agent::dispose_async_resume`], then calls this again. A round charges a step before it,
    /// and each call charges one more. A termination out of a method is the answer and no further
    /// method is called; a termination handed to [`Agent::dispose_async_begin`] as the completion
    /// is the answer of the first call, with no method called.
    ///
    /// What it holds itself: during a call, every value of the list and of the pending
    /// completion and each error it makes are kept, in a room reserved and charged before the
    /// first method runs; the caller needs to hold nothing across a call but the answer it gets.
    /// What the owner must hold: while the disposal waits (from an answer of `Await` until the
    /// next call), `progress` itself, by [`DisposalProgress::trace`], and the value to await.
    ///
    /// The keeps of a call are the list's and the completion's, `3n + 1` values, made once per
    /// call: a disposal of `n` resources that awaits each one makes `n` calls and `O(n^2)` keeps
    /// and steps of CPU. An owner that holds the progress where the collector traces it during
    /// the call uses [`Agent::dispose_async_next_in`] or [`Agent::dispose_async_next_in_frame`]
    /// instead, whose calls keep only what they make.
    pub(crate) fn dispose_async_next(
        &mut self,
        progress: &mut DisposalProgress,
    ) -> Completion<DisposalStep> {
        if progress.waiting != Waiting::No {
            return Err(self.fault());
        }
        if let Err(terminated @ Abrupt::Terminated(_)) = progress.output {
            return Err(terminated);
        }
        // The same count as `dispose_resources_sync`: 3n + 1 + 2(n - 1) + 1 + 3 = 5n + 3.
        let room = progress.list.len().saturating_mul(5).saturating_add(3);
        self.with_kept_room(|agent, kept| {
            agent.reserve_kept(kept, room)?;
            progress.for_each_value(|value| {
                agent.keep(value);
            });
            agent.dispose_async_rounds(Place::Local(progress))
        })
    }

    /// The next round of an async DisposeResources like [`Agent::dispose_async_next`], for an
    /// owner that holds the progress where the collector traces it (its list, its pending
    /// completion) for the whole call: `access` answers the progress of `owner`, and is called
    /// again each time the round needs it, since no reference to it can be held across a method.
    /// The call keeps nothing of the progress: only the error a method threw, until it is
    /// chained into the pending completion, and the values of the SuppressedError being made, in
    /// a room of [`OWNED_ROOM`] values reserved and charged before the first method runs. The
    /// work of a call is the rounds it runs, so that of a disposal is linear in its list.
    pub(crate) fn dispose_async_next_in(
        &mut self,
        owner: ObjectRef,
        access: ProgressAccess<H>,
    ) -> Completion<DisposalStep> {
        self.dispose_async_next_placed(Place::Owner(owner, access))
    }

    /// The next round of an async DisposeResources like [`Agent::dispose_async_next_in`], for the
    /// progress that lies in the operand stack of a frame: the entry `entry` of the stack of the
    /// frame at index `frame`, whose trace holds the progress for the whole call. The entry and
    /// the frame stay where they are while a method runs (the method's frames lie above), and
    /// `access` is called again each time the round needs the progress.
    pub(crate) fn dispose_async_next_in_frame(
        &mut self,
        frame: usize,
        entry: usize,
        access: FrameProgressAccess<H>,
    ) -> Completion<DisposalStep> {
        self.dispose_async_next_placed(Place::Frame(frame, entry, access))
    }

    /// The call of [`Agent::dispose_async_next_in`] and [`Agent::dispose_async_next_in_frame`]
    /// over the progress `place` holds where the collector traces it.
    fn dispose_async_next_placed(&mut self, mut place: Place<'_, H>) -> Completion<DisposalStep> {
        let Some((waiting, output)) = place.get(self).map(|p| (p.waiting, p.output)) else {
            return Err(self.fault());
        };
        if waiting != Waiting::No {
            return Err(self.fault());
        }
        if let Err(terminated @ Abrupt::Terminated(_)) = output {
            return Err(terminated);
        }
        self.with_kept_room(|agent, kept| {
            agent.reserve_kept(kept, OWNED_ROOM)?;
            agent.dispose_async_rounds(place)
        })
    }

    /// The rounds of [`Agent::dispose_async_next`], with the values of `place` held.
    fn dispose_async_rounds(&mut self, mut place: Place<'_, H>) -> Completion<DisposalStep> {
        let owned = !matches!(place, Place::Local(_));
        loop {
            self.charge_steps(1)?;
            // What the round reads of the progress, and the change it makes before it calls.
            let Some(progress) = place.get(self) else {
                return Err(self.fault());
            };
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
            let mark = self.kept.len();
            match self.call_resource_method(&resource) {
                Ok(result) => {
                    // 1. If result is a normal completion and kind is async-dispose, then
                    // Set result to Completion(Await(result.[[Value]])), and hasAwaited to true.
                    if resource.hint == DisposeHint::Async {
                        let Some(progress) = place.get(self) else {
                            return Err(self.fault());
                        };
                        progress.has_awaited = true;
                        progress.waiting = Waiting::Method;
                        return Ok(DisposalStep::Await(result));
                    }
                }
                Err(Abrupt::Throw(error)) => {
                    self.keep(error);
                    let Some(progress) = place.get(self) else {
                        return Err(self.fault());
                    };
                    let pending = match progress.output {
                        Err(Abrupt::Throw(pending)) => Some(pending),
                        _ => None,
                    };
                    let thrown = self.chain_disposal_error(error, pending)?;
                    let Some(progress) = place.get(self) else {
                        return Err(self.fault());
                    };
                    progress.output = Err(Abrupt::Throw(thrown));
                    if owned {
                        // The error is in the pending completion or under the SuppressedError
                        // now, which the owner traces; the room goes back for the next round.
                        self.release(mark);
                    } else {
                        self.keep(thrown);
                    }
                }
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
            (Waiting::Method, Err(reason)) => {
                // The reason, the pending error and the three the SuppressedError holds while it
                // is made. The caller lends `progress` out of the place its owner traces, so
                // nothing traces it during this call: only the pending error is kept here, and
                // the rest of the list is not. Invariant: no script runs and no safe point lies
                // between the caller taking `progress` out and putting it back (a safe point is
                // an instruction dispatch or a builtin's call, and making the SuppressedError is
                // neither). The day a safe point
                // moves into this call, the values of the list are kept here too.
                self.with_kept_room(|agent, kept| {
                    agent.reserve_kept(kept, 5)?;
                    agent.keep(reason);
                    if let Err(Abrupt::Throw(pending)) = progress.output {
                        agent.keep(pending);
                    }
                    agent.chain_pending(progress, reason)
                })
            }
            _ => Ok(()),
        }
    }

    /// Make `error`, thrown by a method, the pending error of `progress`: a SuppressedError over
    /// the one pending, else `error` itself. The caller keeps `error` and the values of
    /// `progress`; room for the three keeps of a SuppressedError being made is its to reserve.
    fn chain_pending(&mut self, progress: &mut DisposalProgress, error: Value) -> Completion<()> {
        let pending = match progress.output {
            Err(Abrupt::Throw(pending)) => Some(pending),
            _ => None,
        };
        let thrown = self.chain_disposal_error(error, pending)?;
        progress.output = Err(Abrupt::Throw(thrown));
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
    use crate::host::{Cx, HostCall};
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

    /// A host function that sets the interrupt flag of its agent: the form of
    /// `crates/swell/tests/interrupt.rs` (HOST-96, `interrupt_now`), which sets the flag from
    /// inside the run, with no second thread and no wait.
    fn interrupt_now(cx: &mut Cx<'_, NoHooks>, _call: HostCall<'_>) -> Completion<Value> {
        cx.agent.interrupt_handle().interrupt();
        Ok(Value::Undefined)
    }

    /// Make the global `name` of `realm` the host function [`interrupt_now`].
    fn publish_interrupt_now(
        agent: &mut Agent<NoHooks>,
        realm: &Realm,
        global: ObjectRef,
        name: &str,
    ) {
        let handle = agent.heap.roots.get_realm(&realm.0).unwrap();
        let function = agent
            .create_host_function(handle, "interruptNow", 0, interrupt_now, false, None)
            .unwrap();
        publish(agent, global, name, Value::Object(function));
    }

    /// `dispose_resources_sync` over `[second, first]` where `first` loops for ever and `second`
    /// bumps a counter: the termination it answers, with the counter of `second` and the count
    /// of starts of `first` read in the next entry. `first` calls the global `kick` before its
    /// loop; with `interrupt` that is the host function [`interrupt_now`] (so the interrupt is
    /// set inside the first method, after it started), else a function that does nothing and
    /// `limits` end the loop.
    fn dispose_with_endless_first(limits: Limits, interrupt: bool) -> (Abrupt, String, String) {
        let (mut agent, realm) = agent_with_realm_and(limits);
        run(
            &mut agent,
            &realm,
            "var counter = 0, started = 0;\n\
             var kick = function () {};\n\
             var second = { [Symbol.dispose]() { counter++; } };\n\
             var first = { [Symbol.dispose]() { started++; kick(); for (;;) {} } };",
        );
        let global = enter_realm(&mut agent, &realm);
        if interrupt {
            publish_interrupt_now(&mut agent, &realm, global, "kick");
        }
        let mut list: ResourceList = ChargedVec::new();
        for name in ["second", "first"] {
            let value = read(&mut agent, global, name);
            agent
                .add_disposable_resource(&mut list, value, DisposeHint::Sync, None)
                .unwrap();
        }
        let result = agent.dispose_resources_sync(&list, Ok(Value::Undefined));
        assert_eq!(agent.state(), AgentState::Alive);
        let Err(abrupt) = result else {
            panic!("{result:?}");
        };
        let counter = text_of(&mut agent, &realm, "counter + '';");
        let started = text_of(&mut agent, &realm, "started + '';");
        (abrupt, counter, started)
    }

    /// A termination in a dispose method ends the disposal at once and calls no further method
    /// (`docs/design/engine.md`, "A termination closes nothing"): with `steps_per_entry` small
    /// enough for the endless loop of the first method to exhaust it, `dispose_resources_sync`
    /// answers `Terminated(StepBudget)`; with the interrupt set by a host function that the first
    /// method calls before its loop (an interrupt ends only the step it meets, so a later method
    /// could run, and the step budget cannot tell a return at once from a go-on) it answers
    /// `Terminated(Interrupted)`. Either way the first method started once, the counter the
    /// second method would bump reads 0 in the next entry, and the agent stays alive.
    #[test]
    fn a_termination_in_a_dispose_method_runs_no_further_method() {
        let mut small = limits();
        small.steps_per_entry = if cfg!(feature = "collect-every-safe-point") {
            1_000
        } else {
            20_000
        };
        let (abrupt, counter, started) = dispose_with_endless_first(small, false);
        assert_eq!(abrupt, Abrupt::Terminated(Termination::StepBudget));
        assert_eq!((counter.as_str(), started.as_str()), ("0", "1"));
        let (abrupt, counter, started) = dispose_with_endless_first(limits(), true);
        assert_eq!(abrupt, Abrupt::Terminated(Termination::Interrupted));
        assert_eq!((counter.as_str(), started.as_str()), ("0", "1"));
    }

    /// Further cases of the disposal core.
    mod cases {
        use super::*;
        use crate::host::hooks::test_host::{new_realm, room_of};
        use crate::host::{Cx, HostCall};
        use crate::object::ObjectKind;
        use crate::object::promise::PromiseState;
        use crate::ops::disposal::{DisposableResource, ResourceMethod};
        use alloc::format;
        use alloc::string::ToString;
        use alloc::vec::Vec;
        use core::cell::RefCell;
        use std::thread_local;

        const PRELUDE: &str = "var log = [], res;\n\
            function mk(name, thrown, doThrow) { return { [Symbol.dispose]() { log.push(name); if (doThrow) throw thrown; } }; }\n\
            var undef = undefined, old = 'old', q = mk('q', 0, false);\n\
            var t1 = mk('t1', 'n1', true), t2 = mk('t2', 'n2', true), t3 = mk('t3', 'n3', true);\n\
            var tp = mk('tp', 5, true), tu = mk('tu', undefined, true);\n\
            var fr = Object.freeze({ k: 1 }), tf = mk('tf', fr, true);\n\
            var se = new SuppressedError('E', 'S'), ts = mk('ts', se, true);\n\
            function render(v) {\n\
              if (v instanceof SuppressedError) return 'S(' + render(v.error) + ',' + render(v.suppressed) + ')';\n\
              if (v !== null && typeof v === 'object' && 'tag' in v) return '{' + v.tag + '}';\n\
              return String(v);\n\
            }";

        /// The outcome of `dispose_resources_sync` over the global `names` (sync resources, in
        /// that order) with the pending throw `pending` (the name of a global) or a normal
        /// completion with the value 7: the kind of the completion, the log of the methods, and
        /// the value rendered.
        fn sync_outcome(
            agent: &mut Agent<NoHooks>,
            realm: &Realm,
            names: &[&str],
            pending: Option<&str>,
        ) -> String {
            run(agent, realm, "log.length = 0;");
            let global = enter_realm(agent, realm);
            let mut list: ResourceList = ChargedVec::new();
            for name in names {
                let value = read(agent, global, name);
                agent
                    .add_disposable_resource(&mut list, value, DisposeHint::Sync, None)
                    .unwrap();
            }
            let completion = match pending {
                Some(name) => Err(Abrupt::Throw(read(agent, global, name))),
                None => Ok(Value::Number(7.0)),
            };
            let result = agent.dispose_resources_sync(&list, completion);
            let (tag, value) = match result {
                Ok(value) => ("ok", value),
                Err(Abrupt::Throw(value)) => ("throw", value),
                Err(other) => return format!("{other:?}"),
            };
            publish(agent, global, "res", value);
            format!(
                "{tag}:{}",
                text_of(agent, realm, "log.join() + '|' + render(res);")
            )
        }

        /// The completion handed in: a throw is wrapped by each throwing method (the third wraps
        /// the second), a normal completion with a value is answered unchanged when nothing
        /// throws, the first throw of a method replaces a normal completion, and the thrown
        /// value may be a primitive, undefined, a frozen object or a SuppressedError.
        #[test]
        fn dispose_sync_chains_and_answers_the_completion() {
            let (mut agent, realm) = agent_with_realm();
            run(&mut agent, &realm, PRELUDE);
            let cases: [(&[&str], Option<&str>, &str); 8] = [
                (
                    &["q", "t1", "t2", "t3"],
                    Some("old"),
                    "throw:t3,t2,t1,q|S(n1,S(n2,S(n3,old)))",
                ),
                (&["q"], None, "ok:q|7"),
                (&[], None, "ok:|7"),
                (&["t1", "t2"], None, "throw:t2,t1|S(n1,n2)"),
                (&["tu"], Some("undef"), "throw:tu|S(undefined,undefined)"),
                (&["t1"], Some("undef"), "throw:t1|S(n1,undefined)"),
                (
                    &["tp", "tf", "ts"],
                    None,
                    "throw:ts,tf,tp|S(5,S([object Object],S(E,S)))",
                ),
                (&["tf"], Some("old"), "throw:tf|S([object Object],old)"),
            ];
            for (names, pending, expected) in cases {
                assert_eq!(
                    sync_outcome(&mut agent, &realm, names, pending),
                    expected,
                    "{names:?} {pending:?}"
                );
            }
            // The error the engine makes: own keys `error` and `suppressed`, in that order, no
            // `message`, both writable, not enumerable, configurable; the prototype's message.
            sync_outcome(&mut agent, &realm, &["t1", "t2"], Some("old"));
            assert_eq!(
                text_of(
                    &mut agent,
                    &realm,
                    "[Reflect.ownKeys(res).join('+'),\n\
                     ['error', 'suppressed'].map(function (k) {\n\
                       var d = Object.getOwnPropertyDescriptor(res, k);\n\
                       return [d.writable, d.enumerable, d.configurable].join();\n\
                     }).join('/'),\n\
                     Object.getPrototypeOf(res) === SuppressedError.prototype,\n\
                     res.hasOwnProperty('message'), res.message === '',\n\
                     Object.prototype.toString.call(res)].join('|');"
                ),
                "error+suppressed|true,false,true/true,false,true|true|false|true|[object Error]"
            );
        }

        /// A termination handed in as the completion: "a termination closes nothing"
        /// (`docs/design/engine.md`), so no method of the list may run and the termination is
        /// answered.
        #[test]
        fn dispose_sync_with_a_termination_handed_in_calls_no_method() {
            let (mut agent, realm) = agent_with_realm();
            run(&mut agent, &realm, PRELUDE);
            let global = enter_realm(&mut agent, &realm);
            let mut list: ResourceList = ChargedVec::new();
            for name in ["q", "t1"] {
                let value = read(&mut agent, global, name);
                agent
                    .add_disposable_resource(&mut list, value, DisposeHint::Sync, None)
                    .unwrap();
            }
            let handed = Abrupt::Terminated(Termination::StepBudget);
            let result = agent.dispose_resources_sync(&list, Err(handed));
            let calls = text_of(&mut agent, &realm, "log.join();");
            assert_eq!((result, calls), (Err(handed), String::new()));
        }

        /// A termination handed to the start of an async disposal as the completion: the first
        /// call answers it and no method of the list is called, an await of undefined included.
        #[test]
        fn dispose_async_with_a_termination_handed_in_calls_no_method() {
            let (mut agent, realm) = agent_with_realm();
            run(&mut agent, &realm, PRELUDE);
            let global = enter_realm(&mut agent, &realm);
            let mut list: ResourceList = ChargedVec::new();
            for name in ["q", "t1"] {
                let value = read(&mut agent, global, name);
                agent
                    .add_disposable_resource(&mut list, value, DisposeHint::Sync, None)
                    .unwrap();
            }
            agent
                .add_disposable_resource(&mut list, Value::Null, DisposeHint::Async, None)
                .unwrap();
            let handed = Abrupt::Terminated(Termination::StepBudget);
            let mut progress = agent.dispose_async_begin(list, Err(handed));
            let steps = agent.steps;
            let answered = agent.dispose_async_next(&mut progress);
            assert!(matches!(answered, Err(answer) if answer == handed));
            assert_eq!(agent.steps, steps);
            assert_eq!(text_of(&mut agent, &realm, "log.join();"), "");
        }

        /// The realm of the SuppressedError a disposal makes is the current one (the entry's,
        /// with no function running), not the realm of the functions in the list.
        #[test]
        fn the_suppressed_error_of_a_disposal_is_of_the_current_realm() {
            let (mut agent, realm_a) = agent_with_realm();
            let realm_b = new_realm(&mut agent);
            run(
                &mut agent,
                &realm_b,
                "var objB = { [Symbol.dispose]() { throw 'x'; } };",
            );
            run(&mut agent, &realm_a, "var old = 'old', res;");
            run(&mut agent, &realm_b, "var res;");
            let global_b = enter_realm(&mut agent, &realm_b);
            let object = read(&mut agent, global_b, "objB");
            let global_a = enter_realm(&mut agent, &realm_a);
            let old = read(&mut agent, global_a, "old");
            let mut list: ResourceList = ChargedVec::new();
            agent
                .add_disposable_resource(&mut list, object, DisposeHint::Sync, None)
                .unwrap();
            let result = agent.dispose_resources_sync(&list, Err(Abrupt::Throw(old)));
            let Err(Abrupt::Throw(error)) = result else {
                panic!("{result:?}");
            };
            publish(&mut agent, global_a, "res", error);
            let global_b = enter_realm(&mut agent, &realm_b);
            publish(&mut agent, global_b, "res", error);
            let source = "(Object.getPrototypeOf(res) === SuppressedError.prototype) + '';";
            assert_eq!(text_of(&mut agent, &realm_a, source), "true");
            assert_eq!(text_of(&mut agent, &realm_b, source), "false");
        }

        #[derive(Clone, Copy, PartialEq, Debug)]
        enum Kind {
            Av,
            Ar,
            At,
            An,
            Sm,
            St,
        }

        const KINDS: [Kind; 6] = [Kind::Av, Kind::Ar, Kind::At, Kind::An, Kind::Sm, Kind::St];

        const ASYNC_PRELUDE: &str = "var log = [], res, c0 = 'c0', rs0 = 'r0', rs1 = 'r1', rs2 = 'r2';\n\
            var rej0 = Promise.reject('r0'), rej1 = Promise.reject('r1'), rej2 = Promise.reject('r2');\n\
            function mk(kind, p) {\n\
              switch (kind) {\n\
                case 'Av': return { [Symbol.asyncDispose]() { log.push(p); return p; } };\n\
                case 'Ar': return { [Symbol.asyncDispose]() { log.push(p); return [rej0, rej1, rej2][p]; } };\n\
                case 'At': return { [Symbol.asyncDispose]() { log.push(p); throw 't' + p; } };\n\
                case 'Sm': return { [Symbol.dispose]() { log.push(p); } };\n\
                case 'St': return { [Symbol.dispose]() { log.push(p); throw 't' + p; } };\n\
              }\n\
            }\n\
            ['Av', 'Ar', 'At', 'Sm', 'St'].forEach(function (kind) {\n\
              [0, 1, 2].forEach(function (p) { globalThis['o' + kind + p] = mk(kind, p); });\n\
            });\n\
            function render(v) {\n\
              if (v instanceof SuppressedError) return 'S(' + render(v.error) + ',' + render(v.suppressed) + ')';\n\
              return String(v);\n\
            }";

        /// The model of the clause (`#sec-disposeresources`), written from its steps: the events
        /// of the driver for a list of three resources (index 0 first added, disposed last).
        fn model(kinds: [Kind; 3], initial: Option<&str>) -> Vec<String> {
            let (mut needs_await, mut has_awaited) = (false, false);
            let mut output: Option<String> = initial.map(ToString::to_string);
            let mut calls = 0;
            let mut events = Vec::new();
            for p in (0..3).rev() {
                let kind = kinds[p];
                let sync = matches!(kind, Kind::Sm | Kind::St);
                if sync && needs_await && !has_awaited {
                    events.push(format!("aw-u|calls={calls}"));
                    needs_await = false;
                }
                if kind == Kind::An {
                    needs_await = true;
                    continue;
                }
                calls += 1;
                let mut thrown: Option<String> = None;
                match kind {
                    Kind::Av => {
                        events.push(format!("aw-v{p}|calls={calls}"));
                        has_awaited = true;
                    }
                    Kind::Ar => {
                        events.push(format!("aw-r{p}|calls={calls}"));
                        has_awaited = true;
                        thrown = Some(format!("r{p}"));
                    }
                    Kind::At | Kind::St => thrown = Some(format!("t{p}")),
                    Kind::Sm | Kind::An => {}
                }
                if let Some(thrown) = thrown {
                    output = Some(match output {
                        Some(old) => format!("S({thrown},{old})"),
                        None => thrown,
                    });
                }
            }
            if needs_await && !has_awaited {
                events.push(format!("aw-u|calls={calls}"));
            }
            let outcome = match output {
                Some(error) => format!("throw:{error}"),
                None => "ok".to_string(),
            };
            events.push(format!("done|calls={calls}|{outcome}"));
            events
        }

        fn log_length(agent: &mut Agent<NoHooks>, log: ObjectRef) -> usize {
            let key = agent.name_key("length").unwrap();
            match agent.get(log, key).unwrap() {
                Value::Number(length) => length as usize,
                other => panic!("{other:?}"),
            }
        }

        /// The events of the async disposal of three resources of `kinds`, the awaits settled
        /// as the model expects: a rejected promise rejects, anything else fulfils.
        fn drive(
            agent: &mut Agent<NoHooks>,
            realm: &Realm,
            kinds: [Kind; 3],
            initial: Option<&str>,
        ) -> Vec<String> {
            let global = enter_realm(agent, realm);
            let Value::Object(log) = read(agent, global, "log") else {
                panic!("log");
            };
            let base = log_length(agent, log);
            let rejected = [
                read(agent, global, "rej0"),
                read(agent, global, "rej1"),
                read(agent, global, "rej2"),
            ];
            let reasons = [
                read(agent, global, "rs0"),
                read(agent, global, "rs1"),
                read(agent, global, "rs2"),
            ];
            let mut list: ResourceList = ChargedVec::new();
            for (p, kind) in kinds.iter().enumerate() {
                let (name, hint) = match kind {
                    Kind::An => ("", DisposeHint::Async),
                    Kind::Av => ("oAv", DisposeHint::Async),
                    Kind::Ar => ("oAr", DisposeHint::Async),
                    Kind::At => ("oAt", DisposeHint::Async),
                    Kind::Sm => ("oSm", DisposeHint::Sync),
                    Kind::St => ("oSt", DisposeHint::Sync),
                };
                let value = if *kind == Kind::An {
                    Value::Null
                } else {
                    read(agent, global, &format!("{name}{p}"))
                };
                agent
                    .add_disposable_resource(&mut list, value, hint, None)
                    .unwrap();
            }
            let completion = match initial {
                Some(name) => Err(Abrupt::Throw(read(agent, global, name))),
                None => Ok(Value::Number(9.0)),
            };
            let mark = agent.kept.len();
            let mut progress = agent.dispose_async_begin(list, completion);
            let mut events = Vec::new();
            loop {
                keep_progress(agent, &progress);
                let step = agent.dispose_async_next(&mut progress).unwrap();
                let calls = log_length(agent, log) - base;
                match step {
                    DisposalStep::Await(Value::Undefined) => {
                        events.push(format!("aw-u|calls={calls}"));
                        agent
                            .dispose_async_resume(&mut progress, Ok(Value::Undefined))
                            .unwrap();
                    }
                    DisposalStep::Await(Value::Number(n)) => {
                        events.push(format!("aw-v{n}|calls={calls}"));
                        agent
                            .dispose_async_resume(&mut progress, Ok(Value::Number(n)))
                            .unwrap();
                    }
                    DisposalStep::Await(Value::Object(object)) => {
                        let which = rejected
                            .iter()
                            .position(|promise| *promise == Value::Object(object))
                            .expect("a promise of the prelude");
                        events.push(format!("aw-r{which}|calls={calls}"));
                        agent
                            .dispose_async_resume(&mut progress, Err(reasons[which]))
                            .unwrap();
                    }
                    DisposalStep::Await(other) => panic!("{other:?}"),
                    DisposalStep::Done(done) => {
                        let outcome = match done {
                            Ok(_) => "ok".to_string(),
                            Err(Abrupt::Throw(error)) => {
                                publish(agent, global, "res", error);
                                format!("throw:{}", text_of(agent, realm, "render(res);"))
                            }
                            Err(other) => panic!("{other:?}"),
                        };
                        events.push(format!("done|calls={calls}|{outcome}"));
                        break;
                    }
                }
                let _ = enter_realm(agent, realm);
            }
            agent.release(mark);
            events
        }

        /// The table of `needsAwait` and `hasAwaited` over all 216 lists of three resources
        /// drawn from six kinds, with a normal completion and with a pending throw: the
        /// sequence of steps, the calls made at each, and the final completion equal the model. With
        /// a collection at every safe point every 17th of the 432 runs is made (25), which is what
        /// fits the time of a test in that mode.
        #[test]
        fn async_disposal_matches_the_clause_over_all_lists_of_three() {
            let (mut agent, realm) = agent_with_realm();
            run(&mut agent, &realm, ASYNC_PRELUDE);
            let mut wrong = Vec::new();
            let mut lists = 0;
            let mut seen = 0;
            for a in KINDS {
                for b in KINDS {
                    for c in KINDS {
                        for initial in [None, Some("c0")] {
                            seen += 1;
                            if cfg!(feature = "collect-every-safe-point") && seen % 17 != 0 {
                                continue;
                            }
                            let kinds = [a, b, c];
                            let actual = drive(&mut agent, &realm, kinds, initial);
                            let expected = model(kinds, initial);
                            lists += 1;
                            if actual != expected {
                                wrong.push(format!(
                                    "{kinds:?} {initial:?}: {actual:?} != {expected:?}"
                                ));
                            }
                        }
                    }
                }
            }
            assert_eq!(seen, 432);
            assert!(lists >= 25, "{lists} lists");
            assert!(
                wrong.is_empty(),
                "{} lists differ, first: {:?}",
                wrong.len(),
                &wrong[..wrong.len().min(3)]
            );
        }

        /// A host function that collects garbage at once.
        fn collector(cx: &mut Cx<'_, NoHooks>, _call: HostCall<'_>) -> Completion<Value> {
            cx.agent.collect().unwrap();
            Ok(Value::Undefined)
        }

        /// A value `dispose_async_next` stores in the progress during a call (the error of a sync
        /// method that threw) is held by nothing but the progress while the next method of the
        /// same call runs, and the owner, which holds the progress outside the agent while code
        /// runs, can only report what it held before the call: with a method that collects, the
        /// error must still be the thrown object after the call.
        #[test]
        fn async_progress_error_survives_a_later_method_that_collects() {
            let (mut agent, realm) = agent_with_realm();
            run(
                &mut agent,
                &realm,
                "var res;\n\
                 var thrower = { [Symbol.dispose]() { throw { tag: 'a' }; } };\n\
                 function render(v) { return '{' + v.tag + '}'; }",
            );
            let global = enter_realm(&mut agent, &realm);
            let handle = agent.heap.roots.get_realm(&realm.0).unwrap();
            let function = agent
                .create_host_function(handle, "collector", 0, collector, false, None)
                .unwrap();
            let thrower = read(&mut agent, global, "thrower");
            let mut list: ResourceList = ChargedVec::new();
            agent
                .add_disposable_resource(
                    &mut list,
                    Value::Undefined,
                    DisposeHint::Sync,
                    Some(ResourceMethod::Function(Value::Object(function))),
                )
                .unwrap();
            agent
                .add_disposable_resource(&mut list, thrower, DisposeHint::Sync, None)
                .unwrap();
            let mut progress = agent.dispose_async_begin(list, Ok(Value::Undefined));
            keep_progress(&mut agent, &progress);
            let Ok(DisposalStep::Done(Err(Abrupt::Throw(error)))) =
                agent.dispose_async_next(&mut progress)
            else {
                panic!("done");
            };
            publish(&mut agent, global, "res", error);
            assert_eq!(text_of(&mut agent, &realm, "render(res);"), "{a}");
        }

        /// A resume with no await pending, a second resume, and a `next` while an await is
        /// pending are engine faults; a rejection while the await is of undefined is ignored.
        #[test]
        fn async_progress_misuse() {
            let (mut agent, realm) = agent_with_realm();
            let _ = enter_realm(&mut agent, &realm);
            let mut list: ResourceList = ChargedVec::new();
            agent
                .add_disposable_resource(&mut list, Value::Null, DisposeHint::Async, None)
                .unwrap();
            let mut progress = agent.dispose_async_begin(list, Ok(Value::Number(1.0)));
            assert!(matches!(
                agent.dispose_async_next(&mut progress),
                Ok(DisposalStep::Await(Value::Undefined))
            ));
            assert_eq!(
                agent.dispose_async_resume(&mut progress, Err(Value::Number(5.0))),
                Ok(())
            );
            assert!(matches!(
                agent.dispose_async_next(&mut progress),
                Ok(DisposalStep::Done(Ok(Value::Number(n)))) if n == 1.0
            ));
            assert_eq!(
                agent.dispose_async_resume(&mut progress, Ok(Value::Undefined)),
                Err(Abrupt::Terminated(Termination::EngineFault))
            );
            assert_eq!(agent.state(), AgentState::Faulted);

            let (mut agent, realm) = agent_with_realm();
            let _ = enter_realm(&mut agent, &realm);
            let mut list: ResourceList = ChargedVec::new();
            agent
                .add_disposable_resource(&mut list, Value::Null, DisposeHint::Async, None)
                .unwrap();
            let mut progress = agent.dispose_async_begin(list, Ok(Value::Undefined));
            assert!(matches!(
                agent.dispose_async_next(&mut progress),
                Ok(DisposalStep::Await(Value::Undefined))
            ));
            assert!(matches!(
                agent.dispose_async_next(&mut progress),
                Err(Abrupt::Terminated(Termination::EngineFault))
            ));
            assert_eq!(agent.state(), AgentState::Faulted);
        }

        fn settled(agent: &mut Agent<NoHooks>, promise: Value) -> (&'static str, Value) {
            let Value::Object(object) = promise else {
                panic!("{promise:?} is no promise");
            };
            match &agent.engine_object(object).unwrap().kind {
                ObjectKind::Promise(promise) => match &promise.state {
                    PromiseState::Pending => ("pending", Value::Undefined),
                    PromiseState::Fulfilled(value) => ("fulfilled", *value),
                    PromiseState::Rejected(value) => ("rejected", *value),
                },
                _ => panic!("not a promise"),
            }
        }

        /// SyncToAsync: a sync method that throws gives a rejected promise (chained as the
        /// method's throw after the await), one that answers a thenable gives a promise
        /// fulfilled with undefined that never reads `then`.
        #[test]
        fn sync_to_async_throw_and_thenable() {
            let (mut agent, realm) = agent_with_realm();
            run(
                &mut agent,
                &realm,
                "var log = [], res;\n\
                 var thenable = { get then() { log.push('then'); } };\n\
                 var thrower = { [Symbol.dispose]() { throw 'boom'; } };\n\
                 var answers = { [Symbol.dispose]() { log.push('m'); return thenable; } };",
            );
            let global = enter_realm(&mut agent, &realm);
            let thrower = read(&mut agent, global, "thrower");
            let answers = read(&mut agent, global, "answers");
            let mut list: ResourceList = ChargedVec::new();
            agent
                .add_disposable_resource(&mut list, thrower, DisposeHint::Async, None)
                .unwrap();
            assert!(matches!(
                list[0].method,
                Some(ResourceMethod::SyncToAsync(_))
            ));
            let mut progress = agent.dispose_async_begin(list, Ok(Value::Undefined));
            keep_progress(&mut agent, &progress);
            let Ok(DisposalStep::Await(promise)) = agent.dispose_async_next(&mut progress) else {
                panic!("thrower");
            };
            let (state, reason) = settled(&mut agent, promise);
            assert_eq!(state, "rejected");
            publish(&mut agent, global, "res", reason);
            assert_eq!(text_of(&mut agent, &realm, "String(res);"), "boom");
            let _ = enter_realm(&mut agent, &realm);
            assert_eq!(
                agent.dispose_async_resume(&mut progress, Err(reason)),
                Ok(())
            );
            let Ok(DisposalStep::Done(Err(Abrupt::Throw(error)))) =
                agent.dispose_async_next(&mut progress)
            else {
                panic!("done");
            };
            publish(&mut agent, global, "res", error);
            assert_eq!(text_of(&mut agent, &realm, "String(res);"), "boom");

            let _ = enter_realm(&mut agent, &realm);
            let mut list: ResourceList = ChargedVec::new();
            agent
                .add_disposable_resource(&mut list, answers, DisposeHint::Async, None)
                .unwrap();
            let mut progress = agent.dispose_async_begin(list, Ok(Value::Undefined));
            keep_progress(&mut agent, &progress);
            let Ok(DisposalStep::Await(promise)) = agent.dispose_async_next(&mut progress) else {
                panic!("answers");
            };
            assert_eq!(
                settled(&mut agent, promise),
                ("fulfilled", Value::Undefined)
            );
            assert_eq!(
                agent.dispose_async_resume(&mut progress, Ok(Value::Undefined)),
                Ok(())
            );
            assert!(matches!(
                agent.dispose_async_next(&mut progress),
                Ok(DisposalStep::Done(Ok(Value::Undefined)))
            ));
            assert_eq!(text_of(&mut agent, &realm, "log.join();"), "m");
        }

        fn endless_sync_to_async(
            limits: Limits,
            interrupt: bool,
        ) -> (Result<(), Abrupt>, AgentState) {
            let (mut agent, realm) = agent_with_realm_and(limits);
            run(
                &mut agent,
                &realm,
                "var kick = function () {};\n\
                 var forever = { [Symbol.dispose]() { kick(); for (;;) {} } };",
            );
            let global = enter_realm(&mut agent, &realm);
            if interrupt {
                publish_interrupt_now(&mut agent, &realm, global, "kick");
            }
            let value = read(&mut agent, global, "forever");
            let mut list: ResourceList = ChargedVec::new();
            agent
                .add_disposable_resource(&mut list, value, DisposeHint::Async, None)
                .unwrap();
            let mut progress = agent.dispose_async_begin(list, Ok(Value::Undefined));
            keep_progress(&mut agent, &progress);
            let result = agent.dispose_async_next(&mut progress).map(|_| ());
            (result, agent.state())
        }

        /// A termination out of a SyncToAsync method is not turned into a rejection: ended by the
        /// step budget, and ended by an interrupt that the method sets (as the host function
        /// `interruptNow` of `crates/swell/tests/interrupt.rs` does) before its loop.
        #[test]
        fn sync_to_async_termination_passes_up() {
            let mut small = limits();
            small.steps_per_entry = if cfg!(feature = "collect-every-safe-point") {
                1_000
            } else {
                20_000
            };
            assert_eq!(
                endless_sync_to_async(small, false),
                (
                    Err(Abrupt::Terminated(Termination::StepBudget)),
                    AgentState::Alive
                )
            );
            assert_eq!(
                endless_sync_to_async(limits(), true),
                (
                    Err(Abrupt::Terminated(Termination::Interrupted)),
                    AgentState::Alive
                )
            );
        }

        /// A stack that holds `adopt` and `defer` resources: the callback of adopt is called with
        /// undefined as `this` and the argument; defer's with no argument; the record's value is
        /// undefined.
        #[test]
        fn adopt_and_defer_call_shapes() {
            let (mut agent, realm) = agent_with_realm();
            run(
                &mut agent,
                &realm,
                "var seen = [], v = 'V';\n\
                 function cb() { 'use strict'; seen.push((this === undefined) + ',' + arguments.length + ',' + arguments[0]); }",
            );
            let global = enter_realm(&mut agent, &realm);
            let callback = read(&mut agent, global, "cb");
            let value = read(&mut agent, global, "v");
            let stack = new_stack(&mut agent, &realm, false);
            assert_eq!(agent.stack_adopt(stack, value, callback, false), Ok(value));
            assert_eq!(
                agent.stack_defer(stack, callback, false),
                Ok(Value::Undefined)
            );
            let list = agent.stack_begin_dispose(stack, false).unwrap().unwrap();
            assert_eq!(
                list[0],
                DisposableResource {
                    value: Value::Undefined,
                    hint: DisposeHint::Sync,
                    method: Some(ResourceMethod::Adopt {
                        callback,
                        argument: value
                    }),
                }
            );
            assert_eq!(
                agent.dispose_resources_sync(&list, Ok(Value::Undefined)),
                Ok(Value::Undefined)
            );
            assert_eq!(
                text_of(&mut agent, &realm, "seen.join('|');"),
                "true,0,undefined|true,1,V"
            );
        }

        thread_local! {
            static SEEN: RefCell<Vec<(usize, usize)>> = const { RefCell::new(Vec::new()) };
        }

        /// A host function that records the length and capacity of the kept stack and throws.
        fn probe(cx: &mut Cx<'_, NoHooks>, _call: HostCall<'_>) -> Completion<Value> {
            SEEN.with(|seen| {
                seen.borrow_mut()
                    .push((cx.agent.kept.len(), cx.agent.kept.capacity()));
            });
            Err(Abrupt::Throw(Value::Number(1.0)))
        }

        /// `dispose_resources_sync` reserves `5 * len + 3` kept entries; a list in which every
        /// method throws and a throw is pending peaks at `3 * len + 1 + 2 * (len - 1) + 1 + 3`
        /// entries in its last round (three values a resource, the completion's value, two kept
        /// a round, and the three `create_suppressed_error_in` keeps): the kept stack must have
        /// room for that peak before the last method runs.
        #[test]
        fn dispose_sync_keeps_within_its_reserve() {
            for n in [1_usize, 2, 3, 50] {
                SEEN.with(|seen| seen.borrow_mut().clear());
                let (mut agent, realm) = agent_with_realm();
                let _ = enter_realm(&mut agent, &realm);
                let handle = agent.heap.roots.get_realm(&realm.0).unwrap();
                let function = agent
                    .create_host_function(handle, "probe", 0, probe, false, None)
                    .unwrap();
                let mut list: ResourceList = ChargedVec::new();
                for _ in 0..n {
                    agent
                        .add_disposable_resource(
                            &mut list,
                            Value::Undefined,
                            DisposeHint::Sync,
                            Some(ResourceMethod::Function(Value::Object(function))),
                        )
                        .unwrap();
                }
                let (length_before, capacity_before) = (agent.kept.len(), agent.kept.capacity());
                let result =
                    agent.dispose_resources_sync(&list, Err(Abrupt::Throw(Value::Number(9.0))));
                assert!(matches!(result, Err(Abrupt::Throw(_))), "{result:?}");
                let seen = SEEN.with(|seen| seen.borrow().clone());
                assert_eq!(seen.len(), n);
                assert_eq!(agent.kept.len(), length_before);
                let (length, capacity) = seen[n - 1];
                assert!(
                    capacity >= length + 4,
                    "n = {n}: kept length {length} and capacity {capacity} in the last method \
                     (before the call: length {length_before}, capacity {capacity_before}); the \
                     last round keeps four more; all rounds: {seen:?}"
                );
            }
        }

        /// The same peak for `dispose_async_next` over sync resources: its one call runs every
        /// method, each throwing over a pending throw, and the kept stack has room for the last
        /// round before the last method runs.
        #[test]
        fn dispose_async_keeps_within_its_reserve() {
            for n in [1_usize, 2, 3, 50] {
                SEEN.with(|seen| seen.borrow_mut().clear());
                let (mut agent, realm) = agent_with_realm();
                let _ = enter_realm(&mut agent, &realm);
                let handle = agent.heap.roots.get_realm(&realm.0).unwrap();
                let function = agent
                    .create_host_function(handle, "probe", 0, probe, false, None)
                    .unwrap();
                let mut list: ResourceList = ChargedVec::new();
                for _ in 0..n {
                    agent
                        .add_disposable_resource(
                            &mut list,
                            Value::Undefined,
                            DisposeHint::Sync,
                            Some(ResourceMethod::Function(Value::Object(function))),
                        )
                        .unwrap();
                }
                let length_before = agent.kept.len();
                let mut progress =
                    agent.dispose_async_begin(list, Err(Abrupt::Throw(Value::Number(9.0))));
                let done = agent.dispose_async_next(&mut progress);
                assert!(
                    matches!(done, Ok(DisposalStep::Done(Err(Abrupt::Throw(_))))),
                    "n = {n}"
                );
                let seen = SEEN.with(|seen| seen.borrow().clone());
                assert_eq!(seen.len(), n);
                assert_eq!(agent.kept.len(), length_before);
                let (length, capacity) = seen[n - 1];
                assert!(
                    capacity >= length + 4,
                    "n = {n}: kept length {length} and capacity {capacity} in the last method; \
                     the last round keeps four more; all rounds: {seen:?}"
                );
            }
        }

        /// Values only the progress holds (the pending completion and the object of a resource,
        /// both unreachable from the script and from the agent's roots once the test has let go
        /// of them) survive a call in which an earlier method collects: `dispose_async_next`
        /// keeps them itself.
        #[test]
        fn async_values_only_the_progress_holds_survive_a_method_that_collects() {
            let (mut agent, realm) = agent_with_realm();
            run(
                &mut agent,
                &realm,
                "var log = [], res;\n\
                 var held = { tag: 'c' };\n\
                 var reader = { tag: 'r', [Symbol.dispose]() { log.push(this.tag); } };\n\
                 function render(v) { return '{' + v.tag + '}'; }",
            );
            let global = enter_realm(&mut agent, &realm);
            let handle = agent.heap.roots.get_realm(&realm.0).unwrap();
            let function = agent
                .create_host_function(handle, "collector", 0, collector, false, None)
                .unwrap();
            let held = read(&mut agent, global, "held");
            let reader = read(&mut agent, global, "reader");
            let mark = agent.keep(held);
            agent.keep(reader);
            agent.keep(Value::Object(function));
            let mut list: ResourceList = ChargedVec::new();
            agent
                .add_disposable_resource(&mut list, reader, DisposeHint::Sync, None)
                .unwrap();
            agent
                .add_disposable_resource(
                    &mut list,
                    Value::Undefined,
                    DisposeHint::Sync,
                    Some(ResourceMethod::Function(Value::Object(function))),
                )
                .unwrap();
            let mut progress = agent.dispose_async_begin(list, Err(Abrupt::Throw(held)));
            run(&mut agent, &realm, "held = undefined; reader = undefined;");
            agent.release(mark);
            let global = enter_realm(&mut agent, &realm);
            let Ok(DisposalStep::Done(Err(Abrupt::Throw(error)))) =
                agent.dispose_async_next(&mut progress)
            else {
                panic!("done");
            };
            publish(&mut agent, global, "res", error);
            assert_eq!(
                text_of(&mut agent, &realm, "log.join() + render(res);"),
                "r{c}"
            );
        }

        /// The values of a chain survive a collection at every safe point: the methods answer
        /// and throw fresh objects only the progress and the chain hold.
        #[test]
        fn async_chain_keeps_fresh_values() {
            let (mut agent, realm) = agent_with_realm();
            run(
                &mut agent,
                &realm,
                "var res;\n\
                 function junk() { var a = []; for (var i = 0; i < 6; i++) a.push({ i: i }); return a.length; }\n\
                 var first = { [Symbol.asyncDispose]() { junk(); throw { tag: 'a' }; } };\n\
                 var second = { [Symbol.asyncDispose]() { junk(); throw { tag: 'b' }; } };\n\
                 var third = { [Symbol.asyncDispose]() { junk(); return { tag: 'c' }; } };\n\
                 function render(v) {\n\
                   if (v instanceof SuppressedError) return 'S(' + render(v.error) + ',' + render(v.suppressed) + ')';\n\
                   return '{' + v.tag + '}';\n\
                 }",
            );
            let global = enter_realm(&mut agent, &realm);
            let mut list: ResourceList = ChargedVec::new();
            for name in ["first", "second", "third"] {
                let value = read(&mut agent, global, name);
                agent
                    .add_disposable_resource(&mut list, value, DisposeHint::Async, None)
                    .unwrap();
            }
            let mark = agent.kept.len();
            let mut progress = agent.dispose_async_begin(list, Ok(Value::Undefined));
            let mut awaited = 0;
            loop {
                keep_progress(&mut agent, &progress);
                match agent.dispose_async_next(&mut progress).unwrap() {
                    DisposalStep::Await(value) => {
                        awaited += 1;
                        // Not kept by the caller on purpose beyond the progress: the value is the
                        // result of the method, a fresh object nothing else holds.
                        let _ = value;
                        agent
                            .dispose_async_resume(&mut progress, Ok(Value::Undefined))
                            .unwrap();
                    }
                    DisposalStep::Done(Err(Abrupt::Throw(error))) => {
                        publish(&mut agent, global, "res", error);
                        break;
                    }
                    DisposalStep::Done(other) => panic!("{other:?}"),
                }
                let _ = enter_realm(&mut agent, &realm);
            }
            agent.release(mark);
            assert_eq!(awaited, 1);
            assert_eq!(text_of(&mut agent, &realm, "render(res);"), "S({a},{b})");
        }

        /// A stack object of `asynchronous`'s kind, kept for the rest of the test.
        fn new_stack(agent: &mut Agent<NoHooks>, realm: &Realm, asynchronous: bool) -> Value {
            let _ = enter_realm(agent, realm);
            let handle = agent.heap.roots.get_realm(&realm.0).unwrap();
            let constructor = agent.intrinsic(handle, Intrinsic::Object).unwrap();
            let stack = agent
                .stack_construct(Some(constructor), Intrinsic::ObjectPrototype, asynchronous)
                .unwrap();
            agent.keep(stack);
            stack
        }

        fn count(agent: &mut Agent<NoHooks>, stack: Value) -> usize {
            let Value::Object(object) = stack else {
                panic!("{stack:?}");
            };
            agent
                .with_stack(object, |slots| slots.resources.len())
                .unwrap()
        }

        /// A host function that disposes the stack in the global `theStack` and answers the
        /// global `noop`.
        fn dispose_the_stack(cx: &mut Cx<'_, NoHooks>, _call: HostCall<'_>) -> Completion<Value> {
            let handle = cx.agent.current_realm()?;
            let global = cx.agent.realm_record(handle)?.global.unwrap();
            let key = cx.agent.name_key("theStack")?;
            let stack = cx.agent.get(global, key)?;
            cx.agent.stack_begin_dispose(stack, false)?;
            let key = cx.agent.name_key("noop")?;
            cx.agent.get(global, key)
        }

        /// `use`: null and undefined add nothing to a sync stack and a method-less resource to
        /// an async one; an object with no method and a primitive are a `TypeError`; a getter
        /// that throws throws; the state is checked before the value (a disposed stack is a
        /// `ReferenceError` even for a primitive); the other kind and a Proxy of a stack are a
        /// `TypeError`; a getter that disposes the stack leaves the resource on the disposed stack.
        #[test]
        fn stack_use_cases() {
            let (mut agent, realm) = agent_with_realm();
            run(
                &mut agent,
                &realm,
                "var plain = {}, noop = function () {}, res, theStack, px;\n\
                 var boom = { get [Symbol.dispose]() { throw 'g'; } };\n\
                 var hasMethod = { [Symbol.dispose]() {} };",
            );
            let global = enter_realm(&mut agent, &realm);
            let handle = agent.heap.roots.get_realm(&realm.0).unwrap();
            let disposer = agent
                .create_host_function(handle, "disposeTheStack", 0, dispose_the_stack, false, None)
                .unwrap();
            publish(
                &mut agent,
                global,
                "disposeTheStack",
                Value::Object(disposer),
            );
            run(
                &mut agent,
                &realm,
                "var trap = { get [Symbol.dispose]() { return disposeTheStack(); } };",
            );
            let global = enter_realm(&mut agent, &realm);
            let plain = read(&mut agent, global, "plain");
            let boom = read(&mut agent, global, "boom");
            let has_method = read(&mut agent, global, "hasMethod");
            let trap = read(&mut agent, global, "trap");

            let stack = new_stack(&mut agent, &realm, false);
            for value in [Value::Null, Value::Undefined] {
                assert_eq!(agent.stack_use(stack, value, false), Ok(value));
                assert_eq!(count(&mut agent, stack), 0);
            }
            for value in [plain, Value::Number(1.0)] {
                let used = agent.stack_use(stack, value, false);
                assert_eq!(thrown_kind(&mut agent, used), Some(ErrorKind::TypeError));
            }
            let used = agent.stack_use(stack, boom, false);
            let Err(Abrupt::Throw(error)) = used else {
                panic!("{used:?}");
            };
            publish(&mut agent, global, "res", error);
            assert_eq!(text_of(&mut agent, &realm, "String(res);"), "g");
            let _ = enter_realm(&mut agent, &realm);
            assert_eq!(count(&mut agent, stack), 0);
            assert_eq!(agent.stack_use(stack, has_method, false), Ok(has_method));
            assert_eq!(count(&mut agent, stack), 1);

            let asynchronous = new_stack(&mut agent, &realm, true);
            assert_eq!(
                agent.stack_use(asynchronous, Value::Null, true),
                Ok(Value::Null)
            );
            assert_eq!(count(&mut agent, asynchronous), 1);
            let used = agent.stack_use(asynchronous, has_method, false);
            assert_eq!(thrown_kind(&mut agent, used), Some(ErrorKind::TypeError));

            let proxied = new_stack(&mut agent, &realm, false);
            publish(&mut agent, global, "theStack", proxied);
            run(&mut agent, &realm, "px = new Proxy(theStack, {});");
            let global = enter_realm(&mut agent, &realm);
            let proxy = read(&mut agent, global, "px");
            let used = agent.stack_use(proxy, has_method, false);
            assert_eq!(thrown_kind(&mut agent, used), Some(ErrorKind::TypeError));
            let used = agent.stack_disposed(proxy, false);
            assert_eq!(thrown_kind(&mut agent, used), Some(ErrorKind::TypeError));

            let gone = new_stack(&mut agent, &realm, false);
            agent.stack_begin_dispose(gone, false).unwrap().unwrap();
            let used = agent.stack_use(gone, Value::Number(1.0), false);
            assert_eq!(
                thrown_kind(&mut agent, used),
                Some(ErrorKind::ReferenceError)
            );
            let used = agent.stack_use(gone, Value::Null, false);
            assert_eq!(
                thrown_kind(&mut agent, used),
                Some(ErrorKind::ReferenceError)
            );
            assert!(agent.stack_begin_dispose(gone, false).unwrap().is_none());

            let disposed_by_getter = new_stack(&mut agent, &realm, false);
            publish(&mut agent, global, "theStack", disposed_by_getter);
            assert_eq!(agent.stack_use(disposed_by_getter, trap, false), Ok(trap));
            assert_eq!(
                agent.stack_disposed(disposed_by_getter, false),
                Ok(Value::Boolean(true))
            );
            assert_eq!(count(&mut agent, disposed_by_getter), 1);
            assert!(
                agent
                    .stack_begin_dispose(disposed_by_getter, false)
                    .unwrap()
                    .is_none()
            );
        }

        /// `adopt` and `defer` with a callback that is not callable are a `TypeError` after the
        /// state check; `move` gives the new stack the realm's prototype of the same kind and
        /// leaves the old stack disposed with no resource.
        #[test]
        fn stack_adopt_defer_and_move() {
            let (mut agent, realm_a) = agent_with_realm();
            let realm_b = new_realm(&mut agent);
            run(
                &mut agent,
                &realm_a,
                "function F() {} F.prototype = Object.create(Object.prototype);\n\
                 var plain = {}, noop = function () {}, s1, s2, m3;",
            );
            run(&mut agent, &realm_b, "var m3;");
            let global_a = enter_realm(&mut agent, &realm_a);
            let Value::Object(f) = read(&mut agent, global_a, "F") else {
                panic!("F");
            };
            let plain = read(&mut agent, global_a, "plain");
            let noop = read(&mut agent, global_a, "noop");
            let stack = agent
                .stack_construct(Some(f), Intrinsic::ObjectPrototype, false)
                .unwrap();
            agent.keep(stack);
            for callable in [Value::Number(1.0), plain] {
                let done = agent.stack_adopt(stack, Value::Undefined, callable, false);
                assert_eq!(thrown_kind(&mut agent, done), Some(ErrorKind::TypeError));
                let done = agent.stack_defer(stack, callable, false);
                assert_eq!(thrown_kind(&mut agent, done), Some(ErrorKind::TypeError));
            }
            assert_eq!(count(&mut agent, stack), 0);
            agent.stack_defer(stack, noop, false).unwrap();
            agent
                .stack_adopt(stack, Value::Undefined, noop, false)
                .unwrap();
            let moved = agent.stack_move(stack, false).unwrap();
            agent.keep(moved);
            assert_ne!(moved, stack);
            assert_eq!(count(&mut agent, stack), 0);
            assert_eq!(count(&mut agent, moved), 2);
            assert_eq!(agent.stack_disposed(stack, false), Ok(Value::Boolean(true)));
            assert_eq!(
                agent.stack_disposed(moved, false),
                Ok(Value::Boolean(false))
            );
            let done = agent.stack_move(stack, false);
            assert_eq!(
                thrown_kind(&mut agent, done),
                Some(ErrorKind::ReferenceError)
            );
            publish(&mut agent, global_a, "s1", stack);
            publish(&mut agent, global_a, "s2", moved);
            assert_eq!(
                text_of(
                    &mut agent,
                    &realm_a,
                    "[Object.getPrototypeOf(s1) === F.prototype, Object.getPrototypeOf(s2) === Object.prototype].join();"
                ),
                "true,true"
            );
            let done = agent.stack_adopt(stack, Value::Undefined, Value::Number(1.0), false);
            assert_eq!(
                thrown_kind(&mut agent, done),
                Some(ErrorKind::ReferenceError)
            );
            let done = agent.stack_defer(stack, plain, false);
            assert_eq!(
                thrown_kind(&mut agent, done),
                Some(ErrorKind::ReferenceError)
            );
            // `move` in another realm: the prototype of that realm.
            let global_b = enter_realm(&mut agent, &realm_b);
            let again = agent.stack_move(moved, false).unwrap();
            agent.keep(again);
            publish(&mut agent, global_b, "m3", again);
            let _ = enter_realm(&mut agent, &realm_a);
            publish(&mut agent, global_a, "m3", again);
            let source = "(Object.getPrototypeOf(m3) === Object.prototype) + '';";
            assert_eq!(text_of(&mut agent, &realm_b, source), "true");
            assert_eq!(text_of(&mut agent, &realm_a, source), "false");
        }

        /// `stack_construct` with a NewTarget of another realm whose `prototype` is no object
        /// takes the prototype of that realm; a `prototype` that throws throws and makes nothing.
        #[test]
        fn stack_construct_new_target_cases() {
            let (mut agent, realm_a) = agent_with_realm();
            let realm_b = new_realm(&mut agent);
            run(
                &mut agent,
                &realm_b,
                "function G() {} G.prototype = 5; var s;\n\
                 var P = new Proxy(function () {}, { get(t, k) { if (k === 'prototype') throw 'pg'; return t[k]; } });",
            );
            run(&mut agent, &realm_a, "var s;");
            let global_b = enter_realm(&mut agent, &realm_b);
            let Value::Object(g) = read(&mut agent, global_b, "G") else {
                panic!("G");
            };
            let Value::Object(p) = read(&mut agent, global_b, "P") else {
                panic!("P");
            };
            let global_a = enter_realm(&mut agent, &realm_a);
            let stack = agent
                .stack_construct(Some(g), Intrinsic::ObjectPrototype, true)
                .unwrap();
            publish(&mut agent, global_a, "s", stack);
            let global_b = enter_realm(&mut agent, &realm_b);
            publish(&mut agent, global_b, "s", stack);
            let source = "(Object.getPrototypeOf(s) === Object.prototype) + '';";
            assert_eq!(text_of(&mut agent, &realm_b, source), "true");
            assert_eq!(text_of(&mut agent, &realm_a, source), "false");
            let _ = enter_realm(&mut agent, &realm_a);
            let made = agent.stack_construct(Some(p), Intrinsic::ObjectPrototype, false);
            let Err(Abrupt::Throw(error)) = made else {
                panic!("{made:?}");
            };
            publish(&mut agent, global_a, "s", error);
            assert_eq!(text_of(&mut agent, &realm_a, "String(s);"), "pg");
        }

        /// The steps: one a round and one a call, so a list of n resources whose methods cost
        /// three more costs five n.
        #[test]
        fn dispose_sync_steps_are_linear() {
            let (mut agent, realm) = agent_with_realm();
            run(
                &mut agent,
                &realm,
                "var it = Object.create(Object.getPrototypeOf(Object.getPrototypeOf([][Symbol.iterator]())));",
            );
            let global = enter_realm(&mut agent, &realm);
            for n in [1_usize, 10, 100] {
                let mut list: ResourceList = ChargedVec::new();
                for _ in 0..n {
                    let value = read(&mut agent, global, "it");
                    agent
                        .add_disposable_resource(&mut list, value, DisposeHint::Sync, None)
                        .unwrap();
                }
                let steps = agent.steps;
                assert_eq!(
                    agent.dispose_resources_sync(&list, Ok(Value::Undefined)),
                    Ok(Value::Undefined)
                );
                assert_eq!(agent.steps - steps, 5 * n as u64, "n = {n}");
            }
        }

        /// One round of the bytes scenario: `stacks` stacks of 10 resources, dropped, or
        /// disposed and dropped.
        fn fill(agent: &mut Agent<NoHooks>, realm: &Realm, stacks: usize, dispose: bool) {
            let global = enter_realm(agent, realm);
            let resource = read(agent, global, "resource");
            for _ in 0..stacks {
                let mark = agent.kept.len();
                let stack = new_stack(agent, realm, false);
                for _ in 0..10 {
                    agent.stack_use(stack, resource, false).unwrap();
                }
                if dispose {
                    let list = agent.stack_begin_dispose(stack, false).unwrap().unwrap();
                    assert_eq!(
                        agent.dispose_resources_sync(&list, Ok(Value::Undefined)),
                        Ok(Value::Undefined)
                    );
                }
                agent.release(mark);
            }
        }

        /// After 100 stacks of 10 resources made and dropped, and after 100 disposed and
        /// dropped, the live bytes after a collection are what they were.
        #[test]
        fn dropped_stacks_leave_the_heap_as_found() {
            let (mut agent, realm) = agent_with_realm();
            run(
                &mut agent,
                &realm,
                "var resource = { [Symbol.dispose]() {} };",
            );
            fill(&mut agent, &realm, 3, true);
            fill(&mut agent, &realm, 3, false);
            agent.collect().unwrap();
            let before = agent.live_bytes().unwrap();
            let heap_before = agent.heap_bytes().unwrap();
            fill(&mut agent, &realm, 100, false);
            agent.collect().unwrap();
            let after_made = agent.live_bytes().unwrap();
            fill(&mut agent, &realm, 100, true);
            agent.collect().unwrap();
            let after_disposed = agent.live_bytes().unwrap();
            let heap_after = agent.heap_bytes().unwrap();
            assert_eq!(
                (after_made, after_disposed),
                (before, before),
                "heap_bytes {heap_before} -> {heap_after}"
            );
        }

        /// Scenario 0 of [`memory_budget_sweep`]: a stack and 100 uses of `resource`; the stack
        /// is kept until the caller releases it.
        fn hundred_uses(
            agent: &mut Agent<NoHooks>,
            realm: &Realm,
            resource: Value,
        ) -> Completion<()> {
            let handle = agent.heap.roots.get_realm(&realm.0).unwrap();
            let constructor = agent.intrinsic(handle, Intrinsic::Object)?;
            let stack =
                agent.stack_construct(Some(constructor), Intrinsic::ObjectPrototype, false)?;
            agent.keep(stack);
            for _ in 0..100 {
                agent.stack_use(stack, resource, false)?;
            }
            Ok(())
        }

        /// The list of scenario 1 of [`memory_budget_sweep`]: 20 resources of `thrower`.
        fn twenty_throwers(agent: &mut Agent<NoHooks>, thrower: Value) -> ResourceList {
            let mut list: ResourceList = ChargedVec::new();
            for _ in 0..20 {
                agent
                    .add_disposable_resource(&mut list, thrower, DisposeHint::Sync, None)
                    .unwrap();
            }
            list
        }

        /// The budgets of [`memory_budget_sweep`] per scenario: 48, from no room to twice the
        /// scenario's need.
        const SWEEP_BUDGETS: u64 = 48;

        /// A memory budget swept over 100 `stack_use` and over a disposal of 20 methods that all
        /// throw, at [`SWEEP_BUDGETS`] budgets each, from no room above the reading to twice what
        /// the scenario needs: each run completes or ends in `Terminated(MemoryBudget)`, the
        /// agent stays alive, and runs again. Each scenario runs once with no budget first, and
        /// its need is the most it then holds above the reading after a collection
        /// (`test_host::room_of`): the first run grows an arena once where the realm leaves it
        /// full (at 428 places the 20 SuppressedErrors needed more than the 14,336 bytes the
        /// sweep's room ended at before, and no disposal finished), and both ends of the sweep
        /// are read, not fitted to one size of the realm.
        #[test]
        fn memory_budget_sweep() {
            let (mut agent, realm) = agent_with_realm();
            run(
                &mut agent,
                &realm,
                "var resource = { [Symbol.dispose]() {} }, thrower = { [Symbol.dispose]() { throw 'x'; } }, old = 'old';",
            );
            let global = enter_realm(&mut agent, &realm);
            let resource = read(&mut agent, global, "resource");
            let thrower = read(&mut agent, global, "thrower");
            let old = read(&mut agent, global, "old");
            let kept = agent.kept.len();
            let mut need = [0_u64; 2];
            for round in 0..2 {
                let (ran, room) =
                    room_of(&mut agent, |agent| hundred_uses(agent, &realm, resource));
                assert!(ran.is_ok(), "round {round}: {ran:?}");
                need[0] = room.peak;
                agent.release(kept);
                agent.end_entry();
                agent.collect().unwrap();
                let list = twenty_throwers(&mut agent, thrower);
                let (result, room) = room_of(&mut agent, |agent| {
                    agent.dispose_resources_sync(&list, Err(Abrupt::Throw(old)))
                });
                assert!(matches!(result, Err(Abrupt::Throw(_))), "round {round}");
                need[1] = room.peak;
                agent.end_entry();
                agent.steps = 0;
            }
            assert!(need[0] > 0 && need[1] > 0, "need {need:?}");
            let mut finished = [0_u32; 2];
            let mut terminated = [0_u32; 2];
            for budget in 0..SWEEP_BUDGETS {
                let extra = |scenario: usize| need[scenario] * 2 * budget / (SWEEP_BUDGETS - 1);
                agent.collect().unwrap();
                // Scenario 0: a stack and 100 uses.
                let used = agent.heap.accounting.used();
                agent.heap.accounting.set_limit(used + extra(0));
                match hundred_uses(&mut agent, &realm, resource) {
                    Ok(()) => finished[0] += 1,
                    Err(Abrupt::Terminated(Termination::MemoryBudget)) => terminated[0] += 1,
                    Err(other) => panic!("stack_use at +{}: {other:?}", extra(0)),
                }
                agent.release(kept);
                agent.heap.accounting.set_limit(1 << 24);
                agent.end_entry();
                assert_eq!(agent.state(), AgentState::Alive);
                agent.collect().unwrap();
                // Scenario 1: 20 methods that throw, a throw pending.
                let list = twenty_throwers(&mut agent, thrower);
                let used = agent.heap.accounting.used();
                agent.heap.accounting.set_limit(used + extra(1));
                let result = agent.dispose_resources_sync(&list, Err(Abrupt::Throw(old)));
                match result {
                    Err(Abrupt::Throw(_)) => finished[1] += 1,
                    Err(Abrupt::Terminated(Termination::MemoryBudget)) => terminated[1] += 1,
                    other => panic!("disposal at +{}: {other:?}", extra(1)),
                }
                assert_eq!(agent.kept.len(), kept);
                agent.heap.accounting.set_limit(1 << 24);
                agent.end_entry();
                agent.steps = 0;
                assert_eq!(agent.state(), AgentState::Alive);
            }
            assert!(
                finished[0] > 0 && terminated[0] > 0 && finished[1] > 0 && terminated[1] > 0,
                "finished {finished:?}, terminated {terminated:?}, need {need:?}"
            );
            run(&mut agent, &realm, "1;");
        }

        /// A taken list is disposed while the stack object is dropped and the methods allocate
        /// (every safe point collects in the collecting build); the values of the list and the
        /// errors of the chain survive, and the heap is as it was after the list drops.
        #[test]
        fn a_taken_list_is_disposed_with_its_stack_dropped() {
            let (mut agent, realm) = agent_with_realm();
            run(
                &mut agent,
                &realm,
                "var res;\n\
                 function mkf(k) { return function () {\n\
                   var a = []; for (var i = 0; i < 6; i++) a.push({ i: i });\n\
                   throw { tag: 'x' + k };\n\
                 }; }\n\
                 function render(v) {\n\
                   if (v instanceof SuppressedError) return 'S(' + render(v.error) + ',' + render(v.suppressed) + ')';\n\
                   return '{' + v.tag + '}';\n\
                 }",
            );
            fn scenario(agent: &mut Agent<NoHooks>, realm: &Realm) -> String {
                let global = enter_realm(agent, realm);
                let make = read(agent, global, "mkf");
                let mark = agent.kept.len();
                let stack = new_stack(agent, realm, false);
                for k in 0..3 {
                    let function = agent
                        .call_value(make, Value::Undefined, &[Value::Number(f64::from(k))])
                        .unwrap();
                    let inner = agent.keep(function);
                    agent.stack_defer(stack, function, false).unwrap();
                    agent.release(inner);
                }
                let list = agent.stack_begin_dispose(stack, false).unwrap().unwrap();
                agent.release(mark);
                let result = agent.dispose_resources_sync(&list, Ok(Value::Undefined));
                drop(list);
                let Err(Abrupt::Throw(error)) = result else {
                    panic!("{result:?}");
                };
                publish(agent, global, "res", error);
                let text = text_of(agent, realm, "render(res);");
                run(agent, realm, "res = undefined;");
                text
            }
            assert_eq!(scenario(&mut agent, &realm), "S({x0},S({x1},{x2}))");
            agent.collect().unwrap();
            let before = agent.live_bytes().unwrap();
            assert_eq!(scenario(&mut agent, &realm), "S({x0},S({x1},{x2}))");
            agent.collect().unwrap();
            assert_eq!(agent.live_bytes().unwrap(), before);
        }
    }
}
