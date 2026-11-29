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
        assert_eq!(pair[1].0.plain_steps, 0, "{source}");
        if cfg!(feature = "collect-every-safe-point") {
            assert_eq!(pair[0].0.plain_steps, 0, "{source}");
            return;
        }
        assert!(pair[0].0.plain_steps > 0, "{source}");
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
    /// either side.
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
               var c = 0;\n\
               for (var i = 0; i < 4; i++) { if (i >= 2) c++; if (i <= 1) c--; if (i !== 3) c++; }\n\
               var m = minf, p = inf, q = n; m--; p++; q++;\n\
               out.push(c, m, p, q, 1 / (w2 - 0));\n\
               return out.join();\n\
             })();\n\
             adv;",
            100,
            None,
        );
    }

    /// A slot a closure captured and writes from inside a loop, and a `let` of a loop captured
    /// per iteration.
    #[test]
    fn captured_slots_at_every_step() {
        every_step(
            "var adv = (function () {\n\
               var c = 0, f = function () { return c; }, r = 0;\n\
               for (var i = 0; i < 4; i++) { c = c + i; r = r + f(); }\n\
               var fs = [];\n\
               for (let j = 0; j < 3; j++) { fs.push(function () { return j; }); j = j + 0; }\n\
               return r * 100 + fs[1]() + fs[2]();\n\
             })();\n\
             adv;",
            100,
            None,
        );
    }

    /// Parameters a sloppy function's `arguments` object maps, written through either side,
    /// and a strict function's, which it does not map.
    #[test]
    fn mapped_arguments_at_every_step() {
        every_step(
            "function m(a, b) {\n\
               for (var i = 0; i < 3; i++) { a = a + 1; arguments[1] = arguments[0] + i; }\n\
               return a * 10 + b;\n\
             }\n\
             function m2(a) { arguments[0] = 5; var t = a; a = 7; return t * 10 + arguments[0]; }\n\
             function m3(a) { 'use strict'; arguments[0] = 5; var t = a; a = 7; return t * 10 + arguments[0]; }\n\
             var adv = m(1, 2) + ',' + m2(1) + ',' + m3(1);\n\
             adv;",
            100,
            None,
        );
    }

    /// A loop in a generator across a `yield`, and in an async function across an `await`.
    #[test]
    fn suspended_loops_at_every_step() {
        every_step(
            "function* g() { for (var i = 0; i < 3; i++) { var k = i; yield k; k = k + 1; } return 9; }\n\
             var adv = 0, it = g(), st;\n\
             while (!(st = it.next()).done) { adv = adv + st.value; }\n\
             async function af() { var t = 0; for (var i = 0; i < 3; i++) { t = t + i; await t; } adv = t; }\n\
             af();\n\
             adv;",
            100,
            None,
        );
    }

    /// Labelled `break` and `continue`, a `try`/`catch`/`finally` whose `finally` jumps, and a
    /// `switch` on Numbers, in function code.
    #[test]
    fn jumps_at_every_step() {
        every_step(
            "var adv = (function () {\n\
               var r = 0;\n\
               outer: for (var i = 0; i < 4; i++) {\n\
                 for (var j = 0; j < 4; j++) {\n\
                   if (j === 3) continue outer;\n\
                   if (i === 3) break outer;\n\
                   try { if (j === 1) throw j; r = r + 1; } catch (e) { r = r - 1; }\n\
                   finally { if (i === 2) continue; r = r + 2; }\n\
                 }\n\
               }\n\
               switch (r) { case 1: r = 100; break; case 2: r = 70; default: r = r + 0.5; }\n\
               return r;\n\
             })();\n\
             adv;",
            100,
            None,
        );
    }

    /// An assignment to a `let` before its declaration, in straight code and in a block a
    /// loop enters again (`SetLocalChecked` of an uninitialized slot throws), and a read
    /// before it (`GetLocalChecked`).
    #[test]
    fn uninitialized_slots_at_every_step() {
        every_step(
            "var adv = [];\n\
             (function () { try { q = 1; let q; adv.push('none'); } catch (e) { adv.push(e.name); } })();\n\
             (function () {\n\
               for (var i = 0; i < 2; i++) {\n\
                 try { if (i) { x = 5; } let x = 1; adv.push(x); } catch (e) { adv.push(e.name); }\n\
               }\n\
             })();\n\
             (function () { try { r; let r = 2; } catch (e) { adv.push(e.name); } })();\n\
             adv = adv.join();\n\
             adv;",
            100,
            None,
        );
    }

    /// Loops in script code, in a block of script code and in eval code.
    #[test]
    fn loops_in_script_and_eval_code_at_every_step() {
        every_step(
            "var adv = 0;\n\
             for (var i = 0; i < 3; i++) { adv = adv + i; }\n\
             { let b = 0; for (let j = 0; j < 3; j++) { b = b + j; } adv = adv * 10 + b; }\n\
             adv = adv + eval('var s = 0; for (var k = 0; k < 2; k++) { s = s + k; } s');\n\
             adv;",
            100,
            None,
        );
    }

    /// Loops in a class static block and in a default parameter, and over a `var` that
    /// `eval` and `with` can reach.
    #[test]
    fn loops_in_static_blocks_parameters_eval_and_with_at_every_step() {
        every_step(
            "var adv = (function () {\n\
               function e1() { var v = 0; for (var i = 0; i < 2; i++) { eval('v = v + i'); } return v; }\n\
               function w1() { var o = { i: 10 }; var i = 0; with (o) { for (i = 0; i < 2; i++) {} } return o.i * 100 + i; }\n\
               class K { static { var t = 0; for (var i = 0; i < 2; i++) t = t + i; K.t = t; } }\n\
               function dp(a = (function () { var s = 0; for (var i = 0; i < 2; i++) s = s + i; return s; })()) { return a; }\n\
               return e1() + ',' + w1() + ',' + K.t + ',' + dp();\n\
             })();\n\
             adv;",
            100,
            None,
        );
    }

    /// Recursion to the frame limit with a plain loop at each depth: the `RangeError` of
    /// `frame_depth` is caught.
    #[test]
    fn recursion_to_the_frame_limit_at_every_step() {
        every_step(
            "function rec(d) { var s = 0; for (var i = 0; i < 2; i++) s = s + i; return rec(d + 1) + s; }\n\
             var adv; try { adv = rec(0); } catch (e) { adv = e.name; }\n\
             adv;",
            8,
            None,
        );
    }

    /// A loop whose body allocates through the dispatch while a collection becomes due, at
    /// several distances of the trigger: the plain loop runs nothing while one is due, so the
    /// collections run where the dispatch alone runs them.
    #[test]
    fn a_collection_due_inside_a_loop_at_every_step() {
        let source = "var adv = (function () {\n\
               var keep = [], t = 0;\n\
               for (var i = 0; i < 8; i++) { var o = { v: i }; if (i % 3 === 0) keep.push(o); t = t + i; t = t - 1; t++; }\n\
               return keep.length * 1000 + t;\n\
             })();\n\
             adv;";
        let mut pair = agent_pair(100);
        // With a collection at every safe point the plain loop runs nothing: one trigger.
        let triggers: &[u64] = if cfg!(feature = "collect-every-safe-point") {
            &[0]
        } else {
            &[0, 64, 256, 512, 1024, 2048, 4096, 8192, 16384]
        };
        for &trigger in triggers {
            let (on, off) = readings_of(&mut pair, source, limits().steps_per_entry, Some(trigger));
            assert_eq!(on, off, "a collection due {trigger} bytes after the parse");
        }
        assert!(pair[0].0.heap.collections > 0);
        every_step(source, 100, Some(1024));
    }

    /// A push on a full operand stack by each instruction that pushes (`Number`, `GetLocal`,
    /// `GetLocalChecked`, `Dup`) at every depth up to 20: the dispatch grows the stack with its
    /// charge, so the high water of the heap during the entry is the same on and off.
    #[test]
    fn a_push_on_a_full_operand_stack_at_every_depth() {
        let mut pair = agent_pair(100);
        for depth in 1..=20 {
            // With a collection at every safe point the plain loop runs nothing: the depths
            // where the stack grows only.
            if cfg!(feature = "collect-every-safe-point") && depth % 8 != 0 {
                continue;
            }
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
            ];
            for source in &sources {
                let (on, off) = readings_of(&mut pair, source, limits().steps_per_entry, None);
                assert_eq!(on, off, "{source}");
                assert!(on.starts_with("normal Ok("), "{source}: {on}");
            }
        }
        if !cfg!(feature = "collect-every-safe-point") {
            assert!(pair[0].0.plain_steps > 0);
        }
    }

    /// The first relational comparison of an agent, whose kept stack has no room at all, and
    /// comparisons in a callback that a builtin runs while it keeps values on the kept stack,
    /// at several depths of such builtins: the kept stack's room and the heap's readings are
    /// the same on and off.
    #[test]
    fn the_kept_stack_full_during_a_plain_stretch() {
        let mut pair = agent_pair(100);
        assert_eq!(pair[0].0.kept.capacity(), pair[1].0.kept.capacity());
        let (on, off) = readings_of(
            &mut pair,
            "var adv = (function () { var a = 1, b = 2; return (a < b) + ',' + (a >= b); })(); adv;",
            limits().steps_per_entry,
            None,
        );
        assert_eq!(on, off, "the first comparison");
        for depth in 1..=6 {
            if cfg!(feature = "collect-every-safe-point") && depth > 2 {
                break;
            }
            let mut body = String::from(
                "var t = 0; for (var i = 0; i < 3; i++) { if (i < 2) t++; if (i >= 1) t--; } adv = adv + t;",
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
            if cfg!(feature = "collect-every-safe-point") && depth > 2 {
                break;
            }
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
        // With a collection at every safe point the plain loop runs nothing, and a sort
        // collects at every instruction of its comparator: none.
        let longest = if cfg!(feature = "collect-every-safe-point") {
            0
        } else {
            40
        };
        for length in 1..=longest {
            let source = format!(
                "var inner = [1, 2, 3], by = function (p, q) {{ return p - q; }};\n\
                 var adv = (function () {{ var a = []; for (var i = 0; i < {length}; i++) a.push({length} - i);\n\
                 a.sort(function (x, y) {{ var r = x < y ? -1 : (x > y ? 1 : 0); inner.sort(by); return r; }});\n\
                 return a[0] * 1000 + a[a.length - 1]; }})(); adv;"
            );
            let (on, off) = readings_of(&mut pair, &source, limits().steps_per_entry, None);
            assert_eq!(on, off, "{source}");
        }
    }
}
