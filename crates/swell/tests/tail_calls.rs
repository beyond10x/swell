//! Calls in tail position of strict function code (`docs/design/engine.md`, section 3, "Tail
//! calls"; ECMA-262 15.10, `#sec-tail-position-calls`, `#sec-preparefortailcall`): the call runs
//! in the frame of its caller, and every limit of the host interface (decisions 2 and 12) is
//! still kept: the step budget, `frame_depth`, `reentry_depth`, the interrupt and
//! `memory_bytes`. The positions the compiler marks are held by the compiler's own test
//! (`a_call_is_a_tail_call_only_where_the_draft_says`) and test262 holds the rest of the
//! behaviour; the tests here hold what test262 does not: a limit, a charge and a frame that must
//! not be replaced. Run also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use std::cell::RefCell;
use std::thread;
use std::time::Duration;

use support::host::{TestHost, agent_with, limits};
use support::script::{Outcome, define_function, eval_text, run};
use swell::{Abrupt, AgentState, Completion, Cx, HostCall, InterruptHandle, Termination, Value};

/// The depth of a recursion: 2,000; 50 with the feature `collect-every-safe-point`, where every
/// safe point collects the whole heap. With `frame_depth` 8 a recursion of 50 already shows the
/// replacement.
const CALLS: u32 = if cfg!(feature = "collect-every-safe-point") {
    50
} else {
    2_000
};

/// The `steps_per_entry` of the step test: 20,000; 500 in the collect mode.
const STEP_LIMIT: u64 = if cfg!(feature = "collect-every-safe-point") {
    500
} else {
    20_000
};

/// The call of the host function on which it sets the flag: the 1,000th; the 20th in the collect
/// mode.
const INTERRUPT_AFTER: u32 = if cfg!(feature = "collect-every-safe-point") {
    20
} else {
    1_000
};

/// The frames the memory test leaves room for above the realm: 100; 20 in the collect mode,
/// where the recursion is 50 deep.
const ROOM_FRAMES: u64 = if cfg!(feature = "collect-every-safe-point") {
    20
} else {
    100
};

/// The room of the probe that reads what a frame costs: about 600 frames; about 50 in the
/// collect mode.
const PROBE_ROOM: u64 = if cfg!(feature = "collect-every-safe-point") {
    24 * 1_024
} else {
    256 * 1_024
};

/// What the memory test's script itself needs above the frames: its function, its names and its
/// text.
const SCRIPT_ROOM: u64 = 8 * 1_024;

fn limits_with_depth(frame_depth: u32) -> swell::Limits {
    let mut limits = limits();
    limits.frame_depth = frame_depth;
    limits
}

fn normal(text: &str) -> Outcome {
    Outcome::Normal(text.to_string())
}

fn range_error() -> Outcome {
    Outcome::Throw("RangeError".to_string())
}

/// HOST-226: with `frame_depth` 8, `"use strict"; function f(n) { return n === 0 ? 0 : f(n -
/// 1); } f(m)` answers `Normal(0)` for any `m`, and `"use strict"; function f(n) { return n ===
/// 0 ? 0 : 1 + f(n - 1); } f(m)` with an `m` above 8 answers `Throw` of a `RangeError` of its
/// realm. The same recursion in sloppy code throws; a recursion through the body of a `for`-`in`
/// statement, a replaced position, ends normally.
#[test]
fn host_226_a_tail_recursion_past_frame_depth_ends_normally() {
    let tail = "function f(n) { return n === 0 ? 0 : f(n - 1); }";
    let not_tail = "function f(n) { return n === 0 ? 0 : 1 + f(n - 1); }";
    let in_for_in =
        "function f(n) { if (n === 0) return 0; for (var k in { a: 1 }) { return f(n - 1); } }";
    for m in [1, 7, CALLS] {
        assert_eq!(
            run(
                limits_with_depth(8),
                &format!("\"use strict\"; {tail} f({m});")
            ),
            normal("0"),
            "tail, m {m}"
        );
        assert_eq!(
            run(
                limits_with_depth(8),
                &format!("\"use strict\"; {in_for_in} f({m});")
            ),
            normal("0"),
            "for-in, m {m}"
        );
    }
    for m in [9, CALLS] {
        assert_eq!(
            run(
                limits_with_depth(8),
                &format!("\"use strict\"; {not_tail} f({m});")
            ),
            range_error(),
            "not in tail position, m {m}"
        );
        assert_eq!(
            run(limits_with_depth(8), &format!("{tail} f({m});")),
            range_error(),
            "sloppy, m {m}"
        );
    }
    // The error is the realm's own RangeError.
    assert_eq!(
        run(
            limits_with_depth(8),
            &format!(
                "\"use strict\"; {not_tail} var r; try {{ f({CALLS}); }} catch (e) {{ r = e instanceof RangeError; }} r;"
            )
        ),
        normal("true")
    );
}

