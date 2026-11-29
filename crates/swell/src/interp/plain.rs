//! The plain loop of the interpreter: the instructions of the running frame that read and write
//! only its operand stack, its local slots and its index, and the store of an element into the
//! room of an Array's dense storage, run in one borrow of the frame
//! (`story:slow-test262-keeps-room-under-its-bound-on-the-slower-runner`). [`Agent::run`] reads
//! the next instruction after its safe point and, when it is of a kind the plain loop runs
//! ([`is_plain`]), calls [`Agent::run_plain`]; the plain loop runs instructions from there while
//! each is one it runs and its operands are of the kind it handles, and hands every other one,
//! unrun and uncharged, back to the dispatch of `dispatch.rs`, read as the dispatch reads it,
//! which runs it as before. An instruction of another kind costs the dispatch one look at its
//! kind, and no call.
//!
//! What a plain instruction does is what its arm of the dispatch does for those operands, with
//! the same step charged before it and the same safe point:
//!
//! - A step per instruction, charged as [`Agent::step`] charges it: at the step budget the loop
//!   hands the instruction back, and the dispatch's step ends the run there.
//! - The safe point of each instruction boundary (decision 4) releases the dropped roots and
//!   collects when a collection is due. A plain instruction allocates nothing, charges nothing
//!   and drops no root, so neither changes from one plain instruction to the next: the loop runs
//!   right after the safe point of the dispatch, which released the roots and made the
//!   collection that was due or pending, and its own instructions' safe points would do
//!   nothing. With a collection asked at every safe point (the feature
//!   `collect-every-safe-point`) it runs nothing.
//! - A push needs room in the operand stack: on a full stack the instruction is handed back,
//!   and the dispatch grows the stack with its charge.
//! - `LoopJump` reads the interrupt as the dispatch does; when it is set, the instruction is
//!   handed back and the dispatch ends the run.
//! - IsLessThan pushes its first primitive on the kept stack and takes it off again, which
//!   grows a full kept stack; later rooms of the kept stack are charged against its room. With
//!   a full kept stack the comparisons `Lt`, `Gt`, `LtEq` and `GtEq` are handed back, so that
//!   the room grows where it grew. `PutIndex` keeps its object there the same way, and is
//!   handed back with a full kept stack too.
//! - `PutIndex` of a value at an array index of an Array runs what
//!   [`Agent::array_set_index`] runs when it answers, for an element of the dense part or at a
//!   hole or the end of it within the storage's room ([`Heap::put_dense_in_room`]): the steps of
//!   its walk over the chain are charged after the instruction's own, and read the interrupt as
//!   [`Agent::charge_steps`] does. When they would pass the step budget, when the interrupt is
//!   set and they are more than none, and when the storage must grow, which is charged, the
//!   instruction is handed back unchanged.
//!
//! The instructions and their operands: `Number`; `GetLocal`, `GetLocalChecked` of an
//! initialized slot; `SetLocal` and `SetLocalChecked` of a value on top, the second into an
//! initialized slot; `Pop` and `Dup` of a value; `ToNumeric`, `Increment` and `Decrement` of a
//! Number; `Lt`, `Gt`, `LtEq`, `GtEq`, `StrictEq` and `StrictNotEq` of two Numbers
//! (`Number::lessThan` and `Number::equal`, which IEEE 754's comparisons answer: false for NaN,
//! +0 and -0 equal); `JumpIfTrue` and `JumpIfFalse` of a Boolean; `Jump` and `LoopJump`;
//! `PutIndex` of an Array, a Number that is an array index ([`number_index`]) and a value.
//! Anything else (another instruction, another operand, an uninitialized slot, which throws, a
//! missing frame, slot or entry, which faults) goes to the dispatch.
//!
//! [`Heap::put_dense_in_room`]: crate::heap::Heap::put_dense_in_room

use swell_compiler::bytecode::Instruction;

use super::frame::{Entry, SlotValue};
use crate::host::Host;
use crate::host::agent::Agent;
use crate::ops::conversion::number_index;
use crate::value::Value;

