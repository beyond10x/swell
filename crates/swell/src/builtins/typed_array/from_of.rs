//! `%TypedArray%.from ( source [ , mapper [ , thisArg ] ] )` and `%TypedArray%.of ( ...items )`
//! (ECMA-262 23.2.2.1 and 23.2.2.2, `#sec-%typedarray%.from` and `#sec-%typedarray%.of`): the
//! statics every concrete constructor inherits. Written by `story:typed-array-from-and-of`; the
//! functions are installed on `%TypedArray%` by [`install`], after the constructors' statics.
//!
//! The pinned clause makes each element with TypedArraySetElement (`#sec-typedarraysetelement`)
//! on the new typed array, which converts the value and writes it only when the index is valid
//! then, so a mapper or a `valueOf` that detaches or shrinks the buffer leaves the rest of the
//! loop writing nothing and reading no byte outside the buffer.
//!
//! The design is `docs/design/engine.md`, decision 3: the method of `@@iterator`, the
//! Iterator Record's [[Iterator]] and [[NextMethod]], the values of the list, the array-like
//! object, the new typed array and a mapped value are kept on the agent's kept stack until the
//! builtin returns, on every way out; the list of values is room of the kept stack charged by its
//! capacity before it grows (`Agent::reserve_kept`). The mapper, its this value and `source` are
//! held by the activation of the builtin. Each loop charges one step per element before its
//! work. The kept stack grows only in room charged by its capacity: the room is reserved with
//! `Agent::reserve_kept`, and the growth that a call of `next` makes by pushing into a full stack
//! is charged after the call (`Agent::charge_kept_capacity`, with [`LIST_MARGIN`]).
//!
//! Two keeps hold no test, because no safe point lies where they stand: the iterator method is
//! the callee of the activation of its one call, `get_iterator_from_method`, which is the first
//! code that runs after it is kept, and the mapped value is `this` of the activation of each
//! conversion call (`valueOf`, `toString`) that is the only code that runs while it is kept;
//! `trace_roots` marks the callee and `this` of every activation, so the root that holds the
//! value at every safe point is the activation, and each keep stands for the day a safe point
//! moves.

use crate::builtins::object::argument;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host, Termination};
use crate::object::builtin_function::{BuiltinId, KeptRoom};
use crate::object::property::Key;
use crate::realm::intrinsics::Making;
use crate::value::{ObjectRef, Value};

use super::TypedArrayBuiltin;

/// The builtins of this file, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FromOfBuiltin {
    /// `%TypedArray%.from ( source [ , mapper [ , thisArg ] ] )` (23.2.2.1).
    From,
    /// `%TypedArray%.of ( ...items )` (23.2.2.2).
    Of,
}

/// The room the list of `from` leaves free above its last value, for what the call of `next` keeps
/// there while it runs, so that the stack does not grow inside the call.
///
/// What a call keeps there is one slot for each step the call is inside of that keeps its
/// receiver with `Agent::keep`, which pushes and reserves nothing (the nested builtins such as
/// `Array.prototype.forEach`, `run_array_iteration_builtin`, and the interpreter's property
/// reads and calls, `interp/dispatch.rs`): a usual `next` keeps a handful, a `next` that
/// recurses through `'x'.replace('x', ...)` keeps a few more for each level (a builtin that holds a
/// room of its own, as `forEach` does, is charged for its growth by that room, which gives the
/// capacity back when it ends), and no number bounds it
/// (`Limits::reentry_depth` bounds the builtins' re-entries, 256 in the host of the tests, and
/// each level keeps one or more). A call that keeps more than the margin pushes into a full
/// stack, which grows by doubling and charges nothing. That growth is charged all the same:
/// [`Agent::charge_kept_capacity`] runs after every call of `next` and charges the room the
/// slots the stack holds beyond what the room has paid for. No answer changes with the value of
/// the margin: it moves the charge of a growth to before the call, where a usual `next` leaves
/// it, and the capacity read after the call finds nothing left to pay.
const LIST_MARGIN: usize = 64;

#[cfg(test)]
std::thread_local! {
    /// The slots [`Agent::charge_kept_capacity`] charged in this thread, for the library test that
    /// holds its call in the loop of `from`: the nested calls that grow the stack charge their own
    /// rooms while they run, so no memory budget tells the call from its absence.
    pub(crate) static CAUGHT_UP_SLOTS: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
}

