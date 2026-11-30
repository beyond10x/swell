//! The methods that combine several iterators: `Iterator.concat` (`#sec-iterator.concat`),
//! `Iterator.zip` (`#sec-iterator.zip`) and `Iterator.zipKeyed` (`#sec-iterator.zipkeyed`) on
//! `%Iterator%` ([`STATICS`]), and `Iterator.prototype.chunks` (`#sec-iterator.prototype.chunks`)
//! and `Iterator.prototype.windows` (`#sec-iterator.prototype.windows`) on
//! `%Iterator.prototype%` ([`METHODS`]), with the Iterator Helpers they make
//! (`builtins/iterator/helper.rs`) and IteratorZip (`#sec-iteratorzip`) and IteratorCloseAll
//! (`#sec-iteratorcloseall`). Written by `story:iterator-concat-zip-chunks-and-windows`.
//!
//! The pinned draft states each helper as a closure that CreateIteratorFromClosure runs as a
//! generator; a helper here is a state machine (`helper.rs`), and the state of the closure is a
//! [`StaticsState`]: [`Concat`] (the list of iterables, the index of the next one and the inner
//! iterator), [`Zip`] (`zip` and `zipKeyed`: the iterators, the padding, the keys of
//! `zipKeyed` and the values of the round in progress) and [`Window`] (`chunks` and `windows`:
//! the iterated record and the buffer). [`step`] runs the closure to its next `Yield` or its
//! end, [`close`] is what a `return` completion at the `Yield` does (IteratorClose of the inner
//! iterator, IteratorCloseAll of the open iterators in reverse order), and [`trace`] reports
//! every handle the state holds.
//!
//! The rules the bounds and the collector put on a group of this file:
//!
//! - The state stays in the helper's record for the whole run, which is also what the
//!   collector traces at every safe point, a callback of script included. A function reads
//!   and writes it through the short borrows of [`state`], never holds a borrow across a call,
//!   and never takes the lists out of the record but for the instants of [`grow`] in which no
//!   safe point passes. A helper under construction is made first, with an empty state, and
//!   kept on the kept stack until the method returns: each iterator the method opens is put in
//!   its state as it is opened, so the handles of a list that grows across calls into script
//!   are traced without a kept slot per element.
//! - A call of an underlying iterator copies its record out of the state, keeps the iterator
//!   and `next` on the kept stack across the call ([`step_value`], [`close_one`]) and releases
//!   them; a value only the Rust frame holds (the value a step answered, an iterable being
//!   flattened) is kept the same way.
//! - Every list is a [`ChargedVec`] charged to the memory budget before it grows
//!   ([`grow`], `Agent::reserve_vec_within`) and credited when the state is dropped, which
//!   happens when the closure ends ([`end`]). A buffer of `chunks` or `windows` is capped at
//!   the size the script asked for, so `chunks(4294967295)` over an endless iterator ends in
//!   `Terminated(MemoryBudget)`.
//! - Every loop charges one step before each round, `zip` one per underlying iterator per
//!   round, and the array a round makes one per element; each call of an underlying iterator
//!   is a call through the agent's call path, which charges its own.
//! - A termination out of any call completes the helper (`helper.rs`) and calls no `return`: a
//!   termination reaches [`close_all`] only as the completion it passes through, and
//!   `Agent::iterator_close` answers it untouched.

use super::helper::{HelperKind, StepOutcome};
use crate::builtins::Method;
use crate::heap::accounting::ChargedVec;
use crate::heap::collect::Mark;
use crate::heap::string::HeapString;
use crate::host::agent::Agent;
use crate::host::outcome::{Abrupt, Completion};
use crate::host::{ErrorKind, Host};
use crate::object::ObjectKind;
use crate::object::ordinary::OrdinaryData;
use crate::object::property::Key;
use crate::ops::iteration::{IteratorRecord, PrimitiveHandling};
use crate::value::{ObjectRef, StringRef, Value};
use swell_num::fmath;

/// The builtins of this group, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StaticsBuiltin {
    /// `Iterator.concat ( ...items )` (27.1.3.2.1).
    Concat,
    /// `Iterator.zip ( iterables [ , options ] )` (27.1.3.2.4).
    Zip,
    /// `Iterator.zipKeyed ( iterables [ , options ] )` (27.1.3.2.5).
    ZipKeyed,
    /// `Iterator.prototype.chunks ( chunkSize )` (27.1.3.3.1).
    Chunks,
    /// `Iterator.prototype.windows ( windowSize [ , undersized ] )` (27.1.3.3.16).
    Windows,
}

/// The mode of a zip (`#sec-iterator.zip`, step 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ZipMode {
    /// The zip ends when its first iterator does.
    Shortest,
    /// The zip ends when its last iterator does; the ones that ended answer their padding.
    Longest,
    /// The zip ends when its first iterator does, and throws if another does not end with it.
    Strict,
}

/// A Record { [[OpenMethod]], [[Iterable]] } of the list of `Iterator.concat` (step 2.d).
#[derive(Clone, Copy)]
pub(crate) struct Iterable {
    open_method: Value,
    iterable: Value,
}

/// The state of `Iterator.concat`: the iterables, the index of the one to open next, and the
/// Iterator Record of the one being iterated.
pub(crate) struct Concat {
    iterables: ChargedVec<Iterable>,
    next: usize,
    inner: Option<IteratorRecord>,
}

/// An element of the list `iters` of IteratorZip: its record, whether `iters[i]` is not null
/// (`live`) and whether it is an element of `openIters` (`open`).
#[derive(Clone, Copy)]
pub(crate) struct Member {
    record: IteratorRecord,
    live: bool,
    open: bool,
}

/// The state of `Iterator.zip` and `Iterator.zipKeyed` (IteratorZip, `#sec-iteratorzip`): `iters`
/// with `openIters`, `padding`, and for `zipKeyed` the `keys` that finishResults reads; `pending`
/// is the list `results` of the round in progress.
pub(crate) struct Zip {
    mode: ZipMode,
    keyed: bool,
    iterators: ChargedVec<Member>,
    padding: ChargedVec<Value>,
    keys: ChargedVec<Key>,
    pending: ChargedVec<Value>,
}

impl Zip {
    fn new(mode: ZipMode, keyed: bool) -> Zip {
        Zip {
            mode,
            keyed,
            iterators: ChargedVec::new(),
            padding: ChargedVec::new(),
            keys: ChargedVec::new(),
            pending: ChargedVec::new(),
        }
    }
}

/// The state of `chunks` and `windows`: [[Iterator]] and [[NextMethod]] of `iterated`, the
/// size, and the buffer. A `windows` buffer is a ring once it holds `size` values: `start` is
/// the index of its first value, so that each round replaces one value and moves nothing.
/// `finished` is set by the last yield, after which the closure returns without closing.
pub(crate) struct Window {
    iterated: IteratorRecord,
    size: usize,
    sliding: bool,
    allow_partial: bool,
    buffer: ChargedVec<Value>,
    start: usize,
    finished: bool,
}

