//! The plain loop of the interpreter: the instructions of the running frame that read and write
//! only its operand stack, its local slots and its index, run in one borrow of the frame
//! (`story:slow-test262-keeps-room-under-its-bound-on-the-slower-runner`). [`Agent::run`] calls
//! [`Agent::run_plain`] before each instruction it runs itself; the plain loop runs instructions
//! from there while each is one it runs and its operands are of the kind it handles, and hands
//! every other one, unrun and uncharged, back to the dispatch of `dispatch.rs`, which runs it as
//! before.
//!
//! What a plain instruction does is what its arm of the dispatch does for those operands, with
//! the same step charged before it and the same safe point:
//!
//! - A step per instruction, charged as [`Agent::step`] charges it: at the step budget the loop
//!   hands the instruction back, and the dispatch's step ends the run there.
//! - The safe point of each instruction boundary (decision 4) releases the dropped roots and
//!   collects when a collection is due. A plain instruction allocates nothing, charges nothing
//!   and drops no root, so neither changes from one plain instruction to the next: the loop
//!   releases the roots once on entry and runs nothing when a collection is due, pending or
//!   asked at every safe point (the feature `collect-every-safe-point`).
//! - A push needs room in the operand stack: on a full stack the instruction is handed back,
//!   and the dispatch grows the stack with its charge.
//! - `LoopJump` reads the interrupt as the dispatch does; when it is set, the instruction is
//!   handed back and the dispatch ends the run.
//! - IsLessThan pushes its first primitive on the kept stack and takes it off again, which
//!   grows a full kept stack; later rooms of the kept stack are charged against its room. With
//!   a full kept stack the comparisons `Lt`, `Gt`, `LtEq` and `GtEq` are handed back, so that
//!   the room grows where it grew.
//!
//! The instructions and their operands: `Number`; `GetLocal`, `GetLocalChecked` of an
//! initialized slot; `SetLocal` and `SetLocalChecked` of a value on top, the second into an
//! initialized slot; `Pop` and `Dup` of a value; `ToNumeric`, `Increment` and `Decrement` of a
//! Number; `Lt`, `Gt`, `LtEq`, `GtEq`, `StrictEq` and `StrictNotEq` of two Numbers
//! (`Number::lessThan` and `Number::equal`, which IEEE 754's comparisons answer: false for NaN,
//! +0 and -0 equal); `JumpIfTrue` and `JumpIfFalse` of a Boolean; `Jump` and `LoopJump`.
//! Anything else (another instruction, another operand, an uninitialized slot, which throws, a
//! missing frame, slot or entry, which faults) goes to the dispatch.

use swell_compiler::bytecode::Instruction;

use super::frame::{Entry, SlotValue};
use crate::host::Host;
use crate::host::agent::Agent;
use crate::value::Value;