/// The mapper of `from` when mapping is true, and its this value; both are held by the
/// activation of `from`.
#[derive(Clone, Copy)]
struct Mapping {
    mapper: Option<Value>,
    this_arg: Value,
}

impl<H: Host> Agent<H> {
    /// The steps of the builtin `id` of this file. What the steps keep, and the room the list of
    /// `from` grew, are ended on every way out.
    pub(crate) fn run_from_of_builtin(
        &mut self,
        id: FromOfBuiltin,
        this: Value,
        args: &[Value],
        _new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        self.with_kept_room(|agent, room| match id {
            FromOfBuiltin::From => agent.typed_array_from(this, args, room),
            FromOfBuiltin::Of => agent.typed_array_of(this, args, room),
        })
    }

    /// Steps 1 and 2 of `from` and 2 and 3 of `of`: the this value, when it is a constructor.
    fn typed_array_static_constructor(
        &mut self,
        this: Value,
        message: &'static str,
    ) -> Completion<ObjectRef> {
        match this {
            Value::Object(constructor) if self.is_constructor(this)? => Ok(constructor),
            _ => Err(self.throw_error(ErrorKind::TypeError, message)),
        }
    }

    /// Charge `room` for the slots the kept stack holds beyond what the room has paid for: its
    /// capacity when the room was taken, and the slots its charge covers. A push of `keep` into
    /// a full stack grows it by doubling and charges nothing; a call that runs script can do
    /// that, and the list of `from` would then grow into room that no budget saw. Over the
    /// budget the run ends in `Terminated(MemoryBudget)`; the room, when it ends, gives the
    /// capacity back and the charge is credited.
    fn charge_kept_capacity(&mut self, room: &mut KeptRoom) -> Completion<()> {
        let slot = u64::try_from(size_of::<Value>()).unwrap_or(u64::MAX);
        let paid = room.capacity.saturating_add(
            usize::try_from(room.charge.bytes() / slot.max(1)).unwrap_or(usize::MAX),
        );
        let Some(slots) = self.kept.capacity().checked_sub(paid).filter(|&s| s > 0) else {
            return Ok(());
        };
        let bytes = u64::try_from(slots)
            .unwrap_or(u64::MAX)
            .saturating_mul(slot);
        if room.charge.grow(&mut self.heap.accounting, bytes).is_err() {
            return Err(self.terminate(Termination::MemoryBudget));
        }
        #[cfg(test)]
        CAUGHT_UP_SLOTS.with(|count| count.set(count.get() + slots));
        Ok(())
    }

    /// `%TypedArray%.from ( source [ , mapper [ , thisArg ] ] )` (`#sec-%typedarray%.from`).
    fn typed_array_from(
        &mut self,
        this: Value,
        args: &[Value],
        room: &mut KeptRoom,
    ) -> Completion<Value> {
        let source = argument(args, 0);
        // 1. Let ctor be the this value. 2. If IsConstructor(ctor) is false, throw a TypeError
        // exception.
        let constructor = self
            .typed_array_static_constructor(this, "%TypedArray%.from: this is not a constructor")?;
        // 3. If mapper is undefined, then let mapping be false. 4. Else, if IsCallable(mapper) is
        // false, throw a TypeError exception; let mapping be true.
        let mapper = match argument(args, 1) {
            Value::Undefined => None,
            mapper if self.is_callable(mapper)? => Some(mapper),
            _ => {
                return Err(self.throw_error(
                    ErrorKind::TypeError,
                    "%TypedArray%.from: the mapper is not a function",
                ));
            }
        };
        let mapping = Mapping {
            mapper,
            this_arg: argument(args, 2),
        };
        // 5. Let usingIterator be ? GetMethod(source, %Symbol.iterator%).
        let Some(symbols) = self.well_known() else {
            return Err(self.fault());
        };
        match self.get_method(source, Key::Symbol(symbols.iterator))? {
            // 6. If usingIterator is not undefined, then
            Some(method) => {
                self.keep(method);
                self.typed_array_from_iterable(constructor, source, method, mapping, room)
            }
            // 7. NOTE: source is not an iterable object, so assume it is already an array-like
            // object.
            None => self.typed_array_from_array_like(constructor, source, mapping, room),
        }
    }