/// The state of the closure of a helper made by a method of this group.
pub(crate) enum StaticsState {
    Concat(Concat),
    Zip(Zip),
    Window(Window),
    /// The closure ended: its lists are dropped and their bytes credited.
    Ended,
}

/// The methods of `%Iterator%` that this group defines, in the order of the clauses.
pub(crate) const STATICS: &[Method<StaticsBuiltin>] = &[
    ("concat", 0, StaticsBuiltin::Concat),
    ("zip", 1, StaticsBuiltin::Zip),
    ("zipKeyed", 1, StaticsBuiltin::ZipKeyed),
];

/// The methods of `%Iterator.prototype%` that this group defines, in the order of the clauses.
pub(crate) const METHODS: &[Method<StaticsBuiltin>] = &[
    ("chunks", 1, StaticsBuiltin::Chunks),
    ("windows", 1, StaticsBuiltin::Windows),
];

/// The greatest `chunkSize` and `windowSize`, 2^32 - 1.
const MAX_SIZE: f64 = 4_294_967_295.0;

/// The steps of the builtins of this group.
pub(super) fn run_statics_builtin<H: Host>(
    agent: &mut Agent<H>,
    id: StaticsBuiltin,
    _function: ObjectRef,
    this: Value,
    args: &[Value],
    _new_target: Option<ObjectRef>,
) -> Completion<Value> {
    match id {
        StaticsBuiltin::Concat => make_concat(agent, args),
        StaticsBuiltin::Zip => make_zip(agent, args, false),
        StaticsBuiltin::ZipKeyed => make_zip(agent, args, true),
        StaticsBuiltin::Chunks => make_window(agent, this, args, false),
        StaticsBuiltin::Windows => make_window(agent, this, args, true),
    }
}

/// What the state of a helper is, for the functions that dispatch on it.
#[derive(Clone, Copy)]
enum Group {
    Concat,
    Zip,
    Window,
    Ended,
}

/// Run `read` on the state of `helper` through a short borrow; a helper that is no helper of
/// this group is a broken invariant.
fn state<H: Host, T>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    read: impl FnOnce(&mut StaticsState) -> T,
) -> Completion<T> {
    match &mut agent.engine_object_mut(helper)?.kind {
        ObjectKind::IteratorHelper(slots) => match &mut slots.kind {
            HelperKind::Statics(state) => Ok(read(state)),
            _ => Err(agent.fault()),
        },
        _ => Err(agent.fault()),
    }
}

/// [`state`] over the state of `Iterator.concat`.
fn concat<H: Host, T>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    read: impl FnOnce(&mut Concat) -> T,
) -> Completion<T> {
    let answer = state(agent, helper, |state| match state {
        StaticsState::Concat(concat) => Some(read(concat)),
        _ => None,
    })?;
    answer.ok_or_else(|| agent.fault())
}

/// [`state`] over the state of a zip.
fn zip<H: Host, T>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    read: impl FnOnce(&mut Zip) -> T,
) -> Completion<T> {
    let answer = state(agent, helper, |state| match state {
        StaticsState::Zip(zip) => Some(read(zip)),
        _ => None,
    })?;
    answer.ok_or_else(|| agent.fault())
}

/// [`state`] over the state of `chunks` or `windows`.
fn window<H: Host, T>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    read: impl FnOnce(&mut Window) -> T,
) -> Completion<T> {
    let answer = state(agent, helper, |state| match state {
        StaticsState::Window(window) => Some(read(window)),
        _ => None,
    })?;
    answer.ok_or_else(|| agent.fault())
}

fn concat_iterables(state: &mut StaticsState) -> Option<&mut ChargedVec<Iterable>> {
    match state {
        StaticsState::Concat(concat) => Some(&mut concat.iterables),
        _ => None,
    }
}

fn zip_members(state: &mut StaticsState) -> Option<&mut ChargedVec<Member>> {
    match state {
        StaticsState::Zip(zip) => Some(&mut zip.iterators),
        _ => None,
    }
}

fn zip_padding(state: &mut StaticsState) -> Option<&mut ChargedVec<Value>> {
    match state {
        StaticsState::Zip(zip) => Some(&mut zip.padding),
        _ => None,
    }
}

fn zip_keys(state: &mut StaticsState) -> Option<&mut ChargedVec<Key>> {
    match state {
        StaticsState::Zip(zip) => Some(&mut zip.keys),
        _ => None,
    }
}

fn zip_pending(state: &mut StaticsState) -> Option<&mut ChargedVec<Value>> {
    match state {
        StaticsState::Zip(zip) => Some(&mut zip.pending),
        _ => None,
    }
}

fn window_buffer(state: &mut StaticsState) -> Option<&mut ChargedVec<Value>> {
    match state {
        StaticsState::Window(window) => Some(&mut window.buffer),
        _ => None,
    }
}

/// Append `item` to the list `list` selects in the state of `helper`, its room grown first
/// through `Agent::reserve_vec_within` (the growth charged to the memory budget before it is
/// made, the capacity capped at `most` elements). The list is taken out of the record for this
/// call and put back before it answers: no safe point passes between, so the collector never
/// sees the state without it, and `item` needs no kept slot.
fn grow<H: Host, T>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    list: fn(&mut StaticsState) -> Option<&mut ChargedVec<T>>,
    item: T,
    most: usize,
) -> Completion<()> {
    let taken = state(agent, helper, |state| list(state).map(core::mem::take))?;
    let Some(mut taken) = taken else {
        return Err(agent.fault());
    };
    let grown = match agent.reserve_vec_within(&mut taken, 1, most) {
        Ok(()) => taken.push(item).map_err(|_| agent.fault()),
        Err(abrupt) => Err(abrupt),
    };
    let put = state(agent, helper, |state| match list(state) {
        Some(slot) => {
            *slot = taken;
            true
        }
        None => false,
    })?;
    if !put {
        return Err(agent.fault());
    }
    grown
}

/// The group of the state of `helper`.
fn group<H: Host>(agent: &mut Agent<H>, helper: ObjectRef) -> Completion<Group> {
    state(agent, helper, |state| match state {
        StaticsState::Concat(_) => Group::Concat,
        StaticsState::Zip(_) => Group::Zip,
        StaticsState::Window(_) => Group::Window,
        StaticsState::Ended => Group::Ended,
    })
}

/// The end of the closure: the state is dropped, which credits every list it was charged.
fn end<H: Host>(agent: &mut Agent<H>, helper: ObjectRef) -> Completion<()> {
    state(agent, helper, |state| *state = StaticsState::Ended)
}