/// Whether the plain loop runs `instruction` for some operands: the kinds its match runs.
#[inline]
pub(super) fn is_plain(instruction: Instruction) -> bool {
    matches!(
        instruction,
        Instruction::Number(_)
            | Instruction::GetLocal(_)
            | Instruction::GetLocalChecked { .. }
            | Instruction::SetLocal(_)
            | Instruction::SetLocalChecked { .. }
            | Instruction::Pop
            | Instruction::Dup
            | Instruction::ToNumeric
            | Instruction::Increment
            | Instruction::Decrement
            | Instruction::Lt
            | Instruction::Gt
            | Instruction::LtEq
            | Instruction::GtEq
            | Instruction::StrictEq
            | Instruction::StrictNotEq
            | Instruction::JumpIfTrue(_)
            | Instruction::JumpIfFalse(_)
            | Instruction::Jump(_)
            | Instruction::LoopJump(_)
            | Instruction::PutIndex
    )
}

impl<H: Host> Agent<H> {
    /// Whether [`Agent::run`] hands `instruction`, just read, to the plain loop: one of its
    /// kinds followed by another, unless a collection is asked at every safe point (the feature
    /// `collect-every-safe-point`) or, in the lib tests, the plain loop is off. A lone plain
    /// instruction costs the dispatch less than the call of the plain loop.
    #[inline]
    pub(super) fn plain_at(&mut self, instruction: Instruction) -> bool {
        #[cfg(test)]
        if !self.plain_loop {
            return false;
        }
        if cfg!(feature = "collect-every-safe-point") || !is_plain(instruction) {
            return false;
        }
        let entered = self.plain_next();
        #[cfg(test)]
        if !entered {
            self.plain_lone += 1;
        }
        entered
    }

    /// Whether the instruction at the running frame's index, the one after the instruction just
    /// read, is of a kind the plain loop runs.
    #[inline]
    fn plain_next(&self) -> bool {
        let Some(frame) = self.interp.frames.last() else {
            return false;
        };
        let code = &frame.compiled.code;
        let instructions = match frame.template {
            None => &code.instructions,
            Some(index) => match code.functions.get(index as usize) {
                Some(template) => &template.instructions,
                None => return false,
            },
        };
        instructions
            .get(frame.pc)
            .is_some_and(|&next| is_plain(next))
    }