/// HOST-227: with `steps_per_entry` n, `"use strict"; function f() { return f(); } try { f(); }
/// catch (e) { x = 1; }` answers `Terminated(StepBudget)`, `last_entry_steps()` reads n and the
/// global `x` stays `undefined`, for any n; a `finally` block does not run either. `frame_depth`
/// is 8, so that without the replacement the `RangeError` would reach the `catch` block first.
#[test]
fn host_227_a_tail_recursion_that_never_ends_ends_in_the_step_budget() {
    let mut limits = limits_with_depth(8);
    limits.steps_per_entry = STEP_LIMIT;
    let mut agent = agent_with(limits).unwrap();
    let realm = support::host::realm(&mut agent);
    let source = "\"use strict\"; var x, y; function f() { return f(); } \
                  try { f(); } catch (e) { x = 1; } finally { y = 1; }";
    assert_eq!(
        eval_text(&mut agent, &realm, source),
        Outcome::Terminated(Termination::StepBudget)
    );
    assert_eq!(agent.last_entry_steps(), Ok(STEP_LIMIT));
    assert_eq!(agent.state(), AgentState::Alive);
    assert_eq!(eval_text(&mut agent, &realm, "x;"), normal("undefined"));
    assert_eq!(eval_text(&mut agent, &realm, "y;"), normal("undefined"));
}

thread_local! {
    /// The handle the host functions of the interrupt tests set.
    static HANDLE: RefCell<Option<InterruptHandle>> = const { RefCell::new(None) };
}

fn interrupt() {
    HANDLE.with(|slot| {
        if let Some(handle) = slot.borrow().as_ref() {
            handle.interrupt();
        }
    });
}

/// A host function that counts its calls and sets the flag on the [`INTERRUPT_AFTER`]th, then
/// answers `Ok(undefined)`.
fn interrupt_on_count(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    cx.host_mut().count += 1;
    if cx.host_mut().count == INTERRUPT_AFTER {
        interrupt();
    }
    Ok(Value::Undefined)
}

/// A host function that sets the flag and answers `Ok(undefined)`.
fn interrupt_then_return(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    cx.host_mut().count += 1;
    interrupt();
    Ok(Value::Undefined)
}

/// A host function that sets the flag and answers `Err(Abrupt::Throw(2))`.
fn interrupt_then_throw(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    cx.host_mut().count += 1;
    interrupt();
    Err(Abrupt::Throw(Value::Number(2.0)))
}