/// Whether the String `string` is `name`, read without a copy.
fn string_is<H: Host>(agent: &mut Agent<H>, string: StringRef, name: &str) -> Completion<bool> {
    match agent.heap.strings.get(string.handle) {
        Ok(HeapString::Latin1(bytes)) => Ok(bytes
            .iter()
            .map(|&byte| u16::from(byte))
            .eq(name.encode_utf16())),
        Ok(HeapString::Utf16(units)) => Ok(units.iter().copied().eq(name.encode_utf16())),
        Err(_) => Err(agent.fault()),
    }
}

/// IteratorStepValue of `record`, with [[Iterator]] and [[NextMethod]] kept across the call.
fn step_value<H: Host>(
    agent: &mut Agent<H>,
    record: &mut IteratorRecord,
) -> Completion<Option<Value>> {
    let mark = agent.keep(Value::Object(record.iterator));
    agent.keep(record.next_method);
    let stepped = agent.iterator_step_value(record);
    agent.release(mark);
    stepped
}

/// IteratorStep of `record` (`#sec-iteratorstep`) as whether it is done: the value of the
/// result is not read. [[Iterator]] and [[NextMethod]] are kept across the call, the result
/// while "done" is read.
fn step_done<H: Host>(agent: &mut Agent<H>, record: &mut IteratorRecord) -> Completion<bool> {
    let mark = agent.keep(Value::Object(record.iterator));
    agent.keep(record.next_method);
    let done = match agent.iterator_next_with(record, None) {
        Ok(result) => {
            agent.keep(Value::Object(result));
            agent.iterator_complete(result)
        }
        Err(abrupt) => Err(abrupt),
    };
    agent.release(mark);
    done
}

/// IteratorClose of `record` with `completion`, [[Iterator]] kept across `GetMethod` and the
/// call of `return` (the value of `completion` is kept by IteratorClose).
fn close_one<H: Host>(
    agent: &mut Agent<H>,
    record: IteratorRecord,
    completion: Completion<Value>,
) -> Completion<Value> {
    let mark = agent.keep(Value::Object(record.iterator));
    let closed = agent.iterator_close(&record, completion);
    agent.release(mark);
    closed
}

/// IteratorCloseAll ( iterators, completion ) (`#sec-iteratorcloseall`) over the elements of
/// `openIters` of the zip `helper` in reverse order, then over `extra` (the `inputIter` that
/// comes first in the list of `needClosing`). A step is charged for each element, since an
/// iterator without `return` calls nothing. A termination is answered at once: `return` is not
/// called after it. `Agent::iterator_close` answers a termination untouched too, so the guard
/// below changes no `return`; it stands because the step charge of the loop below could end in
/// a termination of another kind and replace the first one.
fn close_all<H: Host>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    extra: Option<IteratorRecord>,
    mut completion: Completion<Value>,
) -> Completion<Value> {
    if let Err(Abrupt::Terminated(_)) = completion {
        return completion;
    }
    let count = zip(agent, helper, |zip| zip.iterators.len())?;
    for index in (0..count).rev() {
        agent.charge_steps(1)?;
        let open = zip(agent, helper, |zip| {
            zip.iterators
                .get(index)
                .filter(|member| member.open)
                .map(|member| member.record)
        })?;
        if let Some(record) = open {
            completion = close_one(agent, record, completion);
        }
    }
    if let Some(record) = extra {
        completion = close_one(agent, record, completion);
    }
    completion
}

/// The abrupt completion `return ? IteratorCloseAll(openIters, abrupt)` answers: `abrupt`, or
/// what a `return` of an iterator threw first, or a termination.
fn close_all_error<H: Host>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    extra: Option<IteratorRecord>,
    abrupt: Abrupt,
) -> Abrupt {
    match close_all(agent, helper, extra, Err(abrupt)) {
        Err(abrupt) => abrupt,
        Ok(_) => agent.fault(),
    }
}

/// CreateArrayFromList (`#sec-createarrayfromlist`) of `count` values `read` answers by index:
/// the values are read from the state one at a time, so the list is not copied. A step per
/// element; no code runs while the array is made.
fn make_array<H: Host>(
    agent: &mut Agent<H>,
    count: usize,
    mut read: impl FnMut(&mut Agent<H>, usize) -> Completion<Value>,
) -> Completion<ObjectRef> {
    let array = agent.array_create(0.0, None)?;
    for index in 0..count {
        agent.charge_steps(1)?;
        let value = read(agent, index)?;
        let Ok(key) = u32::try_from(index) else {
            return Err(agent.fault());
        };
        if !agent.create_data_property(array, Key::Index(key), value)? {
            return Err(agent.fault());
        }
    }
    Ok(array)
}

/// One resumption of the closure of `helper`, a helper of this group, up to its next `Yield` or
/// its end. When the closure ends, by its end or by an abrupt completion, its state is dropped.
pub(super) fn step<H: Host>(agent: &mut Agent<H>, helper: ObjectRef) -> Completion<StepOutcome> {
    let stepped = match group(agent, helper)? {
        Group::Concat => concat_step(agent, helper),
        Group::Zip => zip_step(agent, helper),
        Group::Window => window_step(agent, helper),
        Group::Ended => Ok(StepOutcome::Done),
    };
    if !matches!(stepped, Ok(StepOutcome::Yield(_))) {
        end(agent, helper)?;
    }
    stepped
}

/// IteratorClose of the underlying iterators of `helper` with a normal completion: what the
/// closure does when it is resumed with a return completion at its `Yield`, or what `return`
/// does of a helper that did not start (`#sec-%iteratorhelperprototype%.return`). The state is
/// dropped whatever the closing answers.
pub(super) fn close<H: Host>(agent: &mut Agent<H>, helper: ObjectRef) -> Completion<()> {
    let closed = match group(agent, helper)? {
        // 27.1.3.2.1 step 5.e.v.2: IteratorClose of the inner iterator. A concat that did not
        // start has none: its [[UnderlyingIterators]] is empty.
        Group::Concat => match concat(agent, helper, |concat| concat.inner)? {
            Some(record) => close_one(agent, record, Ok(Value::Undefined)).map(|_| ()),
            None => Ok(()),
        },
        // IteratorZip: IfAbruptCloseIterators(completion, openIters).
        Group::Zip => close_all(agent, helper, None, Ok(Value::Undefined)).map(|_| ()),
        // `chunks` 8.b.iii.2 and `windows` 9.b.iii.2: IfAbruptCloseIterator(completion,
        // iterated); after the last yield the closure has returned and closes nothing.
        Group::Window => {
            let (record, finished) =
                window(agent, helper, |window| (window.iterated, window.finished))?;
            if finished {
                Ok(())
            } else {
                close_one(agent, record, Ok(Value::Undefined)).map(|_| ())
            }
        }
        Group::Ended => Ok(()),
    };
    end(agent, helper)?;
    closed
}