    /// Run plain instructions of the running frame from the one just read, whose index
    /// [`Agent::next_instruction`] moved past it and this moves back, until one is not plain,
    /// its operands are not of the kind the plain loop handles, the step budget is spent or the
    /// interrupt is set; that instruction is left for the dispatch, unrun and uncharged, and
    /// answered as [`Agent::next_instruction`] answers it, with the index moved past it. Called
    /// right after a safe point. Out of line, so that the frame of [`Agent::run`], which every
    /// re-entry of the engine pays, holds none of its locals.
    #[inline(never)]
    pub(super) fn run_plain(&mut self) -> Option<(Instruction, bool)> {
        let limit = self.limits.steps_per_entry;
        let kept_full = self.kept.len() == self.kept.capacity();
        let interrupt = &self.interrupt;
        let steps = &mut self.steps;
        let heap = &mut self.heap;
        #[cfg(test)]
        let plain_steps = &mut self.plain_steps;
        #[cfg(test)]
        let plain_puts = &mut self.plain_puts;
        let frame = self.interp.frames.last_mut()?;
        frame.pc = frame.pc.saturating_sub(1);
        let code = &frame.compiled.code;
        let instructions = match frame.template {
            None => &code.instructions,
            Some(index) => match code.functions.get(index as usize) {
                Some(template) => &template.instructions,
                None => {
                    frame.pc = frame.pc.saturating_add(1);
                    return None;
                }
            },
        };
        let stack = &mut frame.stack;
        let locals = &mut frame.locals;
        let handed = loop {
            let pc = frame.pc;
            let Some(&instruction) = instructions.get(pc) else {
                // Past the end of the code the index moves all the same, as the dispatch's
                // read moves it, and the dispatch faults.
                frame.pc = pc.saturating_add(1);
                return None;
            };
            if *steps >= limit {
                break instruction;
            }
            let next = pc.saturating_add(1);
            let room = stack.len() < stack.capacity();
            let at = |target: u32| usize::try_from(target).unwrap_or(usize::MAX);
            let goes_to = match instruction {
                Instruction::Number(index) if room => match code.numbers.get(at(index)) {
                    Some(&number) => {
                        stack.push(Entry::Value(Value::Number(number)));
                        next
                    }
                    None => break instruction,
                },
                Instruction::GetLocal(slot) | Instruction::GetLocalChecked { slot, .. } if room => {
                    match locals.get(at(slot)) {
                        Some(&SlotValue::Value(value)) => {
                            stack.push(Entry::Value(value));
                            next
                        }
                        _ => break instruction,
                    }
                }
                Instruction::SetLocal(slot) => match (stack.last(), locals.get_mut(at(slot))) {
                    (Some(&Entry::Value(value)), Some(binding)) => {
                        *binding = SlotValue::Value(value);
                        next
                    }
                    _ => break instruction,
                },
                Instruction::SetLocalChecked { slot, .. } => {
                    match (stack.last(), locals.get_mut(at(slot))) {
                        (Some(&Entry::Value(value)), Some(binding))
                            if matches!(binding, SlotValue::Value(_)) =>
                        {
                            *binding = SlotValue::Value(value);
                            next
                        }
                        _ => break instruction,
                    }
                }
                Instruction::Pop => match stack.last() {
                    Some(Entry::Value(_)) => {
                        stack.pop();
                        next
                    }
                    _ => break instruction,
                },
                Instruction::Dup if room => match stack.last() {
                    Some(&Entry::Value(value)) => {
                        stack.push(Entry::Value(value));
                        next
                    }
                    _ => break instruction,
                },
                Instruction::ToNumeric => match stack.last() {
                    Some(Entry::Value(Value::Number(_))) => next,
                    _ => break instruction,
                },
                Instruction::Increment | Instruction::Decrement => match stack.last_mut() {
                    Some(Entry::Value(Value::Number(number))) => {
                        if matches!(instruction, Instruction::Increment) {
                            *number += 1.0;
                        } else {
                            *number -= 1.0;
                        }
                        next
                    }
                    _ => break instruction,
                },
                Instruction::Lt
                | Instruction::Gt
                | Instruction::LtEq
                | Instruction::GtEq
                | Instruction::StrictEq
                | Instruction::StrictNotEq => {
                    // IsLessThan keeps its first primitive on the kept stack while it converts
                    // the second, which grows a full kept stack: the dispatch runs it then, so
                    // that the kept stack's room, which later rooms are charged against, is
                    // what it was.
                    let relational = !matches!(
                        instruction,
                        Instruction::StrictEq | Instruction::StrictNotEq
                    );
                    if relational && kept_full {
                        break instruction;
                    }
                    let at_left = stack.len().wrapping_sub(2);
                    let (
                        Some(&Entry::Value(Value::Number(left))),
                        Some(&Entry::Value(Value::Number(right))),
                    ) = (stack.get(at_left), stack.last())
                    else {
                        break instruction;
                    };
                    let result = match instruction {
                        Instruction::Lt => left < right,
                        Instruction::Gt => left > right,
                        Instruction::LtEq => left <= right,
                        Instruction::GtEq => left >= right,
                        Instruction::StrictEq => left == right,
                        _ => left != right,
                    };
                    stack.pop();
                    if let Some(lowest) = stack.last_mut() {
                        *lowest = Entry::Value(Value::Boolean(result));
                    }
                    next
                }
                Instruction::JumpIfTrue(target) | Instruction::JumpIfFalse(target) => {
                    let when = matches!(instruction, Instruction::JumpIfTrue(_));
                    match stack.last() {
                        Some(&Entry::Value(Value::Boolean(truth))) => {
                            stack.pop();
                            if truth == when { at(target) } else { next }
                        }
                        _ => break instruction,
                    }
                }
                Instruction::Jump(target) => at(target),
                Instruction::LoopJump(target) if !interrupt.is_set() => at(target),
                // The dispatch keeps the object on the kept stack while it stores.
                Instruction::PutIndex if !kept_full => {
                    let at_object = stack.len().wrapping_sub(3);
                    let (
                        Some(&Entry::Value(Value::Object(array))),
                        Some(&Entry::Value(Value::Number(key))),
                        Some(&Entry::Value(value)),
                    ) = (
                        stack.get(at_object),
                        stack.get(at_object.wrapping_add(1)),
                        stack.last(),
                    )
                    else {
                        break instruction;
                    };
                    let Some(index) = number_index(key) else {
                        break instruction;
                    };
                    // The steps after the instruction's own; with the interrupt set, a step
                    // charged ends the run, so none may be.
                    let left = if interrupt.is_set() {
                        0
                    } else {
                        limit.saturating_sub(*steps).saturating_sub(1)
                    };
                    let Some(hops) = heap.put_dense_in_room(array, index, value, left) else {
                        break instruction;
                    };
                    *steps = steps.saturating_add(hops);
                    #[cfg(test)]
                    {
                        *plain_puts += 1;
                    }
                    stack.truncate(at_object.saturating_add(1));
                    if let Some(lowest) = stack.last_mut() {
                        *lowest = Entry::Value(value);
                    }
                    next
                }
                _ => break instruction,
            };
            *steps = steps.saturating_add(1);
            #[cfg(test)]
            {
                *plain_steps += 1;
            }
            frame.pc = goes_to;
        };
        #[cfg(test)]
        {
            self.plain_handed += 1;
        }
        frame.pc = frame.pc.saturating_add(1);
        Some((handed, frame.strict))
    }
}