    /// Step 6 of `from`: the iterable path.
    fn typed_array_from_iterable(
        &mut self,
        constructor: ObjectRef,
        source: Value,
        method: Value,
        mapping: Mapping,
        room: &mut KeptRoom,
    ) -> Completion<Value> {
        // 6.a. Let values be ? IteratorToList(? GetIteratorFromMethod(source, usingIterator)).
        // The values are the slots of the kept stack from `start`, in room charged by `room`.
        // Nothing closes the iterator when `next` throws: IteratorToList only steps it.
        let mut record = self.get_iterator_from_method(source, method)?;
        self.keep(Value::Object(record.iterator));
        self.keep(record.next_method);
        let start = self.kept.len();
        loop {
            self.charge_steps(1)?;
            let stepped = self.iterator_step_value(&mut record)?;
            // What the call kept above the list may have grown the stack by a push, uncharged.
            self.charge_kept_capacity(room)?;
            let Some(value) = stepped else {
                break;
            };
            // The room asked is the value and a margin for what the steps of `next` keep on the
            // stack above the list ([`LIST_MARGIN`]).
            self.reserve_kept(room, LIST_MARGIN)?;
            self.keep(value);
        }
        // 6.b. Let length be the number of elements in values.
        let length = self.kept.len() - start;
        // 6.c. Let targetObj be ? TypedArrayCreateFromConstructor(ctor, « 𝔽(length) »). A
        // length is below 2^53, so the conversion is exact.
        self.reserve_kept(room, 1)?;
        let target =
            self.typed_array_create_from_constructor(constructor, &[Value::Number(length as f64)])?;
        self.keep(Value::Object(target));
        // 6.d. Let k be 0. 6.e. Repeat, while k < length,
        for index in 0..length {
            self.charge_steps(1)?;
            // 6.e.i. Let kValue be values[k].
            let Some(&value) = self.kept.get(start + index) else {
                return Err(self.fault());
            };
            // 6.e.ii to 6.e.v. The mapped value, then ? TypedArraySetElement.
            self.typed_array_from_element(target, value, index, mapping, room)?;
        }
        // 6.f. Return targetObj.
        Ok(Value::Object(target))
    }

    /// Steps 8 to 13 of `from`: the array-like path.
    fn typed_array_from_array_like(
        &mut self,
        constructor: ObjectRef,
        source: Value,
        mapping: Mapping,
        room: &mut KeptRoom,
    ) -> Completion<Value> {
        // 8. Let arrayLike be ! ToObject(source). It may be new, and the steps after run code.
        let array_like = self.to_object(source)?;
        self.reserve_kept(room, 2)?;
        self.keep(Value::Object(array_like));
        // 9. Let length be ? LengthOfArrayLike(arrayLike).
        let length = self.length_of_array_like(array_like)?;
        // 10. Let targetObj be ? TypedArrayCreateFromConstructor(ctor, « 𝔽(length) »).
        let target =
            self.typed_array_create_from_constructor(constructor, &[Value::Number(length)])?;
        self.keep(Value::Object(target));
        // 11. Let k be 0. 12. Repeat, while k < length, (an index is below the length of a
        // typed array that was made, which is below 2^53: the conversions are exact).
        let mut index = 0_usize;
        while (index as f64) < length {
            self.charge_steps(1)?;
            // 12.a, 12.b. Let propertyKey be ! ToString(𝔽(k)). Let kValue be ? Get(arrayLike,
            // propertyKey). Nothing runs between the Get and the mapper, which holds kValue.
            let key = self.index_key(index as f64)?;
            let value = self.get(array_like, key)?;
            // 12.c to 12.f. The mapped value, then ? TypedArraySetElement.
            self.typed_array_from_element(target, value, index, mapping, room)?;
            // 12.g. Set k to k + 1.
            index += 1;
        }
        // 13. Return targetObj.
        Ok(Value::Object(target))
    }