/// Every handle the state of a helper of this group holds.
pub(super) fn trace(state: &StaticsState, mark: &mut Mark) {
    match state {
        StaticsState::Concat(concat) => {
            for iterable in concat.iterables.iter() {
                mark.value(iterable.open_method);
                mark.value(iterable.iterable);
            }
            if let Some(record) = concat.inner {
                trace_record(record, mark);
            }
        }
        StaticsState::Zip(zip) => {
            for member in zip.iterators.iter() {
                trace_record(member.record, mark);
            }
            for &value in zip.padding.iter().chain(zip.pending.iter()) {
                mark.value(value);
            }
            for key in zip.keys.iter() {
                key.trace(mark);
            }
        }
        StaticsState::Window(window) => {
            trace_record(window.iterated, mark);
            for &value in window.buffer.iter() {
                mark.value(value);
            }
        }
        StaticsState::Ended => {}
    }
}

/// The handles of an Iterator Record.
fn trace_record(record: IteratorRecord, mark: &mut Mark) {
    mark.value(Value::Object(record.iterator));
    mark.value(record.next_method);
}

// ---- Iterator.concat ----

/// `Iterator.concat ( ...items )` (`#sec-iterator.concat`).
fn make_concat<H: Host>(agent: &mut Agent<H>, args: &[Value]) -> Completion<Value> {
    // The helper is made first, with no iterables: each Record is put in its state as it is
    // made, where the collector finds it, and the helper is kept until the method returns.
    let helper = agent.make_iterator_helper(HelperKind::Statics(StaticsState::Concat(Concat {
        iterables: ChargedVec::new(),
        next: 0,
        inner: None,
    })))?;
    let mark = agent.keep(Value::Object(helper));
    let listed = list_iterables(agent, helper, args);
    agent.release(mark);
    listed?;
    Ok(Value::Object(helper))
}

/// Steps 1 and 2 of `Iterator.concat`: the list `iterables`, a Record for each of `items`.
fn list_iterables<H: Host>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    items: &[Value],
) -> Completion<()> {
    let Some(symbols) = agent.well_known() else {
        return Err(agent.fault());
    };
    // 2. For each element item of items, do
    for &item in items {
        agent.charge_steps(1)?;
        // a. If item is not an Object, throw a TypeError exception.
        if !matches!(item, Value::Object(_)) {
            return Err(agent.throw_error(ErrorKind::TypeError, "Iterator.concat: not an object"));
        }
        // b. Let method be ? GetMethod(item, %Symbol.iterator%). c. If method is undefined,
        // throw a TypeError exception.
        let Some(method) = agent.get_method(item, Key::Symbol(symbols.iterator))? else {
            return Err(agent.throw_error(
                ErrorKind::TypeError,
                "Iterator.concat: the object is not iterable",
            ));
        };
        // d. Append the Record { [[OpenMethod]]: method, [[Iterable]]: item } to iterables.
        let iterable = Iterable {
            open_method: method,
            iterable: item,
        };
        grow(agent, helper, concat_iterables, iterable, usize::MAX)?;
    }
    Ok(())
}

/// The closure of `Iterator.concat` (step 3) up to its next `Yield`.
fn concat_step<H: Host>(agent: &mut Agent<H>, helper: ObjectRef) -> Completion<StepOutcome> {
    loop {
        agent.charge_steps(1)?;
        let (inner, next) = concat(agent, helper, |concat| (concat.inner, concat.next))?;
        let Some(mut record) = inner else {
            // a. For each Record iterable of iterables, do
            let iterable = concat(agent, helper, |concat| concat.iterables.get(next).copied())?;
            let Some(iterable) = iterable else {
                // 4. Return ReturnCompletion(undefined).
                return Ok(StepOutcome::Done);
            };
            concat(agent, helper, |concat| concat.next = next.saturating_add(1))?;
            let opened = open_iterable(agent, iterable)?;
            concat(agent, helper, |concat| concat.inner = Some(opened))?;
            continue;
        };
        // vi. Repeat, while innerAlive is true: 1. Let innerValue be ? IteratorStepValue(
        // iteratorRecord). 2. If innerValue is done, then set innerAlive to false.
        match step_value(agent, &mut record)? {
            None => concat(agent, helper, |concat| concat.inner = None)?,
            // 3. Else, let completion be Completion(Yield(innerValue)).
            Some(value) => return Ok(StepOutcome::Yield(value)),
        }
    }
}

/// Steps 3.a.i to 3.a.iii of the closure: the iterator of the Record `iterable`, as an
/// Iterator Record. The Record's values are kept across the calls.
fn open_iterable<H: Host>(agent: &mut Agent<H>, iterable: Iterable) -> Completion<IteratorRecord> {
    let mark = agent.keep(iterable.open_method);
    agent.keep(iterable.iterable);
    // i. Let iterator be ? Call(iterable.[[OpenMethod]], iterable.[[Iterable]]).
    let opened = match agent.call_value(iterable.open_method, iterable.iterable, &[]) {
        // ii. If iterator is not an Object, throw a TypeError exception. iii. Let
        // iteratorRecord be ? GetIteratorDirect(iterator).
        Ok(Value::Object(iterator)) => agent.get_iterator_direct(iterator),
        Ok(_) => Err(agent.throw_error(
            ErrorKind::TypeError,
            "Iterator.concat: the iterator is not an object",
        )),
        Err(abrupt) => Err(abrupt),
    };
    agent.release(mark);
    opened
}

// ---- Iterator.zip and Iterator.zipKeyed ----

/// `Iterator.zip ( iterables [ , options ] )` (`#sec-iterator.zip`) and `Iterator.zipKeyed (
/// iterables [ , options ] )` (`#sec-iterator.zipkeyed`) up to IteratorZip, which is the
/// helper they answer.
fn make_zip<H: Host>(agent: &mut Agent<H>, args: &[Value], keyed: bool) -> Completion<Value> {
    let iterables = args.first().copied().unwrap_or(Value::Undefined);
    let options = args.get(1).copied().unwrap_or(Value::Undefined);
    // 1. If iterables is not an Object, throw a TypeError exception.
    let Value::Object(iterables) = iterables else {
        return Err(agent.throw_error(
            ErrorKind::TypeError,
            "the iterables of a zip must be an object",
        ));
    };
    // 2. Set options to ? GetOptionsObject(options).
    let options = options_object(agent, options)?;
    // 3. Let mode be ? GetStringOption(options, "mode", reject, « "shortest", "longest",
    // "strict" », "shortest").
    let mode = read_mode(agent, options)?;
    // 4. Let paddingOption be undefined. 5. If mode is "longest", then set paddingOption to ?
    // Get(options, "padding"); if it is not undefined and not an Object, throw a TypeError.
    let padding_option = read_padding(agent, options, mode)?;
    // The helper is made first, with no iterators (see [`make_concat`]), and kept with the
    // padding option, which only this frame holds, until the iterators are all opened.
    let helper = agent.make_iterator_helper(HelperKind::Statics(StaticsState::Zip(Zip::new(
        mode, keyed,
    ))))?;
    let mark = agent.keep(Value::Object(helper));
    agent.keep(padding_option);
    let filled = if keyed {
        collect_keyed(agent, helper, iterables, padding_option)
    } else {
        collect_iterables(agent, helper, iterables, padding_option)
    };
    agent.release(mark);
    filled?;
    Ok(Value::Object(helper))
}