/// HOST-228: `interrupt()` called from another thread while `"use strict"; function f() { return
/// f(); } f();` runs answers `Terminated(Interrupted)` with `is_set()` false after (the HOST-90
/// form: no backward jump, so the call is the loop's only check); and called by a host function
/// in tail position (`"use strict"; function f() { return h(); } f();` with `h` setting the flag
/// and answering `Ok` or `Err(Abrupt::Throw(v))`, and a recursion that reaches `h` on its
/// [`INTERRUPT_AFTER`]th call) answers `Terminated(Interrupted)` with `is_set()` false after.
#[test]
fn host_228_an_interrupt_ends_a_loop_of_tail_calls() {
    // From another thread.
    let mut limits = limits_with_depth(8);
    limits.steps_per_entry = 1 << 62;
    let mut agent = agent_with(limits).unwrap();
    let realm = support::host::realm(&mut agent);
    let handle = agent.interrupt_handle();
    let from_thread = handle.clone();
    let interrupter = thread::spawn(move || {
        thread::sleep(Duration::from_millis(50));
        from_thread.interrupt();
    });
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "\"use strict\"; function f() { return f(); } f();"
        ),
        Outcome::Terminated(Termination::Interrupted)
    );
    interrupter.join().unwrap();
    assert!(!handle.is_set());
    assert!(agent.last_entry_steps().unwrap() > 0);
    assert_eq!(agent.state(), AgentState::Alive);

    // A host function in tail position.
    let forms: [(&str, swell::HostFn<TestHost>); 2] = [
        ("answers Ok", interrupt_then_return),
        ("answers Err", interrupt_then_throw),
    ];
    for (form, h) in forms {
        let mut agent = agent_with(limits_with_depth(8)).unwrap();
        let realm = support::host::realm(&mut agent);
        define_function(&mut agent, &realm, "h", 0, h, false);
        let handle = agent.interrupt_handle();
        HANDLE.with(|slot| slot.replace(Some(handle.clone())));
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                "\"use strict\"; var x; function f() { return h(); } try { f(); } catch (e) { x = 1; }"
            ),
            Outcome::Terminated(Termination::Interrupted),
            "{form}"
        );
        assert!(!handle.is_set(), "{form}");
        assert_eq!(agent.host().count, 1, "{form}");
        handle.clear();
        assert_eq!(
            eval_text(&mut agent, &realm, "x;"),
            normal("undefined"),
            "{form}"
        );
    }

    // A recursion of tail calls that ends in a host function, called over and over.
    let mut agent = agent_with(limits_with_depth(8)).unwrap();
    let realm = support::host::realm(&mut agent);
    define_function(&mut agent, &realm, "h", 0, interrupt_on_count, false);
    let handle = agent.interrupt_handle();
    HANDLE.with(|slot| slot.replace(Some(handle.clone())));
    let source = format!(
        "\"use strict\"; function f(n) {{ return n === 0 ? h() : f(n - 1); }} \
         for (var i = 0; i < {}; i++) f(5);",
        2 * INTERRUPT_AFTER
    );
    assert_eq!(
        eval_text(&mut agent, &realm, &source),
        Outcome::Terminated(Termination::Interrupted)
    );
    assert_eq!(agent.host().count, INTERRUPT_AFTER);
    assert!(!handle.is_set());
    assert_eq!(agent.state(), AgentState::Alive);
}

/// The source of the memory test's recursion, `m` calls, written in five columns so that two
/// agents hold scripts of one length.
fn recursion(m: u32) -> String {
    format!("\"use strict\"; function f(n) {{ return n === 0 ? 0 : f(n - 1); }} f({m:>5});")
}

/// The bytes of one frame of the recursion `var d = 0; function f() { d++; return 1 + f(); }`,
/// read as the room of a probe agent over the depth it reached before `MemoryBudget`.
fn frame_cost(realm_bytes: u64) -> u64 {
    let mut limits = limits();
    limits.frame_depth = 1 << 30;
    limits.steps_per_entry = 1 << 40;
    limits.memory_bytes = realm_bytes + PROBE_ROOM;
    let mut agent = agent_with(limits).unwrap();
    let realm = support::host::realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var d = 0; function f() { d++; return 1 + f(); } f();"
        ),
        Outcome::Terminated(Termination::MemoryBudget)
    );
    let Outcome::Normal(depth) = eval_text(&mut agent, &realm, "d;") else {
        panic!("d does not answer");
    };
    let depth: u64 = depth.parse().unwrap();
    assert!(depth > 10, "the probe reached {depth} frames");
    PROBE_ROOM / depth
}

/// The bytes an agent with the test limits holds after `create_realm` and a collection.
fn realm_bytes() -> u64 {
    let mut agent = agent_with(limits()).unwrap();
    let _realm = support::host::realm(&mut agent);
    agent.collect().unwrap();
    agent.heap_bytes().unwrap()
}

/// An agent whose `memory_bytes` leaves room for `frames` frames and the script above its realm.
fn agent_with_room(
    realm_bytes: u64,
    frames: u64,
    per_frame: u64,
) -> (swell::Agent<TestHost>, swell::Realm) {
    let mut limits = limits();
    limits.memory_bytes = realm_bytes + SCRIPT_ROOM + frames * per_frame;
    let mut agent = agent_with(limits).unwrap();
    let realm = support::host::realm(&mut agent);
    (agent, realm)
}