    /// The mapped value of `value` at `index` and its TypedArraySetElement on `target`: if
    /// mapping is true, let mappedValue be ? Call(mapper, thisArg, « kValue, 𝔽(k) »), else
    /// kValue; then ? TypedArraySetElement(targetObj, 𝔽(k), mappedValue). The call holds
    /// `value`; the mapped value is kept while the conversion runs code, which may detach or
    /// resize the buffer: TypedArraySetElement checks the index after it.
    fn typed_array_from_element(
        &mut self,
        target: ObjectRef,
        value: Value,
        index: usize,
        mapping: Mapping,
        room: &mut KeptRoom,
    ) -> Completion<()> {
        let mapped = match mapping.mapper {
            Some(mapper) => self.call_value(
                mapper,
                mapping.this_arg,
                &[value, Value::Number(index as f64)],
            )?,
            None => value,
        };
        self.reserve_kept(room, 1)?;
        let mark = self.keep(mapped);
        let set = self.typed_array_element_set(target, index, mapped);
        self.release(mark);
        set
    }

    /// `%TypedArray%.of ( ...items )` (`#sec-%typedarray%.of`). The items are held by the
    /// activation of `of`.
    fn typed_array_of(
        &mut self,
        this: Value,
        items: &[Value],
        room: &mut KeptRoom,
    ) -> Completion<Value> {
        // 1. Let length be the number of elements in items. 2. Let ctor be the this value. 3. If
        // IsConstructor(ctor) is false, throw a TypeError exception.
        let constructor = self
            .typed_array_static_constructor(this, "%TypedArray%.of: this is not a constructor")?;
        // 4. Let newObj be ? TypedArrayCreateFromConstructor(ctor, « 𝔽(length) »). A count of
        // arguments is below 2^53, so the conversion is exact.
        let target = self.typed_array_create_from_constructor(
            constructor,
            &[Value::Number(items.len() as f64)],
        )?;
        self.reserve_kept(room, 2)?;
        self.keep(Value::Object(target));
        // 5. Let k be 0. 6. Repeat, while k < length,
        for (index, &item) in items.iter().enumerate() {
            self.charge_steps(1)?;
            // 6.a. Let kValue be items[k]. 6.b. Perform ? TypedArraySetElement(newObj, 𝔽(k),
            // kValue). 6.c. Set k to k + 1. The conversion runs code with `item` held by the
            // activation.
            self.typed_array_element_set(target, index, item)?;
        }
        // 7. Return newObj.
        Ok(Value::Object(target))
    }
}