/// GetOptionsObject ( options ) (`#sec-getoptionsobject`): `None` for undefined, an empty
/// object with no properties that nothing reads.
fn options_object<H: Host>(agent: &mut Agent<H>, options: Value) -> Completion<Option<ObjectRef>> {
    match options {
        Value::Undefined => Ok(None),
        Value::Object(object) => Ok(Some(object)),
        _ => Err(agent.throw_error(ErrorKind::TypeError, "the options must be an object")),
    }
}

/// GetStringOption ( options, "mode", reject, « "shortest", "longest", "strict" », "shortest" )
/// (`#sec-getstringoption`, `#sec-validatestringoption`).
fn read_mode<H: Host>(agent: &mut Agent<H>, options: Option<ObjectRef>) -> Completion<ZipMode> {
    let Some(options) = options else {
        return Ok(ZipMode::Shortest);
    };
    let key = agent.name_key("mode")?;
    match agent.get(options, key)? {
        Value::Undefined => Ok(ZipMode::Shortest),
        Value::String(text) => {
            for (name, mode) in [
                ("shortest", ZipMode::Shortest),
                ("longest", ZipMode::Longest),
                ("strict", ZipMode::Strict),
            ] {
                if string_is(agent, text, name)? {
                    return Ok(mode);
                }
            }
            Err(agent.throw_error(
                ErrorKind::TypeError,
                "the mode must be \"shortest\", \"longest\" or \"strict\"",
            ))
        }
        _ => Err(agent.throw_error(ErrorKind::TypeError, "the mode must be a string")),
    }
}

/// Steps 4 and 5 of the zips: the padding option, read only in the mode "longest"; it is
/// undefined or an Object.
fn read_padding<H: Host>(
    agent: &mut Agent<H>,
    options: Option<ObjectRef>,
    mode: ZipMode,
) -> Completion<Value> {
    let (ZipMode::Longest, Some(options)) = (mode, options) else {
        return Ok(Value::Undefined);
    };
    let key = agent.name_key("padding")?;
    match agent.get(options, key)? {
        padding @ (Value::Undefined | Value::Object(_)) => Ok(padding),
        _ => Err(agent.throw_error(
            ErrorKind::TypeError,
            "the padding must be an object or undefined",
        )),
    }
}

/// Steps 8 to 13 of `Iterator.zip`: open the iterators of `iterables`, then the padding.
fn collect_iterables<H: Host>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    iterables: ObjectRef,
    padding_option: Value,
) -> Completion<()> {
    // 8. Let inputIter be ? GetIterator(iterables, sync).
    let input = agent.get_iterator(Value::Object(iterables))?;
    let mark = agent.keep(Value::Object(input.iterator));
    agent.keep(input.next_method);
    let opened = open_all(agent, helper, input);
    agent.release(mark);
    opened?;
    zip_pad(agent, helper, padding_option)
}

/// Steps 9 and 10 of `Iterator.zip`: the iterators `iters`. `input` is kept by the caller.
fn open_all<H: Host>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    mut input: IteratorRecord,
) -> Completion<()> {
    // 10. Repeat, while next is not done,
    loop {
        agent.charge_steps(1)?;
        // a. Set next to Completion(IteratorStepValue(inputIter)). b. IfAbruptCloseIterators(
        // next, iters).
        let next = match agent.iterator_step_value(&mut input) {
            Ok(next) => next,
            Err(abrupt) => return Err(close_all_error(agent, helper, None, abrupt)),
        };
        // c. If next is not done, then
        let Some(next) = next else {
            return Ok(());
        };
        // i. Let iter be Completion(GetIteratorFlattenable(next, reject-primitives)). ii. Let
        // needClosing be the list-concatenation of « inputIter » and iters. iii.
        // IfAbruptCloseIterators(iter, needClosing).
        let mark = agent.keep(next);
        let flattened = agent.get_iterator_flattenable(next, PrimitiveHandling::RejectPrimitives);
        agent.release(mark);
        let record = match flattened {
            Ok(record) => record,
            Err(abrupt) => return Err(close_all_error(agent, helper, Some(input), abrupt)),
        };
        // iv. Append iter to iters.
        push_member(agent, helper, record)?;
    }
}

/// Append the Iterator Record `record` to `iters` (and `openIters`) of the zip `helper`.
fn push_member<H: Host>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    record: IteratorRecord,
) -> Completion<()> {
    let member = Member {
        record,
        live: true,
        open: true,
    };
    grow(agent, helper, zip_members, member, usize::MAX)
}

/// Steps 11 to 13 of `Iterator.zip` (the same steps of `Iterator.zipKeyed` read the padding
/// by key, [`pad_keyed`]): the list `padding` in the mode "longest".
fn zip_pad<H: Host>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    padding_option: Value,
) -> Completion<()> {
    let (mode, count) = zip(agent, helper, |zip| (zip.mode, zip.iterators.len()))?;
    // 12. If mode is "longest", then
    if mode != ZipMode::Longest {
        return Ok(());
    }
    // a. If paddingOption is undefined, then repeat iterCount times: append undefined.
    if !matches!(padding_option, Value::Object(_)) {
        return pad_with_undefined(agent, helper, count);
    }
    // b. Else, let paddingIter be Completion(GetIterator(paddingOption, sync)). ii.
    // IfAbruptCloseIterators(paddingIter, iters).
    let mut padding_iter = match agent.get_iterator(padding_option) {
        Ok(record) => record,
        Err(abrupt) => return Err(close_all_error(agent, helper, None, abrupt)),
    };
    let mark = agent.keep(Value::Object(padding_iter.iterator));
    agent.keep(padding_iter.next_method);
    let filled = fill_padding(agent, helper, &mut padding_iter, count);
    agent.release(mark);
    filled
}

/// `count` times undefined appended to `padding`.
fn pad_with_undefined<H: Host>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    count: usize,
) -> Completion<()> {
    for _ in 0..count {
        agent.charge_steps(1)?;
        grow(agent, helper, zip_padding, Value::Undefined, usize::MAX)?;
    }
    Ok(())
}