#[cfg(test)]
mod tests {
    use crate::host::agent::Agent;
    use crate::host::hooks::test_host::{NoHooks, agent_with_realm_and, limits};
    use crate::{Outcome, Parsed, Realm, Script, Source, Value};
    use alloc::format;
    use alloc::string::String;
    use alloc::vec::Vec;

    /// What a run of `source` with `steps` steps per entry left, with the plain loop on or off:
    /// what [`entry`] answers; and the counters of the paths: the instructions the plain loop
    /// ran, those it read and handed to the dispatch, and the plain instructions dispatched
    /// alone.
    fn run(source: &str, steps: u64, plain: bool) -> (String, [u64; 3]) {
        let mut limits = limits();
        limits.steps_per_entry = steps;
        let (mut agent, realm) = agent_with_realm_and(limits);
        agent.plain_loop = plain;
        let script = parse(&mut agent, &realm, source);
        let left = entry(&mut agent, &script);
        (
            left,
            [agent.plain_steps, agent.plain_handed, agent.plain_lone],
        )
    }

    /// `source` parsed in `realm`.
    fn parse(agent: &mut Agent<NoHooks>, realm: &Realm, source: &str) -> Script {
        match agent.parse_script(realm, Source::Utf8(source), None) {
            Ok(Parsed::Parsed(script)) => script,
            other => panic!("{source:?} did not parse: {other:?}"),
        }
    }

    /// What an entry of `script` left: the outcome with its value, the steps spent, the heap's
    /// reading and the kept stack's room.
    fn entry(agent: &mut Agent<NoHooks>, script: &Script) -> String {
        let evaluated = agent.evaluate_script(script);
        // A String is written as its text: the handles of two agents' heaps differ.
        let text = |value: Result<Value, crate::HostError>| match value {
            Ok(Value::String(string)) => match agent.heap.strings.get(string.handle) {
                Ok(record) => format!("Ok(String({:?}))", record.to_rust_string_lossy()),
                Err(error) => format!("{error:?}"),
            },
            other => format!("{other:?}"),
        };
        let outcome = match evaluated {
            Ok(Outcome::Normal(root)) => {
                format!("normal {}", text(agent.heap.roots.get(&root)))
            }
            Ok(Outcome::Throw(root)) => {
                format!("throw {}", text(agent.heap.roots.get(&root)))
            }
            other => format!("{other:?}"),
        };
        format!(
            "{outcome}, steps {}, heap {}, kept room {}",
            agent.steps,
            agent.heap.bytes(),
            agent.kept.capacity()
        )
    }