/// Define `from` (length 1) and `of` (length 0) on `%TypedArray%` (`target`) of the realm being
/// made, in this order.
pub(crate) fn install<H: Host>(
    agent: &mut Agent<H>,
    making: Making,
    target: ObjectRef,
) -> Completion<()> {
    for (name, length, id) in [
        ("from", 1, FromOfBuiltin::From),
        ("of", 0, FromOfBuiltin::Of),
    ] {
        agent.define_builtin_method(
            making,
            target,
            name,
            length,
            BuiltinId::TypedArray(TypedArrayBuiltin::From(id)),
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::host::agent::Agent;
    use crate::host::hooks::test_host::{NoHooks, agent_with_realm_and, enter, limits};
    use crate::host::outcome::Abrupt;
    use crate::value::Value;
    use crate::{Realm, Termination};

    /// An agent with a memory budget of 256 MiB over what its realm holds, its realm entered,
    /// and a kept stack with no room to spare.
    fn roomy() -> (Agent<NoHooks>, Realm) {
        roomy_with(|_| {})
    }

    /// [`roomy`] with `adjust` applied to the limits first.
    fn roomy_with(adjust: impl FnOnce(&mut crate::Limits)) -> (Agent<NoHooks>, Realm) {
        let mut limits = limits();
        adjust(&mut limits);
        limits.steps_per_entry = u64::MAX;
        limits.memory_bytes = 1 << 30;
        let (mut agent, realm) = agent_with_realm_and(limits);
        let roomy_limit = agent.heap.bytes() + (1 << 28);
        agent.heap.accounting.set_limit(roomy_limit);
        enter(&mut agent, &realm);
        agent.kept.shrink_to_fit();
        (agent, realm)
    }

    /// `charge_kept_capacity` charges the room, once, for the slots that pushes of `keep` into a
    /// full kept stack grew it by (doubling, which charges nothing), reads nothing where the
    /// stack did not grow, and the end of the room gives the capacity back and the drop of the
    /// room credits the charge. This is what the loop of `from` runs after each call of `next`,
    /// whatever that call kept above the list (`LIST_MARGIN`).
    #[test]
    fn the_room_pays_for_the_slots_a_push_grew_the_kept_stack_by() {
        let (mut agent, _realm) = roomy();
        let mark = agent.kept.len();
        let capacity = agent.kept.capacity();
        let used = agent.heap.accounting.used();
        let slot = u64::try_from(size_of::<Value>()).unwrap();
        let mut room = agent.kept_room();
        agent.charge_kept_capacity(&mut room).unwrap();
        assert_eq!(room.charge.bytes(), 0, "the stack did not grow");
        for _ in 0..=(capacity - mark) {
            agent.keep(Value::Undefined);
        }
        let grown = agent.kept.capacity();
        assert!(grown > capacity);
        assert_eq!(agent.heap.accounting.used(), used, "a push charges nothing");
        agent.charge_kept_capacity(&mut room).unwrap();
        let charged = u64::try_from(grown - capacity).unwrap() * slot;
        assert_eq!(room.charge.bytes(), charged);
        assert_eq!(agent.heap.accounting.used(), used + charged);
        agent.charge_kept_capacity(&mut room).unwrap();
        assert_eq!(room.charge.bytes(), charged, "charged once");
        agent.end_kept_room(mark, &room);
        assert_eq!((agent.kept.len(), agent.kept.capacity()), (mark, capacity));
        drop(room);
        assert_eq!(agent.heap.accounting.used(), used);
    }

    /// The loop of `from` runs `charge_kept_capacity` after each call of `next`: a `next` that
    /// recurses 100 deep through `'x'.replace('x', ...)`, which holds no room of its own, keeps
    /// more than `LIST_MARGIN` slots above the list and grows the stack by pushes that charge
    /// nothing, and the loop charges the growth (the slots counted by `CAUGHT_UP_SLOTS`); a
    /// `next` that does not recurse grows nothing and charges none. A memory budget cannot tell
    /// the call from its absence here: the nested calls that grow the stack charge their own
    /// rooms while they run, and that peak is the one the budget sees. Not run with a collection
    /// at every safe point, where each level of the nest costs a collection.
    #[cfg(not(feature = "collect-every-safe-point"))]
    #[test]
    fn the_loop_of_from_charges_the_growth_a_call_of_next_made() {
        use super::CAUGHT_UP_SLOTS;
        use crate::{Outcome, Parsed, Source};
        use alloc::format;
        let caught_up = |depth: u32| {
            let (mut agent, realm) = roomy_with(|limits| {
                limits.reentry_depth = 120;
                limits.frame_depth = 600;
            });
            let script = format!(
                "function deep(d) {{ if (d > 0) 'x'.replace('x', () => {{ deep(d - 1); return ''; }}); }} \
                 const it = {{ [Symbol.iterator]() {{ let i = 0; const r = {{ done: false, value: 1 }}; \
                 return {{ next() {{ i++; if (i === 1) deep({depth}); r.done = i > 3; return r; }} }}; }} }}; \
                 '' + Int8Array.from(it).length"
            );
            let Ok(Parsed::Parsed(parsed)) =
                agent.parse_script(&realm, Source::Utf8(&script), None)
            else {
                panic!("{script} did not parse");
            };
            CAUGHT_UP_SLOTS.with(|count| count.set(0));
            let got = agent.evaluate_script(&parsed);
            assert!(matches!(got, Ok(Outcome::Normal(_))), "{got:?}");
            CAUGHT_UP_SLOTS.with(|count| count.get())
        };
        assert_eq!(caught_up(0), 0, "a next that keeps little grows nothing");
        let slots = caught_up(100);
        assert!(slots > super::LIST_MARGIN, "{slots} slots charged");
    }

    /// A growth by a push that the budget refuses ends the run in `Terminated(MemoryBudget)`
    /// and charges nothing.
    #[test]
    fn a_push_growth_over_the_budget_ends_in_the_memory_budget() {
        let (mut agent, _realm) = roomy();
        let mark = agent.kept.len();
        let used = agent.heap.accounting.used();
        let mut room = agent.kept_room();
        for _ in 0..=(agent.kept.capacity() - mark) {
            agent.keep(Value::Undefined);
        }
        agent.heap.accounting.set_limit(used + 1);
        assert_eq!(
            agent.charge_kept_capacity(&mut room),
            Err(Abrupt::Terminated(Termination::MemoryBudget))
        );
        assert_eq!(room.charge.bytes(), 0);
        agent.end_kept_room(mark, &room);
        drop(room);
        assert_eq!(agent.heap.accounting.used(), used);
    }
}