/// Steps 12.b.iii to 12.b.v of `Iterator.zip`: `count` values of `padding_iter` (its handles
/// kept by the caller) appended to `padding`, undefined once it is done, and the iterator
/// closed when it is not.
fn fill_padding<H: Host>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    padding_iter: &mut IteratorRecord,
    count: usize,
) -> Completion<()> {
    // iii. Let usingIterator be true. iv. Repeat iterCount times:
    let mut using = true;
    for _ in 0..count {
        agent.charge_steps(1)?;
        let mut item = Value::Undefined;
        if using {
            // 1. If usingIterator is true, then a. Set next to Completion(IteratorStepValue(
            // paddingIter)). b. IfAbruptCloseIterators(next, iters). c. If next is done, then
            // set usingIterator to false. d. Else, append next to padding.
            match agent.iterator_step_value(padding_iter) {
                Err(abrupt) => return Err(close_all_error(agent, helper, None, abrupt)),
                Ok(None) => using = false,
                Ok(Some(value)) => item = value,
            }
        }
        // 2. If usingIterator is false, append undefined to padding.
        grow(agent, helper, zip_padding, item, usize::MAX)?;
    }
    // v. If usingIterator is true, then let completion be Completion(IteratorClose(paddingIter,
    // NormalCompletion(unused))) and IfAbruptCloseIterators(completion, iters).
    if using && let Err(abrupt) = agent.iterator_close(padding_iter, Ok(Value::Undefined)) {
        return Err(close_all_error(agent, helper, None, abrupt));
    }
    Ok(())
}

/// Steps 8 to 13 of `Iterator.zipKeyed`: the iterators of the enumerable own properties of
/// `iterables` that are not undefined, their keys, then the padding.
fn collect_keyed<H: Host>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    iterables: ObjectRef,
    padding_option: Value,
) -> Completion<()> {
    // 8. Let allKeys be ? iterables.[[OwnPropertyKeys]](): the list is charged and its keys are
    // kept while the loop runs, which calls into script through a Proxy or a getter.
    agent.with_held_own_keys(iterables, |agent, keys| {
        open_keyed(agent, helper, iterables, keys)
    })?;
    pad_keyed(agent, helper, padding_option)
}

/// Steps 10 and 11 of `Iterator.zipKeyed`: for each key, [[GetOwnProperty]], Get and
/// GetIteratorFlattenable.
fn open_keyed<H: Host>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    iterables: ObjectRef,
    all_keys: &[Key],
) -> Completion<()> {
    // 11. For each element key of allKeys, do
    for &key in all_keys {
        agent.charge_steps(1)?;
        // a. Let propertyDesc be Completion(iterables.[[GetOwnProperty]](key)). b.
        // IfAbruptCloseIterators(propertyDesc, iters).
        let descriptor = match agent.get_own_property(iterables, key) {
            Ok(descriptor) => descriptor,
            Err(abrupt) => return Err(close_all_error(agent, helper, None, abrupt)),
        };
        // c. If propertyDesc is not undefined and propertyDesc.[[Enumerable]] is true, then
        if !descriptor.is_some_and(|descriptor| descriptor.enumerable) {
            continue;
        }
        // i. Let value be Completion(Get(iterables, key)). ii. IfAbruptCloseIterators(value,
        // iters).
        let value = match agent.get(iterables, key) {
            Ok(value) => value,
            Err(abrupt) => return Err(close_all_error(agent, helper, None, abrupt)),
        };
        // iii. If value is not undefined, then
        if matches!(value, Value::Undefined) {
            continue;
        }
        // 1. Append key to keys. 2. Let iter be Completion(GetIteratorFlattenable(value,
        // reject-primitives)). 3. IfAbruptCloseIterators(iter, iters). 4. Append iter to iters.
        // The key is appended with the iterator: the list of keys and the list of iterators
        // have the same length whenever a script can look.
        let mark = agent.keep(value);
        let flattened = agent.get_iterator_flattenable(value, PrimitiveHandling::RejectPrimitives);
        agent.release(mark);
        let record = match flattened {
            Ok(record) => record,
            Err(abrupt) => return Err(close_all_error(agent, helper, None, abrupt)),
        };
        push_member(agent, helper, record)?;
        grow(agent, helper, zip_keys, key, usize::MAX)?;
    }
    Ok(())
}

/// Steps 13 and 14 of `Iterator.zipKeyed`: the list `padding` in the mode "longest", the
/// value of each key of `keys` in `paddingOption`.
fn pad_keyed<H: Host>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    padding_option: Value,
) -> Completion<()> {
    let (mode, count) = zip(agent, helper, |zip| (zip.mode, zip.iterators.len()))?;
    // 14. If mode is "longest", then
    if mode != ZipMode::Longest {
        return Ok(());
    }
    // a. If paddingOption is undefined, then repeat iterCount times: append undefined.
    let Value::Object(padding_object) = padding_option else {
        return pad_with_undefined(agent, helper, count);
    };
    // b. Else, for each element key of keys, do i. Let value be Completion(Get(paddingOption,
    // key)). ii. IfAbruptCloseIterators(value, iters). iii. Append value to padding.
    for index in 0..count {
        agent.charge_steps(1)?;
        let key = zip(agent, helper, |zip| zip.keys.get(index).copied())?;
        let Some(key) = key else {
            return Err(agent.fault());
        };
        let value = match agent.get(padding_object, key) {
            Ok(value) => value,
            Err(abrupt) => return Err(close_all_error(agent, helper, None, abrupt)),
        };
        grow(agent, helper, zip_padding, value, usize::MAX)?;
    }
    Ok(())
}

/// What a zip does with the iterator it just stepped.
enum Round {
    /// The value of the iterator for this round.
    Value(Value),
    /// The iterator is done and the zip goes on: it answers its padding from now on.
    Padding,
    /// The zip ends.
    End,
}