    /// The scripts: a loop of the kind of `buildString` of test262's harness in function code,
    /// with every plain instruction and an indexed put; operands of every kind
    /// next to Numbers and Booleans in script code (NaN, -0, Strings, `null`, a String to
    /// increment, a Number to branch on); an uninitialized `let` read before its declaration,
    /// which throws; and an expression nested deeper than the operand stack's first room.
    const SCRIPTS: [&str; 4] = [
        "function build(start, end) {\n\
           const CHUNK = 7; let points = []; let out = 0;\n\
           for (let length = 0, p = start; p <= end; p++) {\n\
             points[length++] = p;\n\
             if (length === CHUNK) { out += points.length; points.length = length = 0; }\n\
           }\n\
           return out + points.length;\n\
         }\n\
         build(3, 60) + build(5, 4);",
        "let a = 0, s = '1', n = NaN, z = -0; var log = [];\n\
         for (let i = 0; i < 20; i++) { a += (i < 10) ? 1 : 2; if (i > 5 && i >= 6 && i <= 30) a--; }\n\
         log.push(a, n < 1, n >= 1, n > 1, n <= 1, n === n, n !== n, z === 0, 0 <= z, z < 0);\n\
         log.push('a' < 'b', 1 < '2', null === undefined, 'x' === 'x', s++, s, typeof s);\n\
         let t = 0; while (t !== 3) { t++; } let u = 3; do { u--; } while (u);\n\
         if ('x') log.push(1); if (0) log.push(2); log.push(t, u);\n\
         log.join();",
        "var caught = [];\n\
         try { (function () { q; let q = 1; })(); } catch (e) { caught.push(e.name); }\n\
         (function () { let k = 1; k = k + 1; caught.push(k); })();\n\
         caught.join();",
        "function deep(x) {\n\
           return 1 + (2 + (3 + (4 + (5 + (6 + (7 + (8 + (9 + x))))))));\n\
         }\n\
         deep(1) + deep(2);",
    ];

    /// The plain loop (`interp/plain.rs`) runs what the dispatch runs: for each script, run to
    /// its end and ended by the step budget at steps spread over the run and at each of its
    /// last ones, the outcome and its value, the steps spent, the heap's reading and the kept
    /// stack's room are the same with the plain loop on and off. With it on, the plain loop
    /// runs instructions of each script and reads those the dispatch runs, and plain
    /// instructions with no plain one after them go to the dispatch alone; with it off none of
    /// the three: every path is taken. In the mode `collect-every-safe-point` it runs none, and
    /// only the third script is run, to its end: both runs take the dispatch, and every other
    /// run would compare it with itself, at a collection per instruction.
    #[test]
    fn the_plain_loop_runs_what_the_dispatch_runs() {
        let collect = cfg!(feature = "collect-every-safe-point");
        let scripts = if collect {
            &SCRIPTS[2..3]
        } else {
            &SCRIPTS[..]
        };
        let mut lone = 0;
        for &source in scripts {
            let (whole, [plain_steps, handed, alone]) = run(source, limits().steps_per_entry, true);
            let (unplain, none) = run(source, limits().steps_per_entry, false);
            assert_eq!(whole, unplain, "{source}");
            assert!(whole.starts_with("normal Ok("), "{source}: {whole}");
            assert_eq!(none, [0, 0, 0], "{source}");
            if collect {
                assert_eq!([plain_steps, handed, alone], [0, 0, 0], "{source}");
                continue;
            }
            assert!(plain_steps > 0 && handed > 0, "{source}");
            lone += alone;
            let total = whole
                .split(", steps ")
                .nth(1)
                .and_then(|rest| rest.split(',').next())
                .and_then(|steps| steps.parse::<u64>().ok())
                .unwrap_or_else(|| panic!("no steps in {whole}"));
            let spread = (total / 6).max(1);
            let mut limits: Vec<u64> = (0..total).step_by(spread as usize).collect();
            limits.extend(total.saturating_sub(2)..=total);
            for steps in limits {
                let (on, _) = run(source, steps, true);
                let (off, _) = run(source, steps, false);
                assert_eq!(on, off, "{source}: {steps} steps");
            }
        }
        assert!(collect || lone > 0);
    }