impl<H: Host> Agent<H> {
    /// Run plain instructions of the running frame from its index until one is not plain, its
    /// operands are not of the kind the plain loop handles, the step budget is spent or the
    /// interrupt is set; that instruction is left for the dispatch, unrun and uncharged. Out of
    /// line, so that the frame of [`Agent::run`], which every re-entry of the engine pays, holds
    /// none of its locals.
    #[inline(never)]
    pub(super) fn run_plain(&mut self) {
        #[cfg(test)]
        if !self.plain_loop {
            return;
        }
        if cfg!(feature = "collect-every-safe-point") {
            return;
        }
        self.heap.roots.drain();
        if self.collect_pending || self.heap.collection_due() {
            return;
        }
        let limit = self.limits.steps_per_entry;
        let kept_full = self.kept.len() == self.kept.capacity();
        let interrupt = &self.interrupt;
        let steps = &mut self.steps;
        #[cfg(test)]
        let plain_steps = &mut self.plain_steps;
        let Some(frame) = self.interp.frames.last_mut() else {
            return;
        };
        let code = &frame.compiled.code;
        let instructions = match frame.template {
            None => &code.instructions,
            Some(index) => match code.functions.get(index as usize) {
                Some(template) => &template.instructions,
                None => return,
            },
        };
        let stack = &mut frame.stack;
        let locals = &mut frame.locals;
        loop {
            let pc = frame.pc;
            let Some(&instruction) = instructions.get(pc) else {
                return;
            };
            if *steps >= limit {
                return;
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
                    None => return,
                },
                Instruction::GetLocal(slot) | Instruction::GetLocalChecked { slot, .. } if room => {
                    match locals.get(at(slot)) {
                        Some(&SlotValue::Value(value)) => {
                            stack.push(Entry::Value(value));
                            next
                        }
                        _ => return,
                    }
                }
                Instruction::SetLocal(slot) => match (stack.last(), locals.get_mut(at(slot))) {
                    (Some(&Entry::Value(value)), Some(binding)) => {
                        *binding = SlotValue::Value(value);
                        next
                    }
                    _ => return,
                },
                Instruction::SetLocalChecked { slot, .. } => {
                    match (stack.last(), locals.get_mut(at(slot))) {
                        (Some(&Entry::Value(value)), Some(binding))
                            if matches!(binding, SlotValue::Value(_)) =>
                        {
                            *binding = SlotValue::Value(value);
                            next
                        }
                        _ => return,
                    }
                }
                Instruction::Pop => match stack.last() {
                    Some(Entry::Value(_)) => {
                        stack.pop();
                        next
                    }
                    _ => return,
                },
                Instruction::Dup if room => match stack.last() {
                    Some(&Entry::Value(value)) => {
                        stack.push(Entry::Value(value));
                        next
                    }
                    _ => return,
                },
                Instruction::ToNumeric => match stack.last() {
                    Some(Entry::Value(Value::Number(_))) => next,
                    _ => return,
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
                    _ => return,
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
                        return;
                    }
                    let at_left = stack.len().wrapping_sub(2);
                    let (
                        Some(&Entry::Value(Value::Number(left))),
                        Some(&Entry::Value(Value::Number(right))),
                    ) = (stack.get(at_left), stack.last())
                    else {
                        return;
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
                        _ => return,
                    }
                }
                Instruction::Jump(target) => at(target),
                Instruction::LoopJump(target) if !interrupt.is_set() => at(target),
                _ => return,
            };
            *steps = steps.saturating_add(1);
            #[cfg(test)]
            {
                *plain_steps += 1;
            }
            frame.pc = goes_to;
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::host::hooks::test_host::{agent_with_realm_and, limits};
    use crate::{Outcome, Parsed, Source, Value};
    use alloc::format;
    use alloc::string::String;
    use alloc::vec::Vec;

    /// What a run of `source` with `steps` steps per entry left, with the plain loop on or off:
    /// the outcome with its value, the steps spent, the heap's reading and the kept stack's
    /// room; and the instructions the plain loop ran.
    fn run(source: &str, steps: u64, plain: bool) -> (String, u64) {
        let mut limits = limits();
        limits.steps_per_entry = steps;
        let (mut agent, realm) = agent_with_realm_and(limits);
        agent.plain_loop = plain;
        let script = match agent.parse_script(&realm, Source::Utf8(source), None) {
            Ok(Parsed::Parsed(script)) => script,
            other => panic!("{source:?} did not parse: {other:?}"),
        };
        let evaluated = agent.evaluate_script(&script);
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
        let left = format!(
            "{outcome}, steps {}, heap {}, kept room {}",
            agent.steps,
            agent.heap.bytes(),
            agent.kept.capacity()
        );
        (left, agent.plain_steps)
    }

    /// The scripts: a loop of the kind of `buildString` of test262's harness in function code,
    /// with every plain instruction and an indexed put that is not one; operands of every kind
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
    /// runs instructions of each script, and none with it off: both paths are taken. In the
    /// mode `collect-every-safe-point` it runs none, and only the runs to the end are compared.
    #[test]
    fn the_plain_loop_runs_what_the_dispatch_runs() {
        for source in SCRIPTS {
            let (whole, plain_steps) = run(source, limits().steps_per_entry, true);
            let (unplain, none) = run(source, limits().steps_per_entry, false);
            assert_eq!(whole, unplain, "{source}");
            assert!(whole.starts_with("normal Ok("), "{source}: {whole}");
            assert_eq!(none, 0, "{source}");
            if cfg!(feature = "collect-every-safe-point") {
                // Nothing runs plain: both runs take the dispatch, and the step limits would
                // compare it with itself.
                assert_eq!(plain_steps, 0, "{source}");
                continue;
            }
            assert!(plain_steps > 0, "{source}");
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
    }

    /// A Number pushed while the operand stack is full grows it through the dispatch, which
    /// charges the growth: the reading after the run is the one the dispatch alone leaves, and
    /// the run's answer is a value.
    #[test]
    fn a_full_operand_stack_is_grown_by_the_dispatch() {
        let source = SCRIPTS[3];
        let (on, plain_steps) = run(source, limits().steps_per_entry, true);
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
}