/// The closure of IteratorZip (`#sec-iteratorzip`): one round, up to its `Yield`.
fn zip_step<H: Host>(agent: &mut Agent<H>, helper: ObjectRef) -> Completion<StepOutcome> {
    let (count, keyed) = zip(agent, helper, |zip| (zip.iterators.len(), zip.keyed))?;
    // 1. If iterCount = 0, return ReturnCompletion(undefined).
    if count == 0 {
        return Ok(StepOutcome::Done);
    }
    // 2.a. Let results be a new empty List.
    zip(agent, helper, |zip| zip.pending.truncate(0))?;
    // 2.c. For each integer i such that 0 ≤ i < iterCount, in ascending order, do
    for index in 0..count {
        // One step per underlying iterator, before its call.
        agent.charge_steps(1)?;
        let member = zip(agent, helper, |zip| zip.iterators.get(index).copied())?;
        let Some(member) = member else {
            return Err(agent.fault());
        };
        let result = if member.live {
            match zip_member(agent, helper, index, member)? {
                Round::Value(value) => value,
                Round::Padding => zip_padding_of(agent, helper, index)?,
                Round::End => return Ok(StepOutcome::Done),
            }
        } else {
            // i. If iter is null, then let result be padding[i].
            zip_padding_of(agent, helper, index)?
        };
        // 2.c.vi. Append result to results. The state holds it from here on.
        grow(agent, helper, zip_pending, result, usize::MAX)?;
    }
    // 2.d. Set results to finishResults(results).
    let results = if keyed {
        keyed_results(agent, helper, count)?
    } else {
        make_array(agent, count, |agent, index| {
            pending_value(agent, helper, index)
        })?
    };
    // 2.e. Let completion be Completion(Yield(results)).
    Ok(StepOutcome::Yield(Value::Object(results)))
}

/// The value `results[index]` of the round in progress.
fn pending_value<H: Host>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    index: usize,
) -> Completion<Value> {
    let value = zip(agent, helper, |zip| zip.pending.get(index).copied())?;
    value.ok_or_else(|| agent.fault())
}

/// `padding[index]`.
fn zip_padding_of<H: Host>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    index: usize,
) -> Completion<Value> {
    let value = zip(agent, helper, |zip| zip.padding.get(index).copied())?;
    value.ok_or_else(|| agent.fault())
}

/// Set `open` of the member `index` of the zip `helper`: false removes it from `openIters`.
fn set_open<H: Host>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    index: usize,
    open: bool,
) -> Completion<()> {
    zip(agent, helper, |zip| {
        if let Some(member) = zip.iterators.get_mut(index) {
            member.open = open;
        }
    })
}

/// The steps of IteratorZip for the live iterator `member` at `index`: 2.c.ii.
fn zip_member<H: Host>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    index: usize,
    member: Member,
) -> Completion<Round> {
    let mut record = member.record;
    // ii. Let result be Completion(IteratorStepValue(iter)). 1. If result is an abrupt
    // completion, then a. Remove iter from openIters. b. Return ? IteratorCloseAll(openIters,
    // result).
    match step_value(agent, &mut record) {
        Ok(Some(value)) => return Ok(Round::Value(value)),
        Ok(None) => {}
        Err(abrupt) => {
            set_open(agent, helper, index, false)?;
            return Err(close_all_error(agent, helper, None, abrupt));
        }
    }
    // 3. If result is done, then a. Remove iter from openIters.
    set_open(agent, helper, index, false)?;
    let mode = zip(agent, helper, |zip| zip.mode)?;
    match mode {
        // b. If mode is "shortest", then return ? IteratorCloseAll(openIters,
        // ReturnCompletion(undefined)).
        ZipMode::Shortest => {
            close_all(agent, helper, None, Ok(Value::Undefined))?;
            Ok(Round::End)
        }
        // c. Else if mode is "strict", then
        ZipMode::Strict => {
            strict_end(agent, helper, index)?;
            Ok(Round::End)
        }
        // d. Else, assert mode is "longest". i. If openIters is empty, return
        // ReturnCompletion(undefined). ii. Set iters[i] to null. iii. Set result to padding[i].
        ZipMode::Longest => {
            let open = zip(agent, helper, |zip| {
                zip.iterators.iter().any(|member| member.open)
            })?;
            if !open {
                return Ok(Round::End);
            }
            zip(agent, helper, |zip| {
                if let Some(member) = zip.iterators.get_mut(index) {
                    member.live = false;
                }
            })?;
            Ok(Round::Padding)
        }
    }
}

/// The `TypeError` of a strict zip whose iterators do not end together.
fn strict_mismatch<H: Host>(agent: &mut Agent<H>) -> Abrupt {
    agent.throw_error(
        ErrorKind::TypeError,
        "the iterators of a strict zip did not end together",
    )
}

/// Step 2.c.ii.3.c of IteratorZip, the iterator `index` of a strict zip being done.
fn strict_end<H: Host>(agent: &mut Agent<H>, helper: ObjectRef, index: usize) -> Completion<()> {
    // i. If i ≠ 0, then return ? IteratorCloseAll(openIters, ThrowCompletion(a newly created
    // TypeError object)).
    if index != 0 {
        let error = strict_mismatch(agent);
        return Err(close_all_error(agent, helper, None, error));
    }
    let count = zip(agent, helper, |zip| zip.iterators.len())?;
    // ii. For each integer k such that 1 ≤ k < iterCount, in ascending order, do
    for other in 1..count {
        agent.charge_steps(1)?;
        let member = zip(agent, helper, |zip| zip.iterators.get(other).copied())?;
        let Some(member) = member else {
            return Err(agent.fault());
        };
        // 2. Let open be Completion(IteratorStep(iters[k])). 3. If open is an abrupt
        // completion, then remove iters[k] from openIters and return ?
        // IteratorCloseAll(openIters, open).
        let mut record = member.record;
        match step_done(agent, &mut record) {
            Err(abrupt) => {
                set_open(agent, helper, other, false)?;
                return Err(close_all_error(agent, helper, None, abrupt));
            }
            // 5. If open is done, then remove iters[k] from openIters.
            Ok(true) => set_open(agent, helper, other, false)?,
            // 6. Else, return ? IteratorCloseAll(openIters, ThrowCompletion(a newly created
            // TypeError object)).
            Ok(false) => {
                let error = strict_mismatch(agent);
                return Err(close_all_error(agent, helper, None, error));
            }
        }
    }
    // iii. Return ReturnCompletion(undefined).
    Ok(())
}

/// finishResults of `Iterator.zipKeyed` (step 16): an object with a null prototype that has
/// `results[i]` as the value of `keys[i]` for each integer i from 0 to `count`.
fn keyed_results<H: Host>(
    agent: &mut Agent<H>,
    helper: ObjectRef,
    count: usize,
) -> Completion<ObjectRef> {
    let object = agent.ordinary_object_create(None, OrdinaryData::Plain)?;
    for index in 0..count {
        agent.charge_steps(1)?;
        let entry = zip(agent, helper, |zip| {
            zip.keys
                .get(index)
                .copied()
                .zip(zip.pending.get(index).copied())
        })?;
        let Some((key, value)) = entry else {
            return Err(agent.fault());
        };
        agent.create_data_property_or_throw(object, key, value)?;
    }
    Ok(object)
}

// ---- Iterator.prototype.chunks and Iterator.prototype.windows ----