/// The charge of a frame: a tail recursion of [`CALLS`] calls in an agent whose `memory_bytes`
/// leaves room for about [`ROOM_FRAMES`] frames above its realm ends in `Normal`, the same
/// recursion not in tail position ends in `Terminated(MemoryBudget)`, and `heap_bytes()` after
/// `collect()` equals that after `CALLS / 5` calls: the recursion holds one frame's bytes, not
/// one per call.
#[test]
fn a_tail_recursion_holds_one_frame_of_memory() {
    let realm_bytes = realm_bytes();
    let per_frame = frame_cost(realm_bytes);
    println!("a frame costs about {per_frame} bytes, room for {ROOM_FRAMES}");
    assert!(
        u64::from(CALLS) > ROOM_FRAMES,
        "the recursion must pass the room"
    );

    let mut heap = Vec::new();
    for m in [CALLS, CALLS / 5] {
        let (mut agent, realm) = agent_with_room(realm_bytes, ROOM_FRAMES, per_frame);
        assert_eq!(
            eval_text(&mut agent, &realm, &recursion(m)),
            normal("0"),
            "{m} calls"
        );
        agent.collect().unwrap();
        heap.push(agent.heap_bytes().unwrap());
    }
    assert_eq!(
        heap[0],
        heap[1],
        "heap after {CALLS} calls and after {}",
        CALLS / 5
    );

    let (mut agent, realm) = agent_with_room(realm_bytes, ROOM_FRAMES, per_frame);
    let not_tail = format!(
        "\"use strict\"; function f(n) {{ return n === 0 ? 0 : 1 + f(n - 1); }} f({CALLS});"
    );
    assert_eq!(
        eval_text(&mut agent, &realm, &not_tail),
        Outcome::Terminated(Termination::MemoryBudget)
    );
}

/// The frames the story does not replace keep their frame:
///
/// - a function called with `new` that returns a call answers its `this` object when the call
///   answers a primitive and the callee's object when it answers one, and its call of another
///   function takes a frame of its own (with `frame_depth` 2 the call is a `RangeError`, where
///   a plain function's tail call is not);
/// - with `frame_depth` 8 each of these recursions throws a `RangeError`: a call in a `try`
///   block, in the `catch` block of a `try` with a `finally`, and in a `for`-`of` body;
/// - a generator's `return h()` is observed by the generator's state: `{ value: 7, done: true }`,
///   then `{ value: undefined, done: true }` without "already running".
#[test]
fn frames_that_must_not_be_replaced_keep_their_frame() {
    let construct = "\"use strict\"; function h(v) { return v; } function C(v) { return h(v); } \
                     var o = {}; var a = new C(1); var b = new C(o); \
                     a instanceof C && a !== o && b === o;";
    assert_eq!(run(limits(), construct), normal("true"));

    let depth_two = "\"use strict\"; function h() { return 1; } function C() { return h(); } \
                     function P() { return h(); }";
    assert_eq!(
        run(limits_with_depth(2), &format!("{depth_two} P();")),
        normal("1")
    );
    assert_eq!(
        run(limits_with_depth(2), &format!("{depth_two} new C();")),
        range_error()
    );

    let in_try =
        "function f(n) { try { return n < CALLS ? f(n + 1) : 0; } catch (e) { throw e; } }";
    let in_catch_with_finally = "function f(n) { try { throw 1; } catch (e) { return n < CALLS ? f(n + 1) : 0; } finally { } }";
    let in_for_of = "function f(n) { for (var x of [1]) { return n < CALLS ? f(n + 1) : 0; } }";
    for (name, body) in [
        ("try block", in_try),
        ("catch block with finally", in_catch_with_finally),
        ("for-of body", in_for_of),
    ] {
        let source = format!("\"use strict\"; var CALLS = {CALLS}; {body} f(0);");
        assert_eq!(run(limits_with_depth(8), &source), range_error(), "{name}");
    }

    let generator = "\"use strict\"; function h() { return 7; } function* g() { return h(); } \
                     var it = g(); var a = it.next(); var b = it.next(); \
                     a.value === 7 && a.done === true && b.value === undefined && b.done === true;";
    assert_eq!(run(limits_with_depth(8), generator), normal("true"));
}
