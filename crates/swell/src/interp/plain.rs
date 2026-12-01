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
//!   nothing. That safe point stays before the stretch, not behind it: a stretch can drop the
//!   last reference to an object (a local written over, an element stored over in place), so a
//!   collection made after it frees what the dispatch's collection at that boundary keeps
//!   (`a_collection_due_before_a_stretch_that_drops_an_object`). With a collection asked at
//!   every safe point (the feature
//!   `collect-every-safe-point`) it runs nothing, so the lib tests that compare the plain loop
//!   on and off are compiled only without that feature: with it they would compare the
//!   dispatch with itself, and one test of that mode reads that the loop runs nothing.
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

use alloc::vec::Vec;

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

/// Take the top entry off the stack, which the plain loop has read as a value: a value is
/// dropped with no call of the drop of an entry (the glue of an entry is a function of its own,
/// with the variants that hold boxes), and any other entry is dropped as it is.
#[inline(always)]
fn discard_top(stack: &mut Vec<Entry>) {
    match stack.pop() {
        Some(Entry::Value(_)) | None => {}
        Some(other) => drop(other),
    }
}

/// Write `value` over `entry`, which the plain loop has read as a value: in place, with no call
/// of the drop of the entry it replaces.
#[inline(always)]
fn overwrite_value(entry: &mut Entry, value: Value) {
    if let Entry::Value(slot) = entry {
        *slot = value;
    } else {
        *entry = Entry::Value(value);
    }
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
    /// right after a safe point, which stays before it: a stretch can drop the last reference
    /// to an object, and a collection behind it would free what one before it keeps. Out of
    /// line, so that the frame of [`Agent::run`], which every re-entry of the engine pays, holds
    /// none of its locals.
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
                        discard_top(stack);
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
                    discard_top(stack);
                    if let Some(lowest) = stack.last_mut() {
                        overwrite_value(lowest, Value::Boolean(result));
                    }
                    next
                }
                Instruction::JumpIfTrue(target) | Instruction::JumpIfFalse(target) => {
                    let when = matches!(instruction, Instruction::JumpIfTrue(_));
                    match stack.last() {
                        Some(&Entry::Value(Value::Boolean(truth))) => {
                            discard_top(stack);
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
                    discard_top(stack);
                    discard_top(stack);
                    if let Some(lowest) = stack.last_mut() {
                        overwrite_value(lowest, value);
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
#[cfg(not(feature = "collect-every-safe-point"))]
mod tests {
    use crate::host::agent::Agent;
    use crate::host::hooks::test_host::{NoHooks, agent_with_realm_and, limits};
    use crate::{Outcome, Parsed, Realm, Script, Source, Value};
    use alloc::format;
    use alloc::string::String;
    use alloc::vec::Vec;

    /// What a run of `source` with `steps` steps per entry left, with the plain loop on or off:
    /// what [`entry`] answers; and the counters of the paths: the instructions the plain loop
    /// ran, those it read and handed to the dispatch, the plain instructions dispatched alone,
    /// and the stores it made.
    fn run(source: &str, steps: u64, plain: bool) -> (String, [u64; 4]) {
        let mut limits = limits();
        limits.steps_per_entry = steps;
        let (mut agent, realm) = agent_with_realm_and(limits);
        agent.plain_loop = plain;
        let script = parse(&mut agent, &realm, source);
        let left = entry(&mut agent, &script);
        (
            left,
            [
                agent.plain_steps,
                agent.plain_handed,
                agent.plain_lone,
                agent.plain_puts,
            ],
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
    /// runs instructions of each script and reads those the dispatch runs, plain instructions
    /// with no plain one after them go to the dispatch alone, and the plain loop makes stores;
    /// with it off none of the four: every path is taken.
    #[test]
    fn the_plain_loop_runs_what_the_dispatch_runs() {
        let mut lone = 0;
        let mut puts = 0;
        for source in SCRIPTS {
            let (whole, [plain_steps, handed, alone, stores]) =
                run(source, limits().steps_per_entry, true);
            let (unplain, none) = run(source, limits().steps_per_entry, false);
            assert_eq!(whole, unplain, "{source}");
            assert!(whole.starts_with("normal Ok("), "{source}: {whole}");
            assert_eq!(none, [0, 0, 0, 0], "{source}");
            assert!(plain_steps > 0 && handed > 0, "{source}");
            lone += alone;
            puts += stores;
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
        assert!(lone > 0 && puts > 0, "lone {lone}, stores {puts}");
    }

    /// The entry by kind on code the plain loop does not help: callbacks of builtins that read
    /// properties and globals, the workload the entry's cost is measured on, made smaller (the
    /// counts grow with the rounds, and so do the instructions). The calls of `run_plain` that run no instruction, against the
    /// instructions of the run (those the plain loop ran and those the dispatch ran), are at
    /// most one in fifty.
    #[test]
    fn the_plain_loop_is_seldom_entered_for_nothing_on_calls_and_property_reads() {
        let workloads = [
            "var o = { a: { b: 1 }, c: 2, d: 'xy' };\n\
             var n = 0;\n\
             function g(x, i) { n = n + o.a.b + o.c + x.length + o.d.length; }\n\
             var arr = new Array(200).fill('ab');\n\
             for (var k = 0; k < 3; k++) arr.forEach(g);\n\
             n;",
            "var points = [];\n\
             for (var k = 0; k < 100; k++) points.push({ x: k, y: k * 2, tag: 'p' + k });\n\
             var total = 0;\n\
             function score(p) { return p.x + p.y + p.tag.length; }\n\
             function pick(p) { return p.tag.charCodeAt(0) === 112; }\n\
             for (var r = 0; r < 3; r++) {\n\
               total = total + points.filter(pick).map(score).reduce(function (a, b) { return a + b; }, 0);\n\
             }\n\
             total;",
        ];
        let (mut agent, realm) = agent_with_realm_and(limits());
        for source in workloads {
            let script = parse(&mut agent, &realm, source);
            let left = entry(&mut agent, &script);
            assert!(left.starts_with("normal Ok(Number("), "{source}: {left}");
        }
        let instructions = agent.plain_steps + agent.dispatched;
        std::println!(
            "calls of run_plain {}, of them idle {}, instructions {instructions} \
             (plain {}, dispatched {})",
            agent.plain_entries,
            agent.plain_idle,
            agent.plain_steps,
            agent.dispatched
        );
        assert!(agent.plain_entries > 0);
        assert!(
            agent.plain_idle * 50 <= instructions,
            "{} idle calls of run_plain in {instructions} instructions",
            agent.plain_idle
        );
    }

    // The plain loop against the dispatch, ended at every step.

    type TestAgent = crate::Agent<crate::host::hooks::test_host::NoHooks>;
    type AgentPair = [(TestAgent, crate::Realm); 2];

    /// Two agents with the same limits, the plain loop on in the first and off in the second;
    /// every entry is given to both, so that their histories stay the same.
    fn agent_pair(frame_depth: u32) -> AgentPair {
        let mut pair = [
            agent_with_realm_and(limits()),
            agent_with_realm_and(limits()),
        ];
        pair[1].0.plain_loop = false;
        for (agent, _) in &mut pair {
            agent.limits.frame_depth = frame_depth;
            agent.limits.parser_nesting = 1000;
        }
        pair
    }

    /// `source` parsed on `agent`.
    fn parse_on(agent: &mut TestAgent, realm: &crate::Realm, source: &str) -> crate::Script {
        match agent.parse_script(realm, Source::Utf8(source), None) {
            Ok(Parsed::Parsed(script)) => script,
            other => panic!("{source:?} did not parse: {other:?}"),
        }
    }

    /// An entry of `script` with `steps` steps on one agent, a collection due `trigger` bytes
    /// on when given: the outcome and its value, the steps, the heap's reading, its high water
    /// during the entry, the live reading, the collections and the kept stack's room.
    fn reading(
        agent: &mut TestAgent,
        script: &crate::Script,
        steps: u64,
        trigger: Option<u64>,
    ) -> String {
        agent.limits.steps_per_entry = steps;
        agent.heap.accounting.reset_high_water();
        if let Some(bytes) = trigger {
            agent.heap.trigger_bytes = agent.heap.accounting.since_collection() + bytes;
        }
        let evaluated = agent.evaluate_script(script);
        let text = |agent: &TestAgent, value: Result<Value, crate::HostError>| match value {
            Ok(Value::String(string)) => match agent.heap.strings.get(string.handle) {
                Ok(record) => format!("Ok(String({:?}))", record.to_rust_string_lossy()),
                Err(error) => format!("{error:?}"),
            },
            other => format!("{other:?}"),
        };
        let outcome = match evaluated {
            Ok(Outcome::Normal(root)) => {
                let value = agent.heap.roots.get(&root);
                format!("normal {}", text(agent, value))
            }
            Ok(Outcome::Throw(root)) => {
                let value = agent.heap.roots.get(&root);
                format!("throw {}", text(agent, value))
            }
            other => format!("{other:?}"),
        };
        format!(
            "{outcome}, steps {}, heap {}, high {}, live {}, collections {}, kept room {}",
            agent.steps,
            agent.heap.bytes(),
            agent.heap.accounting.high_water(),
            agent.heap.live_bytes(),
            agent.heap.collections,
            agent.kept.capacity()
        )
    }

    /// `source` parsed on both agents of `pair`.
    fn parse_both(pair: &mut AgentPair, source: &str) -> [crate::Script; 2] {
        let [(on, on_realm), (off, off_realm)] = pair;
        [
            parse_on(on, on_realm, source),
            parse_on(off, off_realm, source),
        ]
    }

    /// The same entry on both agents of `pair`: the two readings.
    fn run_both(
        pair: &mut AgentPair,
        scripts: &[crate::Script; 2],
        steps: u64,
        trigger: Option<u64>,
    ) -> (String, String) {
        let [(on, _), (off, _)] = pair;
        let on = reading(on, &scripts[0], steps, trigger);
        let off = reading(off, &scripts[1], steps, trigger);
        (on, off)
    }

    /// `source` parsed and run on both agents of `pair`: the two readings.
    fn readings_of(
        pair: &mut AgentPair,
        source: &str,
        steps: u64,
        trigger: Option<u64>,
    ) -> (String, String) {
        let scripts = parse_both(pair, source);
        run_both(pair, &scripts, steps, trigger)
    }

    /// The paths `pair`'s runs took, read after `what`: with the plain loop on, instructions it
    /// ran, stores it made (`PutIndex`) and plain instructions with no plain one after them,
    /// which the dispatch ran alone; with it off none of the three.
    fn every_path(pair: &AgentPair, what: &str) {
        let paths = |agent: &TestAgent| [agent.plain_steps, agent.plain_puts, agent.plain_lone];
        assert_eq!(paths(&pair[1].0), [0, 0, 0], "{what}");
        assert!(
            paths(&pair[0].0).iter().all(|&count| count > 0),
            "{what}: plain steps, stores and lone instructions {:?}",
            paths(&pair[0].0)
        );
    }

    /// What an entry after another reads of the global `adv` the scripts write as they go.
    const PROBE: &str = "typeof adv + ':' + String(adv)";

    /// The whole run of `source` on both agents of a new pair, then a run of the same script
    /// ended by the step budget at every step from 0 to one past the whole run's steps, each
    /// followed by an entry that reads what the run left: every reading the same with the plain
    /// loop on and off. The run with the whole run's steps answers as the whole run did.
    fn every_step(source: &str, frame_depth: u32, trigger: Option<u64>) {
        let mut pair = agent_pair(frame_depth);
        let scripts = parse_both(&mut pair, source);
        let probes = parse_both(&mut pair, PROBE);
        let (on, off) = run_both(&mut pair, &scripts, limits().steps_per_entry, trigger);
        assert_eq!(on, off, "{source}: the whole run");
        assert!(on.starts_with("normal Ok("), "{source}: {on}");
        let answer = on
            .split(", steps")
            .next()
            .map(String::from)
            .unwrap_or_default();
        let total = pair[0].0.steps;
        assert!(total < 1_000, "{source}: {total} steps");
        every_path(&pair, source);
        for steps in 0..=total + 1 {
            let (on, off) = run_both(&mut pair, &scripts, steps, trigger);
            assert_eq!(on, off, "{source}: {steps} steps");
            if steps >= total {
                assert!(on.starts_with(&answer), "{source}: {steps} steps: {on}");
            }
            let (on, off) = run_both(&mut pair, &probes, limits().steps_per_entry, trigger);
            assert_eq!(
                on, off,
                "{source}: the entry after the run of {steps} steps"
            );
        }
    }

    /// Numbers at the edges in function code: 2^53, -0, NaN and the infinities through
    /// `Increment`, `Decrement`, `SetLocal` and every comparison the plain loop runs, on
    /// either side, and stored into an Array.
    #[test]
    fn numbers_at_the_edges_at_every_step() {
        every_step(
            "var adv = (function () {\n\
               var big = 9007199254740991, x = big, w = -0, w2 = w, n = NaN;\n\
               var inf = Infinity, minf = -Infinity, z = 0;\n\
               x++; x++;\n\
               var out = [x === big + 1, x - big, 1 / w2, n < n, n <= n, n > n, n >= n,\n\
                 n === n, n !== n, inf > minf, inf >= inf, minf <= minf, w < z, w <= z,\n\
                 z >= w, w === z, inf - 1 === inf, n !== 1, z > w, minf < n];\n\
               var c = 0, e = [];\n\
               for (var i = 0; i < 4; i++) { if (i >= 2) c++; if (i <= 1) c--; if (i !== 3) c++; e[i] = c; }\n\
               var m = minf, p = inf, q = n; m--; p++; q++; e[4] = w2; e[5] = n; e[6] = x;\n\
               out.push(c, m, p, q, 1 / (w2 - 0), e.join(':'), 1 / e[4]);\n\
               return out.join();\n\
             })();\n\
             adv;",
            100,
            None,
        );
    }

    /// A slot a closure captured and writes from inside a loop, and a `let` of a loop captured
    /// per iteration, with stores into an Array of an uncaptured slot in both loops.
    #[test]
    fn captured_slots_at_every_step() {
        every_step(
            "var adv = (function () {\n\
               var c = 0, f = function () { return c; }, r = 0, s = [];\n\
               for (var i = 0; i < 4; i++) { c = c + i; r = r + f(); s[i] = r; }\n\
               var fs = [];\n\
               for (let j = 0; j < 3; j++) { fs.push(function () { return j; }); s[j] = j; j = j + 0; }\n\
               return r * 100 + fs[1]() + fs[2]() + s.join();\n\
             })();\n\
             adv;",
            100,
            None,
        );
    }

    /// Parameters a sloppy function's `arguments` object maps, written through either side,
    /// and a strict function's, which it does not map; a store into the `arguments` object and
    /// into an Array in the same loop.
    #[test]
    fn mapped_arguments_at_every_step() {
        every_step(
            "function m(a, b) {\n\
               var w = [];\n\
               for (var i = 0; i < 3; i++) { a = a + 1; arguments[1] = arguments[0] + i; w[i] = a; }\n\
               return a * 10 + b + w.join('');\n\
             }\n\
             function m2(a) { arguments[0] = 5; var t = a; a = 7; return t * 10 + arguments[0]; }\n\
             function m3(a) { 'use strict'; arguments[0] = 5; var t = a; a = 7; return t * 10 + arguments[0]; }\n\
             var adv = m(1, 2) + ',' + m2(1) + ',' + m3(1);\n\
             adv;",
            100,
            None,
        );
    }

    /// A loop in a generator across a `yield`, and in an async function across an `await`, each
    /// storing into an Array on either side of the suspension.
    #[test]
    fn suspended_loops_at_every_step() {
        every_step(
            "function* g() { var o = []; for (var i = 0; i < 3; i++) { var k = i; o[i] = k; yield k; k = k + 1; o[i] = k; } return 9; }\n\
             var adv = 0, it = g(), st;\n\
             while (!(st = it.next()).done) { adv = adv + st.value; }\n\
             async function af() { var t = 0, q = []; for (var i = 0; i < 3; i++) { t = t + i; q[i] = t; await t; q[i] = i; } adv = t + q.length; }\n\
             af();\n\
             adv;",
            100,
            None,
        );
    }

    /// Labelled `break` and `continue`, a `try`/`catch`/`finally` whose `finally` jumps, and a
    /// `switch` on Numbers, in function code, with a store into an Array between the jumps.
    #[test]
    fn jumps_at_every_step() {
        every_step(
            "var adv = (function () {\n\
               var r = 0, seen = [];\n\
               outer: for (var i = 0; i < 4; i++) {\n\
                 for (var j = 0; j < 4; j++) {\n\
                   if (j === 3) continue outer;\n\
                   if (i === 3) break outer;\n\
                   seen[j] = i;\n\
                   try { if (j === 1) throw j; r = r + 1; } catch (e) { r = r - 1; }\n\
                   finally { if (i === 2) continue; r = r + 2; }\n\
                 }\n\
               }\n\
               switch (r) { case 1: r = 100; break; case 2: r = 70; default: r = r + 0.5; }\n\
               return r + ':' + seen.join();\n\
             })();\n\
             adv;",
            100,
            None,
        );
    }

    /// An assignment to a `let` before its declaration, in straight code and in a block a
    /// loop enters again (`SetLocalChecked` of an uninitialized slot throws), and a read
    /// before it (`GetLocalChecked`); a store into an Array in the loop.
    #[test]
    fn uninitialized_slots_at_every_step() {
        every_step(
            "var adv = [];\n\
             (function () { try { q = 1; let q; adv.push('none'); } catch (e) { adv.push(e.name); } })();\n\
             (function () {\n\
               var got = [];\n\
               for (var i = 0; i < 2; i++) {\n\
                 got[i] = i;\n\
                 try { if (i) { x = 5; } let x = 1; adv.push(x); } catch (e) { adv.push(e.name); }\n\
               }\n\
               adv.push(got.length);\n\
             })();\n\
             (function () { try { r; let r = 2; } catch (e) { adv.push(e.name); } })();\n\
             adv = adv.join();\n\
             adv;",
            100,
            None,
        );
    }

    /// Loops in script code, in a block of script code and in eval code, each storing into an
    /// Array.
    #[test]
    fn loops_in_script_and_eval_code_at_every_step() {
        every_step(
            "var adv = 0, sa = [];\n\
             for (var i = 0; i < 3; i++) { adv = adv + i; sa[i] = adv; }\n\
             { let b = 0, bs = []; for (let j = 0; j < 3; j++) { b = b + j; bs[j] = b; } adv = adv * 10 + b + bs.length; }\n\
             adv = adv + eval('var s = 0, es = []; for (var k = 0; k < 2; k++) { s = s + k; es[k] = s; } s + es.length') + sa.length;\n\
             adv;",
            100,
            None,
        );
    }

    /// Loops in a class static block and in a default parameter, and over a `var` that
    /// `eval` and `with` can reach; the loops of the static block and the parameter store into
    /// an Array.
    #[test]
    fn loops_in_static_blocks_parameters_eval_and_with_at_every_step() {
        every_step(
            "var adv = (function () {\n\
               function e1() { var v = 0; for (var i = 0; i < 2; i++) { eval('v = v + i'); } return v; }\n\
               function w1() { var o = { i: 10 }; var i = 0; with (o) { for (i = 0; i < 2; i++) {} } return o.i * 100 + i; }\n\
               class K { static { var t = 0, ks = []; for (var i = 0; i < 2; i++) { t = t + i; ks[i] = t; } K.t = t + ks.length; } }\n\
               function dp(a = (function () { var s = 0, ds = []; for (var i = 0; i < 2; i++) { s = s + i; ds[i] = s; } return s + ds.length; })()) { return a; }\n\
               return e1() + ',' + w1() + ',' + K.t + ',' + dp();\n\
             })();\n\
             adv;",
            100,
            None,
        );
    }

    /// Recursion to the frame limit with a plain loop that stores into an Array at each depth:
    /// the `RangeError` of `frame_depth` is caught.
    #[test]
    fn recursion_to_the_frame_limit_at_every_step() {
        every_step(
            "function rec(d) { var s = 0, a = []; for (var i = 0; i < 2; i++) { s = s + i; a[i] = s; } return rec(d + 1) + s + a.length; }\n\
             var adv; try { adv = rec(0); } catch (e) { adv = e.name; }\n\
             adv;",
            8,
            None,
        );
    }

    /// A loop whose body allocates through the dispatch while a collection becomes due, at
    /// several distances of the trigger, and stores into an Array that the plain loop makes and
    /// whose growth the dispatch makes: the plain loop runs nothing while one is due, so the
    /// collections run where the dispatch alone runs them. Then the trigger at every 16th byte
    /// of the first 2048 bytes a run allocates (its first iterations), so that the allocations
    /// in turn make the collection due, among them the growth of `ts`, after which the loop's
    /// update and test are a plain stretch and `{ v: i }` allocates: the safe point before the
    /// stretch collects first, with the plain loop on as off.
    #[test]
    fn a_collection_due_inside_a_loop_at_every_step() {
        let source = "var adv = (function () {\n\
               var keep = [], t = 0, ts = [];\n\
               for (var i = 0; i < 8; i++) { var o = { v: i }; if (i % 3 === 0) keep.push(o); t = t + i; t = t - 1; t++; ts[i] = t; }\n\
               return keep.length * 1000 + t + ts.length * 100000;\n\
             })();\n\
             adv;";
        let mut pair = agent_pair(100);
        for trigger in [0, 64, 256, 512, 1024, 2048, 4096, 8192, 16384] {
            let (on, off) = readings_of(&mut pair, source, limits().steps_per_entry, Some(trigger));
            assert_eq!(on, off, "a collection due {trigger} bytes after the parse");
        }
        let scripts = parse_both(&mut pair, source);
        let before = pair[0].0.heap.accounting.since_collection();
        run_both(
            &mut pair,
            &scripts,
            limits().steps_per_entry,
            Some(u64::MAX >> 1),
        );
        let made = pair[0]
            .0
            .heap
            .accounting
            .since_collection()
            .saturating_sub(before);
        assert!(made > 0);
        for trigger in (0..made.min(2048)).step_by(16) {
            let (on, off) = run_both(&mut pair, &scripts, limits().steps_per_entry, Some(trigger));
            assert_eq!(
                on, off,
                "a collection due {trigger} bytes after the entry's start"
            );
        }
        assert!(pair[0].0.heap.collections > 0);
        every_step(source, 100, Some(1024));
    }

    /// A push on a full operand stack by each instruction that pushes (`Number`, `GetLocal`,
    /// `GetLocalChecked`, `Dup`) at every depth up to 20, and of the value of a store into an
    /// Array above its object and key: the dispatch grows the stack with its charge, so the
    /// high water of the heap during the entry is the same on and off.
    #[test]
    fn a_push_on_a_full_operand_stack_at_every_depth() {
        let mut pair = agent_pair(100);
        for depth in 1..=20 {
            let nest = |inner: &str, each: &str| {
                let mut text = String::from(inner);
                for _ in 0..depth {
                    text = format!("{each}+({text})");
                }
                text
            };
            let sources = [
                format!(
                    "var adv = (function (x) {{ return {}; }})(1); adv;",
                    nest("x", "1")
                ),
                format!(
                    "var adv = (function (x) {{ return {}; }})(1); adv;",
                    nest("x", "x")
                ),
                format!(
                    "var adv = (function (x) {{ var r = 0; for (let z = x; z < x + 1; z++) {{ r = {}; }} return r; }})(1); adv;",
                    nest("z", "z")
                ),
                format!(
                    "var adv = (function (x) {{ var y = x; return {}; }})(1); adv;",
                    nest("y++", "1")
                ),
                format!(
                    "var adv = (function (x) {{ var a = []; for (var i = 0; i < 2; i++) a[i] = {}; return a[1]; }})(1); adv;",
                    nest("i", "x")
                ),
            ];
            for source in &sources {
                let (on, off) = readings_of(&mut pair, source, limits().steps_per_entry, None);
                assert_eq!(on, off, "{source}");
                assert!(on.starts_with("normal Ok("), "{source}: {on}");
            }
        }
        every_path(&pair, "the pushes");
    }

    /// The first relational comparison of an agent, whose kept stack has no room at all (a
    /// realm leaves room there; the test takes it away, as before the first realm), ended by
    /// the step budget at each step of the run on new agents: the dispatch's `IsLessThan` keeps
    /// its first primitive there and grows it, so the plain loop hands the comparison back.
    /// Then comparisons and stores in a callback that a builtin runs while it keeps values on
    /// the kept stack, at several depths of such builtins: the kept stack's room and the heap's
    /// readings are the same on and off.
    #[test]
    fn the_kept_stack_full_during_a_plain_stretch() {
        let first = "var adv = (function () { var a = 1, b = 2; return (a < b) + ',' + (a >= b); })(); adv;";
        let emptied = || {
            let mut pair = agent_pair(100);
            for (agent, _) in &mut pair {
                agent.kept = Vec::new();
            }
            pair
        };
        let mut whole = emptied();
        let (on, off) = readings_of(&mut whole, first, limits().steps_per_entry, None);
        assert_eq!(on, off, "the first comparison");
        assert!(on.starts_with("normal Ok(String(\"true,false\"))"), "{on}");
        assert!(whole[0].0.kept.capacity() > 0, "{on}");
        assert!(whole[0].0.plain_steps > 0 && whole[0].0.plain_handed > 0);
        for steps in 0..=whole[0].0.steps {
            let (on, off) = readings_of(&mut emptied(), first, steps, None);
            assert_eq!(on, off, "the first comparison: {steps} steps");
        }
        let mut pair = agent_pair(100);
        assert_eq!(pair[0].0.kept.capacity(), pair[1].0.kept.capacity());
        for depth in 1..=6 {
            let mut body = String::from(
                "var t = 0, w = []; for (var i = 0; i < 3; i++) { if (i < 2) t++; if (i >= 1) t--; w[i] = t; } adv = adv + t + w.length;",
            );
            for _ in 0..depth {
                body = format!(
                    "[1, 2].forEach(function (v) {{ var u = v; if (u <= 1) {{ {body} }} }});"
                );
            }
            let source = format!("var adv = 0; {body} adv;");
            let (on, off) = readings_of(&mut pair, &source, limits().steps_per_entry, None);
            assert_eq!(on, off, "{source}");
        }
        for depth in 1..=4 {
            let source = format!(
                "var adv = 0; var keep = []; for (var d = 0; d < {depth}; d++) keep.push(d);\n\
                 keep.reduce(function (acc, v) {{ var x = acc; for (var i = 0; i < 2; i++) {{ if (x < v) x++; }} adv = x; return x; }}, 0);\n\
                 adv;"
            );
            let (on, off) = readings_of(&mut pair, &source, limits().steps_per_entry, None);
            assert_eq!(on, off, "{source}");
        }
        // A sort holds its list in a room of the kept stack, which its growth can fill
        // exactly; its comparator then runs with the kept stack full, and a sort inside the
        // comparator takes a room of its own, charged against the room the stack has then.
        // Nothing is made after the sorts, so the high water of the entry is read while a
        // comparator runs.
        for length in 1..=40 {
            let source = format!(
                "var inner = [1, 2, 3], by = function (p, q) {{ return p - q; }};\n\
                 var adv = (function () {{ var a = []; for (var i = 0; i < {length}; i++) a.push({length} - i);\n\
                 a.sort(function (x, y) {{ var r = x < y ? -1 : (x > y ? 1 : 0); inner.sort(by); return r; }});\n\
                 return a[0] * 1000 + a[a.length - 1]; }})(); adv;"
            );
            let (on, off) = readings_of(&mut pair, &source, limits().steps_per_entry, None);
            assert_eq!(on, off, "{source}");
        }
        every_path(&pair, "the comparisons in callbacks");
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
    /// stores with it on and none with it off, and plain instructions with no plain one after
    /// them go to the dispatch alone.
    #[test]
    fn a_put_into_the_room_of_an_array_runs_what_the_dispatch_runs() {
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
            assert!(on.plain_puts > 0 && on.plain_lone > 0, "{source}");
            assert_eq!([off.plain_puts, off.plain_lone], [0, 0], "{source}");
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
        for steps in 0..=total {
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
            if steps == total {
                assert_eq!(on.plain_puts, 1);
                assert!(on.plain_handed > 0 && on.plain_lone > 0);
            }
        }
    }

    // The plain `PutIndex` on receivers and keys of every kind, and the entry by kind.

    /// Receivers and keys of the plain `PutIndex`, each script run whole, then ended by the
    /// step budget at every step, each run followed by a probe entry: frozen, sealed and
    /// non-extensible Arrays (a hole and the end) in sloppy and strict code; a `"length"` that
    /// is not writable; an accessor element and a non-writable one; an index setter and a
    /// non-writable index on `Array.prototype` and `Object.prototype` added during the loop and
    /// an element of `Array.prototype`; a Proxy, an Array with elements, `null` and an empty
    /// Array in the chain; a subclass of Array, an `arguments` object, `Reflect.set` with
    /// another receiver and `super[i] = v`; the keys -0, "1", 1.5, 2^32-2, 2^32-1, NaN, a
    /// Symbol, "01", -1 and Infinity; `a[a.length++] = v`, `a[i] = a` and a store inside a
    /// `for-in` over the same Array; chains of 1, 2 and 5 objects.
    const RECEIVERS_AND_KEYS: [&str; 11] = [
        "var adv = (function () {\n\
               var f = Object.freeze([1, , 3]), s = Object.seal([1, , 3]);\n\
               var n = Object.preventExtensions([1, , 3]), out = [];\n\
               for (var i = 0; i < 4; i++) { f[i] = 9; s[i] = 9; n[i] = 9; out[i] = i; }\n\
               return [f.join(), s.join(), n.join(), f.length, s.length, n.length, out.length].join('/');\n\
             })(); adv;",
        "var adv = (function () {\n\
               'use strict';\n\
               var f = Object.freeze([1, , 3]), s = Object.seal([1, , 3]);\n\
               var n = Object.preventExtensions([1, , 3]), out = [], e = 0;\n\
               for (var i = 0; i < 4; i++) {\n\
                 try { f[i] = 9; } catch (x) { e++; }\n\
                 try { s[i] = 9; } catch (x) { e++; }\n\
                 try { n[i] = 9; } catch (x) { e++; }\n\
                 out[i] = e;\n\
               }\n\
               return [f.join(), s.join(), n.join(), out.join()].join('/');\n\
             })(); adv;",
        "var adv = (function () {\n\
               var a = [1, , 3], out = [];\n\
               Object.defineProperty(a, 'length', { writable: false });\n\
               for (var i = 0; i < 5; i++) { a[i] = 7; out[i] = a.length; }\n\
               var r = (function () {\n\
                 'use strict'; var b = [1, 2], k = 0;\n\
                 Object.defineProperty(b, 'length', { writable: false });\n\
                 for (var j = 0; j < 4; j++) { try { b[j] = 5; } catch (x) { k++; } }\n\
                 return k + ':' + b.join();\n\
               })();\n\
               return a.join() + '/' + out.join() + '/' + r;\n\
             })(); adv;",
        "var adv = (function () {\n\
               var log = [], a = [0, 1, 2, 3];\n\
               Object.defineProperty(a, 1, { get: function () { return 'g'; },\n\
                 set: function (v) { log.push('s' + v); }, configurable: true });\n\
               Object.defineProperty(a, 2, { value: 2, writable: false });\n\
               for (var i = 0; i < 5; i++) { a[i] = i * 10; }\n\
               return a.join() + '/' + log.join();\n\
             })(); adv;",
        "var adv = (function () {\n\
               var log = [], a = [], b = [], c = [];\n\
               for (var i = 0; i < 6; i++) {\n\
                 if (i === 2) Object.defineProperty(Array.prototype, 4,\n\
                   { set: function (v) { log.push('A' + v); }, configurable: true });\n\
                 if (i === 3) Object.defineProperty(Object.prototype, 5,\n\
                   { value: 'ro', writable: false, configurable: true });\n\
                 a[i] = i; b[b.length] = i;\n\
               }\n\
               delete Array.prototype[4]; delete Object.prototype[5];\n\
               c[0] = 1; c[1] = 2;\n\
               return a.join() + '/' + b.join() + '/' + c.join() + '/' + log.join() + '/' + a.length;\n\
             })(); adv;",
        "var adv = (function () {\n\
               var a = [], b = [];\n\
               for (var i = 0; i < 4; i++) { if (i === 2) Array.prototype[3] = 'p'; a[i] = i; }\n\
               Array.prototype.length = 0;\n\
               for (var j = 0; j < 3; j++) b[j] = j;\n\
               return a.join() + '/' + b.join();\n\
             })(); adv;",
        "var adv = (function () {\n\
               var log = [];\n\
               var px = new Proxy({}, { set: function (t, k, v, r) { log.push('P' + String(k));\n\
                 return Reflect.set(t, k, v, r); } });\n\
               var a = []; Object.setPrototypeOf(a, px);\n\
               var b = []; Object.setPrototypeOf(b, [ , , 'x']);\n\
               var c = []; Object.setPrototypeOf(c, null);\n\
               var d = []; Object.setPrototypeOf(d, []);\n\
               for (var i = 0; i < 4; i++) { a[i] = i; b[i] = i; c[i] = i; d[i] = i; }\n\
               var j = Array.prototype.join;\n\
               return log.join() + '/' + j.call(a) + '/' + j.call(b) + '/' + j.call(c) + '/' + j.call(d);\n\
             })(); adv;",
        "var adv = (function () {\n\
               class Sub extends Array {}\n\
               var s = new Sub(), args = (function () { return arguments; })(1, 2);\n\
               var o = [], other = [];\n\
               class B { put(i, v) { super[i] = v; } }\n\
               var bb = new B();\n\
               for (var i = 0; i < 4; i++) {\n\
                 s[i] = i; args[i] = i; Reflect.set(o, i, i, other); bb.put(i, i); o[i + 4] = i;\n\
               }\n\
               var j = Array.prototype.join;\n\
               return [s.length, j.call(s), args.length, j.call(args), o.join(), other.join(), bb[2]].join('/');\n\
             })(); adv;",
        "var adv = (function () {\n\
               var a = [0, 1, 2], b = [], sym = Symbol('s');\n\
               var keys = [-0, '1', 1.5, 4294967295, NaN, sym, '01', 3, -1, Infinity, 4];\n\
               for (var i = 0; i < keys.length; i++) { var k = keys[i]; a[k] = i; }\n\
               b[4294967294] = 1; b[0] = 2;\n\
               return [a.length, a.join(), a[1.5], a[4294967295], a.NaN, a[sym], a['01'], a[-1],\n\
                 a.Infinity, Object.keys(a).length, b.length, b[0], 1 / Object.keys(a).indexOf('0')].join('/');\n\
             })(); adv;",
        "var adv = (function () {\n\
               var a = [], b = [1, 2, 3], seen = [], c = [1, 2, 3];\n\
               for (var i = 0; i < 6; i++) { a[a.length++] = i; }\n\
               for (var j = 0; j < 3; j++) { b[j] = b; }\n\
               for (var k in c) { c[c.length] = k; seen[seen.length] = k; if (seen.length > 5) break; c[k] = 0; }\n\
               return [a.length, a.join(), b[0] === b, b.length, c.join(), seen.join()].join('/');\n\
             })(); adv;",
        "var adv = (function () {\n\
               var p1 = Object.create(null), a1 = []; Object.setPrototypeOf(a1, p1);\n\
               var a2 = [];\n\
               var q = Object.create(Object.create(Object.create(Array.prototype)));\n\
               var a5 = []; Object.setPrototypeOf(a5, q);\n\
               for (var i = 0; i < 3; i++) { a1[i] = i; a2[i] = i; a5[i] = i; }\n\
               return [a1.length, a2.length, a5.length, a5[2], a1[1]].join();\n\
             })(); adv;",
    ];

    /// [`RECEIVERS_AND_KEYS`]: frozen, sealed, non-extensible and a `"length"` not writable.
    #[test]
    fn puts_on_frozen_sealed_and_fixed_arrays_at_every_step() {
        for source in &RECEIVERS_AND_KEYS[0..3] {
            every_step(source, 100, None);
        }
    }

    /// [`RECEIVERS_AND_KEYS`]: accessor and read-only elements, indices on the prototypes.
    #[test]
    fn puts_past_accessors_and_indices_of_the_prototypes_at_every_step() {
        for source in &RECEIVERS_AND_KEYS[3..6] {
            every_step(source, 100, None);
        }
    }

    /// [`RECEIVERS_AND_KEYS`]: exotic chains, receivers that are not Arrays or not the target.
    #[test]
    fn puts_on_exotic_chains_and_receivers_at_every_step() {
        for source in &RECEIVERS_AND_KEYS[6..8] {
            every_step(source, 100, None);
        }
    }

    /// [`RECEIVERS_AND_KEYS`]: the keys, the stores into the Array being read and the chains of 1,
    /// 2 and 5 objects.
    #[test]
    fn puts_at_keys_and_chains_at_every_step() {
        for source in &RECEIVERS_AND_KEYS[8..11] {
            every_step(source, 100, None);
        }
    }

    /// A store into an Array at its end at every fill of its storage, up to and past three
    /// growths, of Numbers, fresh Strings and objects held by nothing else: run whole, then with
    /// a collection due at every 32nd byte the run makes, then ended by the memory budget one
    /// byte short of every 8th byte the run grows the heap by. The outcome, the steps, the
    /// heap's reading, its high water, the live reading, the collections and the kept stack's
    /// room are the same with the plain loop on and off, and the values stored are read back.
    #[test]
    fn stores_at_the_end_at_every_fill_byte_and_collection() {
        let source = "var adv = (function () {\n\
               var a = [], s = [], t = [];\n\
               for (var i = 0; i < 12; i++) { a[i] = i; s[s.length] = 'k' + i; t[i] = { v: i }; }\n\
               var sum = 0; for (var j = 0; j < 12; j++) sum = sum + t[j].v + a[j];\n\
               return sum + ':' + s.join('').length + ':' + a.length;\n\
             })(); adv;";
        let mut pair = agent_pair(100);
        let scripts = parse_both(&mut pair, source);
        let before = pair[0].0.heap.accounting.since_collection();
        let (on, off) = run_both(&mut pair, &scripts, limits().steps_per_entry, None);
        assert_eq!(on, off, "the whole run");
        assert!(on.starts_with("normal Ok(String(\"132:"), "{on}");
        every_path(&pair, source);
        let made = pair[0]
            .0
            .heap
            .accounting
            .since_collection()
            .saturating_sub(before);
        assert!(made > 0);
        for trigger in (0..made).step_by(32) {
            let (on, off) = run_both(&mut pair, &scripts, limits().steps_per_entry, Some(trigger));
            assert_eq!(on, off, "a collection due {trigger} bytes on");
            assert!(on.starts_with("normal Ok(String(\"132:"), "{trigger}: {on}");
        }
        let used = pair[0].0.heap.accounting.used();
        let (on, off) = run_both(&mut pair, &scripts, limits().steps_per_entry, None);
        assert_eq!(on, off);
        let grown = pair[0].0.heap.accounting.used().saturating_sub(used);
        assert!(grown > 0);
        for extra in (7..grown).step_by(8) {
            let used = pair[0].0.heap.accounting.used();
            assert_eq!(used, pair[1].0.heap.accounting.used(), "{extra}");
            for (agent, _) in &mut pair {
                agent.heap.accounting.set_limit(used + extra);
            }
            let (on, off) = run_both(&mut pair, &scripts, limits().steps_per_entry, None);
            assert_eq!(on, off, "{extra} bytes of room");
        }
    }

    /// A collection made due by an allocation right before a plain stretch that drops the
    /// last references to an object (a local written over and an element stored over in
    /// place), at every 8th byte the run makes: the safe point before the stretch collects
    /// while the object is still held, with the plain loop on as off, so the live reading and
    /// the heap's reading after the entry are the same. A safe point moved behind the stretch
    /// would collect after the object was dropped and free it.
    #[test]
    fn a_collection_due_before_a_stretch_that_drops_an_object() {
        let source = "var adv = (function () {\n\
               var p = { a: [1, 2, 3] }, q = 0, t = 0, keep = [0, 0];\n\
               for (var i = 0; i < 3; i++) { q = { b: [i, i] }; p = q; keep[0] = q; keep[1] = 0; q = 0; t = t + 1; }\n\
               return t + p.b[0];\n\
             })(); adv;";
        let mut pair = agent_pair(100);
        let scripts = parse_both(&mut pair, source);
        let before = pair[0].0.heap.accounting.since_collection();
        let (on, off) = run_both(&mut pair, &scripts, limits().steps_per_entry, None);
        assert_eq!(on, off, "the whole run");
        assert!(on.starts_with("normal Ok(Number(5"), "{on}");
        assert!(pair[0].0.plain_puts > 0 && pair[0].0.plain_steps > 0);
        let made = pair[0]
            .0
            .heap
            .accounting
            .since_collection()
            .saturating_sub(before);
        let collections = pair[0].0.heap.collections;
        for trigger in (0..made).step_by(8) {
            let (on, off) = run_both(&mut pair, &scripts, limits().steps_per_entry, Some(trigger));
            assert_eq!(on, off, "a collection due {trigger} bytes on");
        }
        assert!(pair[0].0.heap.collections > collections);
    }

    /// The entry by kind: a `catch` and a `finally` whose first instructions are plain, a
    /// `finally` entered by a `return`, a generator resumed where a plain stretch starts,
    /// stretches of exactly one and two plain instructions between calls of a global function,
    /// a conditional and `continue` that jump into the middle of a stretch, and a `switch` that
    /// falls through: each run whole and ended by the step budget at every step, with the plain
    /// loop on and off.
    #[test]
    fn the_entry_by_kind_at_every_step() {
        let scripts = [
            "var adv = (function () {\n\
               var t = 0, a = [], e = 0;\n\
               for (var i = 0; i < 3; i++) {\n\
                 try { if (i === 1) throw i; t = t + 1; } catch (x) { e = x; e++; a[i] = e; }\n\
                 finally { t = t + 10; a[i] = t; }\n\
               }\n\
               function f() { try { return t; } finally { t++; t = t + 1; a[3] = t; } }\n\
               return [f(), t, e, a.join()].join('/');\n\
             })(); adv;",
            "var adv = (function () {\n\
               function* g() { var s = 0, o = []; for (;;) { var v = yield s; s = s + v; s++; o[o.length] = s;\n\
                 if (s > 20) return o.join(); } }\n\
               var it = g(), r; it.next();\n\
               for (var k = 0; k < 6; k++) r = it.next(k);\n\
               return String(r.value) + ':' + r.done;\n\
             })(); adv;",
            "function id(v) { return v; }\n\
             var adv = (function () {\n\
               var x = 0, y = 1, a = [];\n\
               for (var i = 0; i < 3; i++) { x = id(x) + 1; y = id(x, y); a[i] = id(i); id(a[i]); }\n\
               return x + ':' + y + ':' + a.join();\n\
             })(); adv;",
            "var adv = (function () {\n\
               var r = 0, a = [];\n\
               for (var i = 0; i < 8; i++) {\n\
                 r = r + (i < 4 ? 1 : 2);\n\
                 if (i === 5) continue;\n\
                 switch (i) { case 1: r++; case 2: r = r + 2; break; default: a[a.length] = i; }\n\
               }\n\
               return r + ':' + a.join();\n\
             })(); adv;",
        ];
        for source in scripts {
            every_step(source, 100, None);
        }
    }
}

#[cfg(test)]
#[cfg(feature = "collect-every-safe-point")]
mod collect_tests {
    use crate::host::hooks::test_host::{agent_with_realm_and, limits};
    use crate::{Outcome, Parsed, Source};

    /// With a collection asked at every safe point the plain loop runs nothing: over a loop of
    /// local arithmetic, comparisons, jumps and indexed puts, the dispatch runs every
    /// instruction and `run_plain` is never called, no instruction is read for it and none is
    /// counted as a lone plain one.
    #[test]
    fn with_a_collection_at_every_safe_point_the_plain_loop_runs_nothing() {
        let source = "(function () {\n\
               var a = [], t = 0;\n\
               for (var i = 0; i < 20; i++) { a[i] = i; if (i < 10 && i >= 2) t++; t = t + 1; }\n\
               return t + a.length;\n\
             })();";
        let (mut agent, realm) = agent_with_realm_and(limits());
        let script = match agent.parse_script(&realm, Source::Utf8(source), None) {
            Ok(Parsed::Parsed(script)) => script,
            other => panic!("{source:?} did not parse: {other:?}"),
        };
        assert!(matches!(
            agent.evaluate_script(&script),
            Ok(Outcome::Normal(_))
        ));
        assert!(agent.dispatched > 100, "{}", agent.dispatched);
        assert_eq!(
            [
                agent.plain_entries,
                agent.plain_steps,
                agent.plain_handed,
                agent.plain_lone,
                agent.plain_puts
            ],
            [0, 0, 0, 0, 0]
        );
    }
}