/// The size `chunkSize` or `windowSize` names, or the error kind and message of the
/// validation that refuses it: a value that is not an integral Number is a `TypeError`, one
/// outside 1 to 2^32 - 1 a `RangeError`.
fn window_size(size: Value) -> Result<usize, (ErrorKind, &'static str)> {
    let Value::Number(number) = size else {
        return Err((ErrorKind::TypeError, "the size must be an integral Number"));
    };
    if !number.is_finite() || fmath::trunc(number) != number {
        return Err((ErrorKind::TypeError, "the size must be an integral Number"));
    }
    if !(1.0..=MAX_SIZE).contains(&number) {
        return Err((
            ErrorKind::RangeError,
            "the size must be from 1 to 4294967295",
        ));
    }
    Ok(number as usize)
}

/// `Iterator.prototype.chunks ( chunkSize )` (`#sec-iterator.prototype.chunks`) and
/// `Iterator.prototype.windows ( windowSize [ , undersized ] )`
/// (`#sec-iterator.prototype.windows`), by `sliding`.
fn make_window<H: Host>(
    agent: &mut Agent<H>,
    this: Value,
    args: &[Value],
    sliding: bool,
) -> Completion<Value> {
    // 1. Let obj be the this value. 2. If obj is not an Object, throw a TypeError exception.
    let Value::Object(object) = this else {
        return Err(agent.throw_error(
            ErrorKind::TypeError,
            "the this value of chunks and windows must be an object",
        ));
    };
    // 3. Let iterated be the Iterator Record { [[Iterator]]: obj, [[NextMethod]]: undefined,
    // [[Done]]: false }.
    let iterated = IteratorRecord {
        iterator: object,
        next_method: Value::Undefined,
        done: false,
    };
    // 4. If the size is not an integral Number, then ... 5. If it is not in the inclusive
    // interval from 1 to 2^32 - 1, then let error be ThrowCompletion(a newly created
    // TypeError or RangeError object) and return ? IteratorClose(iterated, error).
    let size = match window_size(args.first().copied().unwrap_or(Value::Undefined)) {
        Ok(size) => size,
        Err((kind, message)) => {
            let error = agent.throw_error(kind, message);
            return refuse(agent, iterated, error);
        }
    };
    // `windows` 6. If undersized is undefined, set undersized to "only-full". 7. If undersized
    // is neither "only-full" nor "allow-partial", then let error be ThrowCompletion(a newly
    // created TypeError object) and return ? IteratorClose(iterated, error).
    let mut allow_partial = false;
    if sliding {
        allow_partial = match args.get(1).copied().unwrap_or(Value::Undefined) {
            Value::Undefined => false,
            Value::String(text) if string_is(agent, text, "only-full")? => false,
            Value::String(text) if string_is(agent, text, "allow-partial")? => true,
            _ => {
                let error = agent.throw_error(
                    ErrorKind::TypeError,
                    "undersized must be \"only-full\" or \"allow-partial\"",
                );
                return refuse(agent, iterated, error);
            }
        };
    }
    // 6. Set iterated to ? GetIteratorDirect(obj).
    let iterated = agent.get_iterator_direct(object)?;
    // The record names handles only the new helper holds: no safe point passes before it does.
    let helper = agent.make_iterator_helper(HelperKind::Statics(StaticsState::Window(Window {
        iterated,
        size,
        sliding,
        allow_partial,
        buffer: ChargedVec::new(),
        start: 0,
        finished: false,
    })))?;
    Ok(Value::Object(helper))
}

/// `return ? IteratorClose(iterated, error)` for a throw completion `error`: `return` is
/// called, and what the method throws is `error`, whatever `return` does.
fn refuse<H: Host>(
    agent: &mut Agent<H>,
    iterated: IteratorRecord,
    error: Abrupt,
) -> Completion<Value> {
    match close_one(agent, iterated, Err(error)) {
        Err(abrupt) => Err(abrupt),
        Ok(_) => Err(agent.fault()),
    }
}

/// The closure of `chunks` (step 8) and of `windows` (step 9): up to its next `Yield`.
fn window_step<H: Host>(agent: &mut Agent<H>, helper: ObjectRef) -> Completion<StepOutcome> {
    loop {
        agent.charge_steps(1)?;
        let (mut record, finished, size, sliding, allow_partial, length) =
            window(agent, helper, |window| {
                (
                    window.iterated,
                    window.finished,
                    window.size,
                    window.sliding,
                    window.allow_partial,
                    window.buffer.len(),
                )
            })?;
        // The last yield was the closure's: it returns.
        if finished {
            return Ok(StepOutcome::Done);
        }
        // a. Let value be ? IteratorStepValue(iterated).
        let Some(value) = step_value(agent, &mut record)? else {
            // b. If value is done, then: for `chunks` if buffer is not empty, for `windows` if
            // undersized is "allow-partial", buffer is not empty and its length is less than
            // windowSize, perform Completion(Yield(CreateArrayFromList(buffer))). Return
            // ReturnCompletion(undefined).
            let partial = length > 0 && (!sliding || (allow_partial && length < size));
            if !partial {
                return Ok(StepOutcome::Done);
            }
            window(agent, helper, |window| window.finished = true)?;
            let array = window_array(agent, helper)?;
            return Ok(StepOutcome::Yield(Value::Object(array)));
        };
        if sliding && length == size {
            // `windows`: remove the first element from buffer, append value to buffer: the
            // first value's place takes the value and the ring moves on by one.
            window(agent, helper, |window| {
                let first = window.start;
                if let Some(slot) = window.buffer.get_mut(first) {
                    *slot = value;
                }
                window.start = if first.saturating_add(1) >= window.size {
                    0
                } else {
                    first.saturating_add(1)
                };
            })?;
        } else {
            // Append value to buffer, in room charged to the memory budget before it is made.
            grow(agent, helper, window_buffer, value, size)?;
        }
        let length = window(agent, helper, |window| window.buffer.len())?;
        // If the number of elements in buffer is the size, yield it.
        if length == size {
            let array = window_array(agent, helper)?;
            if !sliding {
                // `chunks`: set buffer to a new empty List.
                window(agent, helper, |window| window.buffer.truncate(0))?;
            }
            return Ok(StepOutcome::Yield(Value::Object(array)));
        }
    }
}

/// CreateArrayFromList(buffer) for the buffer of `chunks` or `windows`, in the order of its
/// ring.
fn window_array<H: Host>(agent: &mut Agent<H>, helper: ObjectRef) -> Completion<ObjectRef> {
    let length = window(agent, helper, |window| window.buffer.len())?;
    make_array(agent, length, |agent, index| {
        let value = window(agent, helper, |window| {
            window
                .start
                .checked_add(index)
                .and_then(|at| at.checked_rem(length))
                .and_then(|at| window.buffer.get(at).copied())
        })?;
        value.ok_or_else(|| agent.fault())
    })
}