    /// A Number pushed while the operand stack is full grows it through the dispatch, which
    /// charges the growth: the reading after the run is the one the dispatch alone leaves, and
    /// the run's answer is a value.
    #[test]
    fn a_full_operand_stack_is_grown_by_the_dispatch() {
        let source = SCRIPTS[3];
        let (on, [plain_steps, ..]) = run(source, limits().steps_per_entry, true);
        let (off, _) = run(source, limits().steps_per_entry, false);
        assert_eq!(on, off);
        assert!(
            on.starts_with(&format!("normal Ok({:?})", Value::Number(93.0))),
            "{on}"
        );
        if !cfg!(feature = "collect-every-safe-point") {
            assert!(plain_steps > 0);
        }
    }

    /// The scripts of the indexed put, each one entry that runs again on the same agent with
    /// the same answer. The first appends to an Array in function code (stores the plain loop
    /// makes between the growths of the storage, which it hands back), stores in place, at -0,
    /// at keys that are not array indices, into a hole and past the end. The second stores into
    /// an object that is not an Array, an Array with a `"length"` that is not writable, one
    /// that is not extensible, one whose prototype is an Array with an element, a frozen one in
    /// strict code, one with an object in its chain whose list holds an index, one with a
    /// longer chain of plain objects, and one whose list holds an index.
    const PUTS: [&str; 2] = [
        "(function () {\n\
           var a = [];\n\
           for (var i = 0; i < 9; i++) a[i] = i;\n\
           a[3] = -1; a[-0] = 7; a[1.5] = 1; a['2'] = 5; a[NaN] = 0; a[4294967295] = 1;\n\
           var h = [1, , 3]; h[1] = 2; h[5] = 6;\n\
           return a.join() + '|' + h.join() + '|' + h.length + '|' + a.length;\n\
         })();",
        "(function () {\n\
           var o = {}; o[0] = 1;\n\
           var b = [1, 2]; Object.defineProperty(b, 'length', { writable: false });\n\
           b[2] = 3; b[0] = 9;\n\
           var c = [0]; Object.preventExtensions(c); c[1] = 1; c[0] = 5;\n\
           var d = []; Object.setPrototypeOf(d, [7]); d[0] = 8; d[1] = 9;\n\
           var t = (function () {\n\
             'use strict'; var s = Object.freeze([1]);\n\
             try { s[0] = 2; } catch (x) { return x.name; }\n\
           })();\n\
           var p = Object.create(Array.prototype); p[7] = 0;\n\
           var q = []; Object.setPrototypeOf(q, p); q[0] = 1; q[1] = 2;\n\
           var r = []; Object.setPrototypeOf(r, Object.create(Array.prototype));\n\
           r[0] = 1; r[1] = 2; r[2] = 3;\n\
           var g = []; Object.defineProperty(g, 5, { value: 1, writable: true, configurable: true });\n\
           g[0] = 1; g[1] = 2;\n\
           return [o[0], b.join(), b.length, c.join(), d.join(), t, q.join(), r.join(),\n\
             g.length].join();\n\
         })();",
    ];

    /// `PutIndex` in the plain loop runs what the dispatch runs: two agents, the plain loop on
    /// in the first and off in the second, run each script of [`PUTS`] to its end, then ended
    /// by the step budget at each of its steps, then by the memory budget at every 16th byte
    /// of what an entry allocates, which ends it at the growth of each store; each entry leaves
    /// the same outcome, steps, heap reading and kept stack room on both. The plain loop makes
    /// stores with it on and none with it off. In the mode `collect-every-safe-point` it runs
    /// none, and only the runs to the end are compared.
    #[test]
    fn a_put_into_the_room_of_an_array_runs_what_the_dispatch_runs() {
        let collect = cfg!(feature = "collect-every-safe-point");
        for source in PUTS {
            let (mut on, on_realm) = agent_with_realm_and(limits());
            let (mut off, off_realm) = agent_with_realm_and(limits());
            off.plain_loop = false;
            let on_script = parse(&mut on, &on_realm, source);
            let off_script = parse(&mut off, &off_realm, source);
            let both = |on: &mut Agent<NoHooks>, off: &mut Agent<NoHooks>, what: &str| {
                let left = entry(on, &on_script);
                assert_eq!(left, entry(off, &off_script), "{source}: {what}");
                left
            };
            let before = on.heap.accounting.used();
            let whole = both(&mut on, &mut off, "to the end");
            assert!(whole.starts_with("normal Ok(String("), "{source}: {whole}");
            assert_eq!(off.plain_puts, 0, "{source}");
            if collect {
                assert_eq!(on.plain_puts, 0, "{source}");
                continue;
            }
            let grown = on.heap.accounting.used().saturating_sub(before);
            let total = on.steps;
            let again = both(&mut on, &mut off, "again");
            assert_eq!(
                again.split(", ").next(),
                whole.split(", ").next(),
                "{source}"
            );
            for steps in 0..total {
                on.limits.steps_per_entry = steps;
                off.limits.steps_per_entry = steps;
                both(&mut on, &mut off, &format!("{steps} steps"));
            }
            on.limits.steps_per_entry = limits().steps_per_entry;
            off.limits.steps_per_entry = limits().steps_per_entry;
            for extra in (0..grown).step_by(16) {
                let used = on.heap.accounting.used();
                assert_eq!(used, off.heap.accounting.used(), "{source}");
                on.heap.accounting.set_limit(used + extra);
                off.heap.accounting.set_limit(used + extra);
                both(&mut on, &mut off, &format!("{extra} bytes"));
            }
            assert!(on.plain_puts > 0, "{source}");
            assert_eq!(off.plain_puts, 0, "{source}");
        }
    }

    /// The first `PutIndex` of an agent whose kept stack has no room (taken after its realm is
    /// made) is handed to the dispatch, which keeps the object there and grows it; the second,
    /// after it grew, runs in the plain loop. Ended by the step budget at each step of the run
    /// on new agents, the kept stack's room and the rest of what the run leaves are the same
    /// with the plain loop on and off.
    #[test]
    fn a_put_with_no_room_on_the_kept_stack_is_handed_to_the_dispatch() {
        let source = "(function () {\n\
               var a = [5]; a[0] = 1; var x = a[0]; a[0] = 3; return 'x' + (x < a[0]);\n\
             })();";
        let (whole, _) = run(source, limits().steps_per_entry, true);
        assert!(whole.starts_with("normal Ok(String(\"xtrue\"))"), "{whole}");
        let total = whole
            .split(", steps ")
            .nth(1)
            .and_then(|rest| rest.split(',').next())
            .and_then(|steps| steps.parse::<u64>().ok())
            .unwrap_or_else(|| panic!("no steps in {whole}"));
        // In the mode `collect-every-safe-point` the plain loop runs nothing, and the run to the
        // end is compared alone.
        let first = if cfg!(feature = "collect-every-safe-point") {
            total
        } else {
            0
        };
        for steps in first..=total {
            let mut limits = limits();
            limits.steps_per_entry = steps;
            let (mut on, on_realm) = agent_with_realm_and(limits);
            let (mut off, off_realm) = agent_with_realm_and(limits);
            off.plain_loop = false;
            // A realm leaves room on the kept stack; the test takes it away, as before the
            // first realm, so that the first store finds none.
            on.kept = Vec::new();
            off.kept = Vec::new();
            let on_script = parse(&mut on, &on_realm, source);
            let off_script = parse(&mut off, &off_realm, source);
            let left = entry(&mut on, &on_script);
            assert_eq!(left, entry(&mut off, &off_script), "{steps} steps");
            if steps == total && !cfg!(feature = "collect-every-safe-point") {
                assert_eq!(on.plain_puts, 1);
                assert!(on.plain_handed > 0);
            }
        }
    }
}
