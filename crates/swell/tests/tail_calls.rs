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

/// The depth of the spread recursion: 500; 12 in the collect mode; the run that is compared to it
/// has a fifth of the calls. Each call leaks the 31 values of its list when the credit is
/// missing. A count under 500 does not do: measured, the heap after a collection differs by 7 x
/// 64 KiB between 250 and 50 calls, with the credit in place.
const SPREAD_CALLS: u32 = if cfg!(feature = "collect-every-safe-point") {
    12
} else {
    500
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
    // The step budget bounds the loop: a missing check ends in `StepBudget` and fails the
    // assertion below, never at the runner's kill.
    let mut limits = limits_with_depth(8);
    limits.steps_per_entry = 5_000_000;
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

/// The setup of [`frame_cost`]: `d` and a recursion `f` that is not in tail position.
const FRAME_SETUP: &str = "var d = 0; function f() { d++; return 1 + f(); } 0;";

/// The bytes of one frame of the recursion `var d = 0; function f() { d++; return 1 + f(); }`,
/// read as the room of a probe agent over the depth it reached before `MemoryBudget`. The
/// agent's budget is [`PROBE_ROOM`] above the room of a probe that ran the setup, read `d` once
/// and parsed the recursion's script (`support::host::realm_room`), and the agent does the same
/// before the recursion: the
/// setup and the reading of `d` grow an arena once where the realm leaves it full (at 17 host
/// functions of `task test-realm-sizes`, with a collection at every safe point, `d;` after the
/// recursion needed a growth the room did not hold), so the reading of `d` after the recursion
/// takes free slots.
fn frame_cost() -> u64 {
    let warm = |agent: &mut swell::Agent<TestHost>, realm: &swell::Realm| {
        assert_eq!(eval_text(agent, realm, FRAME_SETUP), normal("0"));
        assert_eq!(eval_text(agent, realm, "d;"), normal("0"));
        support::script::parse(agent, realm, "f();");
    };
    let base = support::host::realm_room(warm).bytes;
    let mut limits = limits();
    limits.frame_depth = 1 << 30;
    limits.steps_per_entry = 1 << 40;
    limits.memory_bytes = base + PROBE_ROOM;
    let mut agent = agent_with(limits).unwrap();
    let realm = support::host::realm(&mut agent);
    warm(&mut agent, &realm);
    assert_eq!(
        eval_text(&mut agent, &realm, "f();"),
        Outcome::Terminated(Termination::MemoryBudget)
    );
    let Outcome::Normal(depth) = eval_text(&mut agent, &realm, "d;") else {
        panic!("d does not answer");
    };
    let depth: u64 = depth.parse().unwrap();
    assert!(depth > 10, "the probe reached {depth} frames");
    PROBE_ROOM / depth
}

/// The room of a probe that ran `source` once, to the answer `0` (`support::host::realm_room`):
/// the base of [`agent_with_room`] for an agent that runs a script of the same text. The script's
/// function, names and records grow an arena once where the realm leaves it full (114,688 bytes
/// at 17 host functions of `task test-realm-sizes`, more than [`SCRIPT_ROOM`]).
fn room_after(source: &str) -> u64 {
    support::host::realm_room(|agent, realm| {
        assert_eq!(eval_text(agent, realm, source), normal("0"));
    })
    .bytes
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
    let realm_bytes = room_after(&recursion(0));
    let per_frame = frame_cost();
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

    // The base of the recursion not in tail position is the room of a probe that ran its own
    // text with no call, its answer read as a Number with no allocation
    // (`support::host::number_answer`), and the run reads its answer the same way: the String
    // `describe` makes of the answer grew the arena of Strings in the probe at 9 host functions
    // of `task test-realm-sizes` with a collection at every safe point, and that room let the
    // 50 frames through.
    let not_tail = |m: u32| {
        format!("\"use strict\"; function f(n) {{ return n === 0 ? 0 : 1 + f(n - 1); }} f({m:>5});")
    };
    let not_tail_room = support::host::realm_room(|agent, realm| {
        assert_eq!(
            support::host::number_answer(agent, realm, &not_tail(0)),
            Ok(0.0)
        );
    })
    .bytes;
    let (mut agent, realm) = agent_with_room(not_tail_room, ROOM_FRAMES, per_frame);
    assert_eq!(
        support::host::number_answer(&mut agent, &realm, &not_tail(CALLS)),
        Err("Terminated(MemoryBudget)".to_string())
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

/// The value of every shape of a call in tail position, written by hand from
/// the draft: a comma, `?:`, `||`, `&&`, `??`, a chain, a tagged template, a call that is no
/// tail call (`new`, a builtin, a bound function, a Proxy, a direct `eval`), the `this` value,
/// `super`, `new.target`, a callee that is a generator, an async function or an arrow.
#[test]
fn every_shape_of_a_tail_call_answers_what_the_call_would() {
    let source = "var log = [];\n\
        function g(x) { return 'g' + x; }\n\
        function h(x) { return 'h' + x; }\n\
        function tag(s, v) { return s[0] + '|' + v + '|' + s[1]; }\n\
        function Ctor(v) { this.v = v; }\n\
        var o = { m(x) { 'use strict'; return this === o ? 'om' + x : 'bad'; }, n: null };\n\
        function a1() { 'use strict'; return g(1), 'k'; }\n\
        function a2() { 'use strict'; return (g(1), g(2)); }\n\
        function a3(c) { 'use strict'; return c ? g(1) : h(2); }\n\
        function a4() { 'use strict'; return g(1) || 0; }\n\
        function a5() { 'use strict'; return 0 || g(3); }\n\
        function a6() { 'use strict'; return null ?? h(4); }\n\
        function a7(p) { 'use strict'; return p?.m(5); }\n\
        function a8(p) { 'use strict'; return p?.(6); }\n\
        function a9(p) { 'use strict'; return p?.m(1)(2); }\n\
        function a10() { 'use strict'; return tag`a${1}b`; }\n\
        function a11() { 'use strict'; return new Ctor(1); }\n\
        function a12() { 'use strict'; return (0, o.m)(1); }\n\
        function a13() { 'use strict'; return (o.m)(1); }\n\
        function a14() { 'use strict'; return o?.m(1); }\n\
        function a15() { 'use strict'; return o.m.call(o, 2); }\n\
        function a16() { 'use strict'; return o.m.apply(o, [3]); }\n\
        class T { static a17(...args) { return g(...args); } }\n\
        function a17(x) { return T.a17(x); }\n\
        function a18() { 'use strict'; return o.m(...[8]); }\n\
        function a19() { 'use strict'; return eval('g(9)'); }\n\
        function a20() { 'use strict'; return (0, eval)('g(10)'); }\n\
        function a21() { 'use strict'; var l = 'local'; return eval('l'); }\n\
        function a22() { 'use strict'; return g(h(1)); }\n\
        function a23() { 'use strict'; return g(1) + 1; }\n\
        function a24() { 'use strict'; return typeof g(1); }\n\
        function a25() { 'use strict'; return !g(1); }\n\
        function a26() { 'use strict'; return void g(1); }\n\
        function a28() { 'use strict'; var b = g.bind(null, 'b'); return b(1); }\n\
        function a29() { 'use strict'; var p = new Proxy(g, {}); return p(11); }\n\
        function a30() { 'use strict'; return Math.max(1, 2); }\n\
        class P { who() { return 'P'; } }\n\
        class C extends P { who() { return 'C'; } m() { return this.n(); } n() { return super.who(); } }\n\
        function a31() { 'use strict'; return new C().m(); }\n\
        function nt() { return new.target === undefined ? 'nt-undefined' : 'nt-set'; }\n\
        function a32() { 'use strict'; return nt(); }\n\
        function a33() { 'use strict'; return new nt() instanceof nt ? 'obj' : 'other'; }\n\
        function* gen() { yield 1; yield 2; }\n\
        function a34() { 'use strict'; return gen(); }\n\
        async function asy() { return 5; }\n\
        function a35() { 'use strict'; return asy(); }\n\
        var arrow = (x) => 'arrow' + x;\n\
        function a36() { 'use strict'; return arrow(1); }\n\
        function sloppyThis() { return this === globalThis; }\n\
        function a37() { 'use strict'; return sloppyThis(); }\n\
        function a38(c) { 'use strict'; return c ? gen : asy; }\n\
        var r = [a1(), a2(), a3(true), a3(false), a4(), a5(), a6(), a7(o), a7(null), a8(g), a8(undefined),\n\
          a9({ m() { return g; } }), a9(null), a10(), a11().v, a12(), a13(), a14(), a15(), a16(), a17(7),\n\
          a18(), a19(), a20(), a21(), a22(), a23(), a24(), a25(), a26(), a28(), a29(), a30(), a31(),\n\
          a32(), a33(), a34().next().value, a35() instanceof Promise, a36(), a37(), a38(true) === gen];\n\
        var s = ''; for (var i = 0; i < r.length; i++) { s += String(r[i]) + ','; } s;";
    let expected = "k,g2,g1,h2,g1,g3,h4,om5,undefined,g6,undefined,g2,undefined,a|1|b,1,bad,om1,om1,om2,om3,g7,om8,g9,g10,local,gh1,g11,string,false,undefined,gb,g11,2,P,nt-undefined,obj,1,true,arrow1,true,true,";
    assert_eq!(run(limits(), source), normal(&format!("\"{expected}\"")));
}

/// The depth of the recursions of the position test: 12, past `frame_depth` 8.
const DEPTH: u32 = 12;

/// The same shapes under `frame_depth` 8 and a recursion of [`DEPTH`] calls: a
/// tail position ends in `Normal("0")`, every other position in a `RangeError`.
#[test]
fn the_positions_of_a_recursion_end_where_the_draft_says() {
    let tail: &[(&str, &str)] = &[
        ("conditional", "return n === 0 ? 0 : f(n - 1);"),
        ("comma", "return n === 0 ? 0 : (0, f(n - 1));"),
        ("logical and", "return n && f(n - 1);"),
        ("logical or", "return !n ? 0 : (0 || f(n - 1));"),
        ("nullish", "return n === 0 ? 0 : (null ?? f(n - 1));"),
        ("chain member", "return n === 0 ? 0 : o?.f(n - 1);"),
        ("chain call", "return n === 0 ? 0 : f?.(n - 1);"),
        ("chain of members", "return n === 0 ? 0 : o?.p.f(n - 1);"),
        ("spread", "return n === 0 ? 0 : f(...[n - 1]);"),
        ("member", "return n === 0 ? 0 : o.f(n - 1);"),
        ("parenthesized callee", "return n === 0 ? 0 : (f)(n - 1);"),
        (
            "eval as the callee value",
            "return n === 0 ? 0 : eval('f')(n - 1);",
        ),
        ("tag", "return n === 0 ? 0 : tag`${n - 1}`;"),
        (
            "catch without finally",
            "if (n === 0) return 0; try { throw 1; } catch (e) { return f(n - 1); }",
        ),
        (
            "finally",
            "if (n === 0) return 0; try { } finally { return f(n - 1); }",
        ),
        (
            "finally over a throw",
            "if (n === 0) return 0; try { throw 1; } finally { return f(n - 1); }",
        ),
        (
            "after a try",
            "if (n === 0) return 0; try { } catch (e) { } return f(n - 1);",
        ),
        (
            "switch",
            "switch (n) { case 0: return 0; default: return f(n - 1); }",
        ),
        ("label", "if (n === 0) return 0; l: { return f(n - 1); }"),
        (
            "block with a closure",
            "if (n === 0) return 0; { let x = n; var c = () => x; return f(n - 1); }",
        ),
        (
            "while",
            "if (n === 0) return 0; while (true) { return f(n - 1); }",
        ),
        (
            "for let",
            "if (n === 0) return 0; for (let i = 0; i < 1; i++) { return f(n - 1); }",
        ),
    ];
    let not_tail: &[(&str, &str)] = &[
        ("add", "return n === 0 ? 0 : 1 + f(n - 1);"),
        ("comma first", "return n === 0 ? 0 : (f(n - 1), 0);"),
        ("or left", "return n === 0 ? 0 : (f(n - 1) || 0);"),
        ("and left", "return n === 0 ? 0 : (f(n - 1) && 0);"),
        ("nullish left", "return n === 0 ? 0 : (f(n - 1) ?? 0);"),
        ("typeof", "return n === 0 ? 0 : typeof f(n - 1);"),
        ("void", "return n === 0 ? 0 : void f(n - 1);"),
        ("argument", "return n === 0 ? 0 : id(f(n - 1));"),
        ("test", "return n === 0 ? 0 : f(n - 1) ? 0 : 0;"),
        (
            "try block with catch",
            "try { return n === 0 ? 0 : f(n - 1); } catch (e) { throw e; }",
        ),
        (
            "try block with finally",
            "try { return n === 0 ? 0 : f(n - 1); } finally { }",
        ),
        (
            "catch with finally",
            "try { throw 1; } catch (e) { return n === 0 ? 0 : f(n - 1); } finally { }",
        ),
        (
            "catch inside a try block",
            "try { try { throw 1; } catch (e) { return n === 0 ? 0 : f(n - 1); } } catch (e2) { throw e2; }",
        ),
        (
            "for of",
            "for (var x of [1]) { return n === 0 ? 0 : f(n - 1); }",
        ),
        (
            "for of in a try",
            "if (n === 0) return 0; for (var x of [1]) { try { } catch (e) { } return f(n - 1); }",
        ),
    ];
    let prelude = "function id(v) { return v; } function tag(s, v) { return f(v); } \
                   var o = { f: function (n) { return f(n); }, p: { f: function (n) { return f(n); } } };";
    for (name, body) in tail {
        // The shapes that call through `o` reach `f` by a second tail call.
        let source = format!("\"use strict\"; {prelude} function f(n) {{ {body} }} f({DEPTH});");
        assert_eq!(
            run(limits_with_depth(8), &source),
            normal("0"),
            "tail: {name}"
        );
    }
    for (name, body) in not_tail {
        let source = format!("\"use strict\"; {prelude} function f(n) {{ {body} }} f({DEPTH});");
        assert_eq!(
            run(limits_with_depth(8), &source),
            range_error(),
            "not tail: {name}"
        );
    }
    // An arrow's concise body, a static method and a getter-free class method.
    let arrow = format!("\"use strict\"; var f = (n) => n === 0 ? 0 : f(n - 1); f({DEPTH});");
    assert_eq!(run(limits_with_depth(8), &arrow), normal("0"), "arrow");
    let method = format!(
        "class A {{ static s(n) {{ return n === 0 ? 0 : A.s(n - 1); }} m(n) {{ return n === 0 ? 0 : this.m(n - 1); }} }} \
         A.s({DEPTH}) + new A().m({DEPTH});"
    );
    assert_eq!(run(limits_with_depth(8), &method), normal("0"), "methods");
}

/// what the replaced frame held. A closure over the block's `let` lives on, the
/// `catch` and `finally` blocks leave nothing behind, a sloppy callee's mapped `arguments` and
/// a callee with more parameters than the caller passed work, `for`-`of` closes its iterator.
#[test]
fn the_replaced_frame_leaves_nothing_the_callee_reads() {
    let source = "var keep, keep2, closed = 0;\n\
        function store() { return 0; }\n\
        function s4() { 'use strict'; let x = 1; keep = () => ++x; return store(); }\n\
        function s5() { 'use strict'; { let y = 'y'; const z = 'z'; class K { static k() { return y + z; } } keep2 = K.k; return store(); } }\n\
        function mapped(a) { arguments[0] = 'm'; return a; }\n\
        function unmapped(a) { 'use strict'; arguments[0] = 'm'; return a; }\n\
        function viaMapped() { 'use strict'; return mapped('x'); }\n\
        function viaUnmapped() { 'use strict'; return unmapped('x'); }\n\
        function many(a, b, c, d, e, f) { var u = [a, b, c, d, e, f, arguments.length]; return u.join('-'); }\n\
        function fewArgs() { 'use strict'; return many(1); }\n\
        function manyArgs() { 'use strict'; return ((a, b) => a + b)(1, 2, 3, 4, 5, 6, 7, 8); }\n\
        function viaMany() { 'use strict'; return many(1, 2, 3, 4, 5, 6, 7, 8); }\n\
        function thrower() { throw 'T'; }\n\
        function s6() { 'use strict'; try { throw 1; } catch (e) { return thrower(); } }\n\
        function outer() { try { return s6(); } catch (e) { return 'caught ' + e; } }\n\
        function ok() { return 'ok'; }\n\
        function s7() { 'use strict'; try { throw 'pending'; } finally { return ok(); } }\n\
        function s7b() { 'use strict'; try { return 'a'; } finally { return ok(); } }\n\
        function s7c() { 'use strict'; try { try { throw 1; } finally { return ok(); } } catch (e) { return 'caught'; } }\n\
        var it = { [Symbol.iterator]() { return { next() { return { value: 1, done: false }; }, return() { closed++; return {}; } }; } };\n\
        function s8() { 'use strict'; for (var v of it) { return ok(); } }\n\
        function s9() { 'use strict'; var a = 1, b = 2; { let c = 3; return sum(a, b, c); } }\n\
        function sum(a, b, c) { return a + b + c; }\n\
        class U { static s10(...rest) { return sum(...rest); } }\n\
        function s10(a, b, c) { return U.s10(a, b, c); }\n\
        var r = [s4(), keep(), keep(), s5(), keep2(), viaMapped(), viaUnmapped(), fewArgs(), viaMany(), manyArgs(),\n\
          outer(), s7(), s7b(), s7c(), s8(), closed, s9(), s10(1, 2, 3)];\n\
        var s = ''; for (var i = 0; i < r.length; i++) { s += String(r[i]) + ','; } s;";
    let expected = "0,2,3,0,yz,m,x,1------1,1-2-3-4-5-6-8,3,caught T,ok,ok,ok,ok,1,6,6,";
    assert_eq!(
        run(limits_with_depth(8), source),
        normal(&format!("\"{expected}\""))
    );
}

/// The realm. A function of another realm called in tail position runs in its
/// realm and the caller's realm is current again after it returns; a value that is not callable
/// throws the `TypeError` of the caller's realm, as the call that is no tail call does.
#[test]
fn a_tail_call_across_realms_keeps_each_realm() {
    let mut agent = agent_with(limits_with_depth(8)).unwrap();
    let realm = support::host::realm(&mut agent);
    let other = support::host::realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &other,
            "function foreign() { null.x; } function fine() { return 'f'; } \
             function tg() { return this === globalThis; } var plain = {};"
        ),
        normal("undefined")
    );
    let realm_global = support::host::global(&mut agent, &realm);
    let other_global = support::host::global(&mut agent, &other);
    agent
        .with_cx(&realm, |cx| {
            let global = support::host::object(cx, &realm_global);
            let other_global = support::host::object(cx, &other_global);
            for name in ["foreign", "fine", "tg", "plain"] {
                let value = support::host::get(cx, other_global, name);
                let key = support::host::key(cx, name);
                cx.set(global, key, value, true).unwrap().unwrap();
            }
        })
        .unwrap();
    let source = "'use strict';\n\
        function who(f) { try { f(); } catch (e) { return e instanceof TypeError ? 'here' : 'there'; } return 'none'; }\n\
        function viaTail() { return foreign(); }\n\
        function viaCall() { return 1 + foreign(); }\n\
        function notCallableTail() { return plain(); }\n\
        function notCallableCall() { return 1 + plain(); }\n\
        function viaFine() { return fine(); }\n\
        function after() { var r = viaFine(); try { null.x; } catch (e) { return e instanceof TypeError ? 'here' : 'there'; } }\n\
        function boom() { viaFine(); (void 0)(); }\n\
        function viaThis() { return tg(); }\n\
        [who(viaTail), who(viaCall), who(notCallableTail), who(notCallableCall), after(), who(boom), viaThis()].join();";
    assert_eq!(
        eval_text(&mut agent, &realm, source),
        normal("\"there,there,here,here,here,here,true\"")
    );
}

/// `frame_depth` counts the frames that are left: of `a -> b -> c -> a` where
/// `a` calls `b` in a sum and `b` and `c` call in tail position, a recursion of 18 steps ends
/// and one of 19 throws a `RangeError`, with `frame_depth` 8. `reentry_depth` still bounds a tail
/// call through a bound function and a Proxy of a script function, which the replacement leaves
/// to the call from Rust.
#[test]
fn frame_depth_counts_mixed_calls_and_reentry_depth_bounds_wrapped_callees() {
    let cycle = "\"use strict\"; \
        function a(n) { return n === 0 ? 0 : 1 + b(n - 1); } \
        function b(n) { return c(n); } \
        function c(n) { return a(n - 1); }";
    // a(n) -> b(n - 1) -> c -> a(n - 2): a cycle takes 2 off n.
    for (m, outcome) in [(2, normal("1")), (12, normal("6")), (14, range_error())] {
        assert_eq!(
            run(limits_with_depth(8), &format!("{cycle} a({m});")),
            outcome,
            "m {m}"
        );
    }
    let mut limits = limits_with_depth(1_000);
    limits.reentry_depth = 8;
    for wrapper in [
        "var w = f.bind(null);",
        "var w = new Proxy(f, {});",
        "var w = { call: f.bind(null) }.call;",
    ] {
        let source = format!(
            "\"use strict\"; function f(n) {{ return n === 0 ? 0 : w(n - 1); }} {wrapper} f(50);"
        );
        assert_eq!(run(limits, &source), range_error(), "{wrapper}");
    }
}

/// Set by [`signal_the_loop_started`]: the loop of tail calls has started.
static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A host function that tells the interrupting thread that the loop of tail calls has started.
/// It does not set the flag itself: every call of a host function reads the flag when it
/// returns, and the subject here is the check of the replacement of a frame.
fn signal_the_loop_started(_cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    STARTED.store(true, std::sync::atomic::Ordering::SeqCst);
    Ok(Value::Undefined)
}

/// HOST-228, bounded: a thread sets the flag 5 ms after the first host call of a function that
/// tail-calls itself, and nothing but tail calls runs after that call, so the replacement of the
/// frame is the one check that can end the run: `Terminated(Interrupted)`. A loop of tail calls
/// without that check ends in the step budget (5,000,000 steps, far over 5 ms) and the case
/// fails on its assertion, not on the runner's kill.
#[test]
fn a_thread_interrupt_ends_a_tail_loop_before_the_step_budget() {
    for (form, body) in [
        ("plain", "return f();"),
        ("spread", "return f(...[]);"),
        ("member", "return o.f();"),
        ("chain", "return f?.();"),
        ("conditional", "return n ? 0 : f();"),
    ] {
        STARTED.store(false, std::sync::atomic::Ordering::SeqCst);
        let mut limits = limits_with_depth(8);
        limits.steps_per_entry = 5_000_000;
        let mut agent = agent_with(limits).unwrap();
        let realm = support::host::realm(&mut agent);
        define_function(&mut agent, &realm, "h", 0, signal_the_loop_started, false);
        let handle = agent.interrupt_handle();
        let from_thread = handle.clone();
        let interrupter = thread::spawn(move || {
            while !STARTED.load(std::sync::atomic::Ordering::SeqCst) {
                thread::sleep(Duration::from_millis(1));
            }
            thread::sleep(Duration::from_millis(5));
            from_thread.interrupt();
        });
        let source = format!(
            "\"use strict\"; var n = 0, started = false; var o = {{ f() {{ return f(); }} }}; \
             function f() {{ if (!started) {{ started = true; h(); }} {body} }} f();"
        );
        let outcome = eval_text(&mut agent, &realm, &source);
        STARTED.store(true, std::sync::atomic::Ordering::SeqCst);
        interrupter.join().unwrap();
        assert_eq!(
            outcome,
            Outcome::Terminated(Termination::Interrupted),
            "{form}"
        );
        assert!(!handle.is_set(), "{form}");
        assert_eq!(agent.state(), AgentState::Alive, "{form}");
    }
}

/// HOST-227 and the memory budget with two functions of different frame sizes: the callee has
/// more parameters and locals than the caller and the other way round. A recursion of [`CALLS`]
/// calls in a room of about [`ROOM_FRAMES`] probe frames ends in `Normal`, and the heap after a
/// collection is the same after [`CALLS`] and after `CALLS / 5` calls.
#[test]
fn a_mutual_tail_recursion_of_unequal_frames_holds_one_frame_of_memory() {
    let per_frame = frame_cost();
    let recursion = |m: u32| {
        format!(
            "\"use strict\"; \
             function a(n, x) {{ return n === 0 ? 0 : b(n - 1, x, 1, 2, 3, 4, 5, 6); }} \
             function b(n, p, q, r, s, t, u, v) {{ var w = n, z = w + 1, y = z + 1; return a(n, y); }} \
             a({m:>5}, 0);"
        )
    };
    let realm_bytes = room_after(&recursion(0));
    let mut heap = Vec::new();
    for m in [CALLS, CALLS / 5] {
        let (mut agent, realm) = agent_with_room(realm_bytes, ROOM_FRAMES * 3, per_frame);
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
}

/// A callee that is the global `eval` replaced by a script function is a tail
/// call like any other (`TailCallEval` and `TailCallEvalSpread` reach the replacement only when
/// the callee is not `%eval%`), by the plain form and by the spread form.
#[test]
fn a_script_function_named_eval_is_replaced_like_any_callee() {
    let mut agent = agent_with(limits_with_depth(8)).unwrap();
    let realm = support::host::realm(&mut agent);
    for (form, call) in [("plain", "eval(n - 1)"), ("spread", "eval(...[n - 1])")] {
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                "globalThis.eval = function (n) { 'use strict'; return r(n); };"
            ),
            normal("object"),
            "{form}"
        );
        let source =
            format!("\"use strict\"; function r(n) {{ return n === 0 ? 0 : {call}; }} r({DEPTH});");
        assert_eq!(
            eval_text(&mut agent, &realm, &source),
            normal("0"),
            "{form}"
        );
    }
}

/// The list of a spread call is credited when the frame is replaced: a
/// recursion of [`SPREAD_CALLS`] spread calls with 30 more arguments each holds the live bytes it
/// held after a fifth of them (the room is the test limits' 64 MiB: the arrays the spread makes are
/// garbage until the collection, so a room of a few frames would end in `MemoryBudget` for any
/// loop of spread calls). The live reading, not `heap_bytes()`: that garbage grows the arena of
/// objects by a doubling more in the longer run where the realm leaves the arena near a step
/// (917,504 bytes at 128 host functions of `task test-realm-sizes`), and the arenas keep their
/// capacity (`docs/design/engine.md`, decision 4); a list left charged is in the live reading.
/// The live reading leaves the free slots out, so the recursion then runs six times in one agent
/// (a fifth of the calls a run; the class and the array made once, by the script with no call)
/// and `heap_bytes()` after a collection is the same after the third run and the sixth
/// (`support::host::assert_the_runs_reuse_their_slots`): the runs take the slots the run before
/// freed. No reading of an arena's capacity is open to a test, so an arena that grows past what
/// its garbage needs is not seen here.
#[test]
fn a_spread_tail_recursion_credits_its_argument_list() {
    let recursion = |m: u32| {
        format!(
            "\"use strict\"; var big = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, \
             21, 22, 23, 24, 25, 26, 27, 28, 29, 30]; \
             class T {{ static f(n, ...rest) {{ return n === 0 ? 0 : T.f(n - 1, ...rest); }} }} \
             T.f({m:>5}, ...big);"
        )
    };
    let mut heap = Vec::new();
    for m in [SPREAD_CALLS, SPREAD_CALLS / 5] {
        let mut agent = agent_with(limits_with_depth(8)).unwrap();
        let realm = support::host::realm(&mut agent);
        assert_eq!(
            eval_text(&mut agent, &realm, &recursion(m)),
            normal("0"),
            "{m} calls"
        );
        agent.collect().unwrap();
        heap.push(agent.live_bytes().unwrap());
    }
    assert_eq!(
        heap[0],
        heap[1],
        "live bytes after {SPREAD_CALLS} calls and after {}",
        SPREAD_CALLS / 5
    );
    let mut agent = agent_with(limits_with_depth(8)).unwrap();
    let realm = support::host::realm(&mut agent);
    assert_eq!(eval_text(&mut agent, &realm, &recursion(0)), normal("0"));
    let script = support::script::parse(
        &mut agent,
        &realm,
        &format!("\"use strict\"; T.f({}, ...big);", SPREAD_CALLS / 5),
    );
    support::host::assert_the_runs_reuse_their_slots(&mut agent, "the recursion", |agent| {
        let outcome = agent.evaluate_script(&script).unwrap();
        assert_eq!(
            support::script::describe(agent, &realm, outcome),
            normal("0")
        );
    });
}

// ---------------------------------------------------------------------------------------------
// The forms of 15.10 one by one, and the omissions of the close of slice 17.
// ---------------------------------------------------------------------------------------------

/// The `frame_depth` of the position tests: a recursion past it that ends normally is
/// eliminated. 4 in the collect mode, where every safe point collects the whole heap.
const FORM_FRAMES: u32 = if cfg!(feature = "collect-every-safe-point") {
    4
} else {
    8
};

/// The recursion depth of the position tests, past [`FORM_FRAMES`] and past what a form that is
/// not eliminated needs to overflow it: 300; 6 in the collect mode.
const FORM_DEPTH: u32 = if cfg!(feature = "collect-every-safe-point") {
    6
} else {
    300
};

/// `"use strict"`, `prelude`, `function f(n) { if (n === 0) return 0; <body> }`, `f(FORM_DEPTH)`.
fn form_program(prelude: &str, body: &str) -> String {
    format!(
        "\"use strict\"; {prelude} function f(n) {{ if (n === 0) return 0; {body} }} \
         f({FORM_DEPTH});"
    )
}

/// The names of the programs whose outcome under [`FORM_FRAMES`] is not `want`, each with what
/// it gave.
fn forms_not_giving(programs: &[(&str, String)], want: &Outcome) -> Vec<String> {
    let mut bad = Vec::new();
    for (name, source) in programs {
        let got = run(limits_with_depth(FORM_FRAMES), source);
        if &got != want {
            bad.push(format!("{name}: {got:?}"));
        }
    }
    bad
}

/// The limit of the probe that asks which limit ends a recursion through a builtin.
const PROBE_LIMIT: i64 = if cfg!(feature = "collect-every-safe-point") {
    8
} else {
    40
};

const FORM_PRELUDE: &str = "var o = { f: function (n) { return f(n); }, p: { f: function (n) { return f(n); } }, \
     tag: function (s, v) { return f(v); } }; \
     function tag(s, v) { return f(v); } var a = [0]; ";

/// The programs of `rows` that fall to `lane` of `lanes` (every `lanes`th row from `lane`), and
/// the names of those that do not end in `Normal("0")`. A table is split in lanes, each a test
/// of its own, so that every test stays short in the collect mode and no row is left out.
fn forms_eliminated(rows: &[(&str, &str)], lane: usize, lanes: usize) -> Vec<String> {
    let programs: Vec<(&str, String)> = rows
        .iter()
        .skip(lane)
        .step_by(lanes)
        .map(|(name, body)| (*name, form_program(FORM_PRELUDE, body)))
        .collect();
    assert!(!programs.is_empty());
    forms_not_giving(&programs, &normal("0"))
}

/// 15.10.2: the statement forms that the draft makes a tail position.
const STATEMENT_ROWS: &[(&str, &str)] = &[
    ("plain", "return f(n - 1);"),
    ("parenthesized", "return (f(n - 1));"),
    ("parenthesized comma", "return (0, (f(n - 1)));"),
    ("callee comma", "return (0, f)(n - 1);"),
    ("callee assignment", "return (f = f)(n - 1);"),
    ("if arm", "if (n > 0) return f(n - 1); else return 1;"),
    ("else arm", "if (n < 0) return 1; else return f(n - 1);"),
    ("if without else", "if (n > 0) return f(n - 1);"),
    ("do while", "do { return f(n - 1); } while (false);"),
    ("do while no block", "do return f(n - 1); while (false);"),
    ("while", "while (true) return f(n - 1);"),
    ("for empty head", "for (;;) return f(n - 1);"),
    ("for var", "for (var i = 0; i < 1; i++) return f(n - 1);"),
    ("for let", "for (let i = 0; ; ) return f(n - 1);"),
    ("for const", "for (const i = 0; ; ) return f(n - 1);"),
    ("for in var", "for (var k in { a: 1 }) return f(n - 1);"),
    ("for in let", "for (let k in { a: 1 }) return f(n - 1);"),
    ("for in const", "for (const k in { a: 1 }) return f(n - 1);"),
    ("for in lhs", "var k; for (k in { a: 1 }) return f(n - 1);"),
    (
        "for in member lhs",
        "var q = {}; for (q.k in { a: 1 }) return f(n - 1);",
    ),
    ("label", "l: return f(n - 1);"),
    ("label block", "l: { return f(n - 1); }"),
    ("two labels", "a: b: return f(n - 1);"),
    ("switch case", "switch (1) { case 1: return f(n - 1); }"),
    (
        "switch case after default",
        "switch (n) { default: break; case n: return f(n - 1); }",
    ),
    (
        "switch default",
        "switch (n) { case -1: break; default: return f(n - 1); case -2: }",
    ),
    (
        "switch default in the middle",
        "switch (-5) { case -1: break; default: return f(n - 1); case -2: }",
    ),
    ("block", "{ return f(n - 1); }"),
    ("nested blocks", "{ { { return f(n - 1); } } }"),
    ("catch", "try { throw 1; } catch (e) { return f(n - 1); }"),
    (
        "catch pattern",
        "try { throw { x: 1 }; } catch ({ x }) { return f(n - 1); }",
    ),
    (
        "catch no binding",
        "try { throw 1; } catch { return f(n - 1); }",
    ),
    ("finally", "try { } finally { return f(n - 1); }"),
    (
        "catch finally: the finally",
        "try { throw 1; } catch (e) { } finally { return f(n - 1); }",
    ),
    (
        "after try catch finally",
        "try { } catch (e) { } finally { } return f(n - 1);",
    ),
    (
        "expression after a loop",
        "for (var i of []) { } return f(n - 1);",
    ),
    (
        "label then for in",
        "l: for (var k in { a: 1 }) return f(n - 1);",
    ),
];

#[test]
fn every_statement_position_of_the_draft_is_eliminated_lane_0() {
    assert_eq!(forms_eliminated(STATEMENT_ROWS, 0, 3), Vec::<String>::new());
}

#[test]
fn every_statement_position_of_the_draft_is_eliminated_lane_1() {
    assert_eq!(forms_eliminated(STATEMENT_ROWS, 1, 3), Vec::<String>::new());
}

#[test]
fn every_statement_position_of_the_draft_is_eliminated_lane_2() {
    assert_eq!(forms_eliminated(STATEMENT_ROWS, 2, 3), Vec::<String>::new());
}

/// 15.10.2: the expression forms that are a call in tail position.
const EXPRESSION_ROWS: &[(&str, &str)] = &[
    ("member", "return o.f(n - 1);"),
    ("computed member", "return o['f'](n - 1);"),
    ("chain call", "return f?.(n - 1);"),
    ("chain member call", "return o?.f(n - 1);"),
    ("chain computed", "return o?.['f'](n - 1);"),
    ("chain deep", "return o?.p.f(n - 1);"),
    ("chain after member", "return o.p?.f(n - 1);"),
    ("chain parenthesized callee", "return (o?.f)(n - 1);"),
    ("chain short-circuit arms", "return o?.f?.(n - 1);"),
    ("spread", "return f(...[n - 1]);"),
    ("spread after plain", "return f(n - 1, ...a);"),
    ("spread member", "return o.f(...[n - 1]);"),
    ("spread chain", "return f?.(...[n - 1]);"),
    ("tag", "return tag`${n - 1}`;"),
    ("tag member", "return o.tag`${n - 1}`;"),
    ("conditional then", "return n > 0 ? f(n - 1) : 1;"),
    ("conditional else", "return n < 0 ? 1 : f(n - 1);"),
    ("and right", "return n && f(n - 1);"),
    ("or right", "return !n || f(n - 1);"),
    ("nullish right", "return null ?? f(n - 1);"),
    ("comma last", "return (1, 2, f(n - 1));"),
    ("nested", "return n > 0 ? (0, null ?? (1 && f(n - 1))) : 1;"),
    (
        "new.target test",
        "return new.target === undefined ? f(n - 1) : 0;",
    ),
];

#[test]
fn every_expression_position_of_the_draft_is_eliminated_lane_0() {
    assert_eq!(
        forms_eliminated(EXPRESSION_ROWS, 0, 3),
        Vec::<String>::new()
    );
}

#[test]
fn every_expression_position_of_the_draft_is_eliminated_lane_1() {
    assert_eq!(
        forms_eliminated(EXPRESSION_ROWS, 1, 3),
        Vec::<String>::new()
    );
}

#[test]
fn every_expression_position_of_the_draft_is_eliminated_lane_2() {
    assert_eq!(
        forms_eliminated(EXPRESSION_ROWS, 2, 3),
        Vec::<String>::new()
    );
}

#[test]
fn every_function_kind_with_a_body_is_eliminated_lane_0() {
    assert_eq!(function_kinds_eliminated(0, 2), Vec::<String>::new());
}

#[test]
fn every_function_kind_with_a_body_is_eliminated_lane_1() {
    assert_eq!(function_kinds_eliminated(1, 2), Vec::<String>::new());
}

/// 15.10.1: the function kinds whose body can hold a call in tail position, `lane` of `lanes`
/// as [`forms_eliminated`] splits a table. The names of those that do not end in `Normal("0")`.
fn function_kinds_eliminated(lane: usize, lanes: usize) -> Vec<String> {
    let n = FORM_DEPTH;
    let programs: Vec<(&str, String)> = vec![
        (
            "arrow concise",
            format!("\"use strict\"; var f = n => n === 0 ? 0 : f(n - 1); f({n});"),
        ),
        (
            "arrow block",
            format!(
                "\"use strict\"; var f = n => {{ if (n === 0) return 0; return f(n - 1); }}; f({n});"
            ),
        ),
        (
            "arrow concise chain",
            format!("\"use strict\"; var f = n => n === 0 ? 0 : (0, f)(n - 1); f({n});"),
        ),
        (
            "function expression",
            format!(
                "\"use strict\"; var g = function h(n) {{ return n === 0 ? 0 : h(n - 1); }}; g({n});"
            ),
        ),
        (
            "object method",
            format!(
                "\"use strict\"; var o = {{ m(n) {{ return n === 0 ? 0 : this.m(n - 1); }} }}; o.m({n});"
            ),
        ),
        (
            "class instance method",
            format!(
                "\"use strict\"; class A {{ m(n) {{ return n === 0 ? 0 : this.m(n - 1); }} }} new A().m({n});"
            ),
        ),
        (
            "class static method",
            format!(
                "\"use strict\"; class A {{ static m(n) {{ return n === 0 ? 0 : this.m(n - 1); }} }} A.m({n});"
            ),
        ),
        (
            "class private method",
            format!(
                "\"use strict\"; class A {{ #m(n) {{ return n === 0 ? 0 : this.#m(n - 1); }} go(n) {{ return this.#m(n); }} }} new A().go({n});"
            ),
        ),
        (
            "default parameter closure",
            format!(
                "\"use strict\"; function f(n, g = () => n) {{ return n === 0 ? 0 : f(n - 1); }} f({n});"
            ),
        ),
        (
            "rest parameter",
            format!(
                "\"use strict\"; function f(...r) {{ return r[0] === 0 ? 0 : f(r[0] - 1); }} f({n});"
            ),
        ),
        (
            "destructured parameter",
            format!(
                "\"use strict\"; function f({{ n }}) {{ return n === 0 ? 0 : f({{ n: n - 1 }}); }} f({{ n: {n} }});"
            ),
        ),
        (
            "arguments object",
            format!(
                "\"use strict\"; function f(n) {{ return arguments[0] === 0 ? 0 : f(arguments[0] - 1); }} f({n});"
            ),
        ),
        (
            "mutual arrows",
            format!(
                "\"use strict\"; var a = n => n === 0 ? 0 : b(n - 1); var b = n => a(n); a({n});"
            ),
        ),
        (
            "super method",
            format!(
                "\"use strict\"; class A {{ m(n) {{ return n === 0 ? 0 : this.m(n - 1); }} }} \
                 class B extends A {{ m(n) {{ return super.m(n); }} }} new B().m({n});"
            ),
        ),
        (
            "super method in an object literal",
            format!(
                "\"use strict\"; var p = {{ m(n) {{ return n === 0 ? 0 : this.m(n - 1); }} }}; \
                 var o = {{ __proto__: p, m(n) {{ return super.m(n); }} }}; o.m({n});"
            ),
        ),
        (
            "a closure over the caller's let",
            format!(
                "\"use strict\"; function f(n) {{ let x = n; var c = () => x; if (n === 0) return c(); return f(n - 1); }} f({n});"
            ),
        ),
        (
            "a recursion that a function called with `new` starts",
            format!(
                "\"use strict\"; function g(n) {{ return n === 0 ? 0 : g(n - 1); }} function F() {{ this.v = g({n}); }} new F().v;"
            ),
        ),
    ];
    let lane_programs: Vec<(&str, String)> =
        programs.into_iter().skip(lane).step_by(lanes).collect();
    assert!(!lane_programs.is_empty());
    forms_not_giving(&lane_programs, &normal("0"))
}

/// With `frame_depth` 2 only the script frame and one more fit: a call in tail position of a
/// getter, a setter, a callback or a conversion hook runs in the frame of that function.
#[test]
fn a_tail_call_in_a_function_the_host_calls_replaces_its_frame() {
    let program = "\"use strict\"; function id(x) { return x; } \
        var o = { get g() { return id(5); }, set s(v) { return id(v); }, \
                  toString() { return id('ts'); }, valueOf() { return id(7); } }; \
        var tp = { [Symbol.toPrimitive](h) { return id(h); } }; \
        function thr() { throw new TypeError('x'); } \
        var thrown; try { [1].map(function cb() { return thr(); }); } catch (e) { thrown = e instanceof TypeError; } \
        o.s = 1; \
        [ [1, 2].map(function cb(x) { return id(x * 2); }).join(), \
          [3, 1, 2].sort(function cmp(p, q) { return id(p - q); }).join(), \
          o.g, `${o}`, o + 1, JSON.stringify({ toJSON() { return id(1); } }), \
          new Proxy({}, { get(t, k) { return id(k); } }).zzz, \
          thrown, `${tp}`, tp + '' ].join('|');";
    for depth in [2_u32, 3] {
        assert_eq!(
            run(limits_with_depth(depth), program),
            normal("\"2,4|1,2,3|5|ts|8|1|zzz|true|string|default\""),
            "frame_depth {depth}"
        );
    }
}

/// A `new` expression and a `for`-`of` head are no tail position (15.10.2 returns false for
/// `new MemberExpression Arguments` and for the three `for`-`of` heads): the recursion ends in
/// the `RangeError` of `frame_depth`.
#[test]
fn a_new_expression_and_a_for_of_head_are_no_tail_call() {
    let rows: &[(&str, &str)] = &[
        ("new in tail position", "return new f(n - 1);"),
        ("for of var", "for (var x of [1]) return f(n - 1);"),
        ("for of let", "for (let x of [1]) return f(n - 1);"),
        ("for of const", "for (const x of [1]) return f(n - 1);"),
        ("for of lhs", "var x; for (x of [1]) return f(n - 1);"),
    ];
    let programs: Vec<(&str, String)> = rows
        .iter()
        .map(|(name, body)| (*name, form_program("", body)))
        .collect();
    assert_eq!(
        forms_not_giving(&programs, &range_error()),
        Vec::<String>::new()
    );
}

/// Omission `tail-call-through-builtin-callee`: a recursion whose tail call goes through
/// `Function.prototype.call`, `apply`, `Reflect.apply`, a bound function or a Proxy is not
/// eliminated and ends in a `RangeError`. A direct `eval` is not an omission (no tail call by
/// 13.3.6.1) and an indirect one runs its code in a frame of its own.
#[test]
fn the_builtin_callee_forms_are_not_eliminated_and_end_in_a_range_error() {
    let prelude = "var bound = f.bind(null); var p0 = new Proxy(f, {}); \
         var p1 = new Proxy(f, { apply(t, th, args) { return t(args[0]); } }); ";
    let rows: &[(&str, &str)] = &[
        ("call", "return f.call(null, n - 1);"),
        ("apply", "return f.apply(null, [n - 1]);"),
        ("Reflect.apply", "return Reflect.apply(f, null, [n - 1]);"),
        ("bound", "return bound(n - 1);"),
        ("proxy without trap", "return p0(n - 1);"),
        ("proxy with apply trap", "return p1(n - 1);"),
        ("indirect eval", "return (0, eval)('f(' + (n - 1) + ')');"),
    ];
    let programs: Vec<(&str, String)> = rows
        .iter()
        .map(|(name, body)| {
            (
                *name,
                format!(
                    "\"use strict\"; function f(n) {{ if (n === 0) return 0; {body} }} {prelude} f({FORM_DEPTH});"
                ),
            )
        })
        .collect();
    assert_eq!(
        forms_not_giving(&programs, &range_error()),
        Vec::<String>::new()
    );
}

/// Omission `tail-call-in-construct-frame`: the frame that [[Construct]] made is the omission,
/// not the code kind. With `frame_depth` 2 (the script and one frame) a plain function called
/// with `new` cannot tail call, one called without `new` can, and the plain tail recursion
/// that a constructed function starts is eliminated.
#[test]
fn the_construct_omission_is_the_frame_not_the_code() {
    let helper = "\"use strict\"; function h() { return 1; } ";
    // Not eliminated: a call in tail position of a frame made by [[Construct]].
    for (name, source) in [
        (
            "plain function",
            format!("{helper} function C() {{ return h(); }} new C();"),
        ),
        (
            "base class",
            format!("{helper} class C {{ constructor() {{ return h(); }} }} new C();"),
        ),
        (
            "derived class",
            format!(
                "{helper} class A {{ }} class C extends A {{ constructor() {{ super(); return h(); }} }} new C();"
            ),
        ),
        (
            "Reflect.construct of a plain function",
            format!("{helper} function C() {{ return h(); }} Reflect.construct(C, []);"),
        ),
    ] {
        assert_eq!(run(limits_with_depth(2), &source), range_error(), "{name}");
    }
    // Eliminated: the same function called without `new`.
    let without_new = format!("{helper} function C() {{ return h(); }} C();");
    assert_eq!(
        run(limits_with_depth(2), &without_new),
        normal("1"),
        "the same function without new"
    );
    // Eliminated: what a constructed frame starts (the script, the constructed frame and one).
    let started = format!(
        "\"use strict\"; function g(n) {{ return n === 0 ? 1 : g(n - 1); }} \
         function C() {{ return g({FORM_DEPTH}); }} new C() instanceof C;"
    );
    assert_eq!(
        run(limits_with_depth(3), &started),
        normal("true"),
        "a recursion that a constructed frame starts"
    );
}

/// Which limit ends a recursion through a builtin callee: `reentry_depth` when it is the
/// smaller, `frame_depth` when that is. The depth reached before the `RangeError` says which
/// fired.
#[test]
fn a_recursion_through_a_builtin_ends_in_the_smaller_limit() {
    let prelude = "var bound = f.bind(null); var p0 = new Proxy(f, {}); ";
    let rows: &[(&str, &str)] = &[
        ("call", "return f.call(null, n + 1);"),
        ("bound", "return bound(n + 1);"),
        ("proxy", "return p0(n + 1);"),
        ("Reflect.apply", "return Reflect.apply(f, null, [n + 1]);"),
    ];
    for (name, body) in rows {
        let source = format!(
            "\"use strict\"; var d = 0; function f(n) {{ d = n; {body} }} {prelude} \
             try {{ f(0); }} catch (e) {{ e instanceof RangeError ? d : -1; }}"
        );
        let mut by_reentry = limits();
        by_reentry.frame_depth = 10_000;
        by_reentry.reentry_depth = PROBE_LIMIT as u32;
        let mut by_frames = limits();
        by_frames.frame_depth = PROBE_LIMIT as u32;
        by_frames.reentry_depth = 256;
        let a = run(by_reentry, &source);
        let b = run(by_frames, &source);
        let depth = |o: &Outcome| match o {
            Outcome::Normal(t) => t.parse::<i64>().unwrap_or(-1),
            _ => -1,
        };
        let (da, db) = (depth(&a), depth(&b));
        let reached = PROBE_LIMIT / 4..=PROBE_LIMIT + 4;
        assert!(
            reached.contains(&da) && reached.contains(&db),
            "{name}: reentry_depth {PROBE_LIMIT} stopped at {a:?}, frame_depth {PROBE_LIMIT} stopped at {b:?}"
        );
    }
}

/// A host function that calls its first argument with the other arguments: a re-entry.
fn call_first(cx: &mut Cx<'_, TestHost>, call: HostCall<'_>) -> Completion<Value> {
    let function = call.args.first().copied().unwrap_or(Value::Undefined);
    let rest = call.args.get(1..).unwrap_or(&[]);
    cx.call(function, Value::Undefined, rest).unwrap()
}

/// Omission `tail-call-through-builtin-callee`, the host function: the call in tail position of
/// a host function is an ordinary call, and the function it calls takes a frame above the
/// caller's. With `frame_depth` 3 (the script, `g` and the callee `id`) the hop answers, with 2
/// it is a `RangeError`, where a tail call of a script function in `g` answers with 2. A
/// recursion through the host function ends in the smaller of `frame_depth` and
/// `reentry_depth`.
#[test]
fn a_host_function_as_the_callee_of_a_tail_call_keeps_the_frame() {
    let run_with = |limits: swell::Limits, source: &str| {
        let mut agent = agent_with(limits).unwrap();
        let realm = support::host::realm(&mut agent);
        define_function(&mut agent, &realm, "h", 1, call_first, false);
        eval_text(&mut agent, &realm, source)
    };
    let hop = "\"use strict\"; function id(x) { return x; } function g() { return h(id, 5); } g();";
    assert_eq!(
        run_with(limits_with_depth(3), hop),
        normal("5"),
        "frame_depth 3"
    );
    assert_eq!(
        run_with(limits_with_depth(2), hop),
        range_error(),
        "frame_depth 2"
    );
    let script_callee = "\"use strict\"; function id(x) { return x; } \
                         function g() { return id(5); } g();";
    assert_eq!(
        run_with(limits_with_depth(2), script_callee),
        normal("5"),
        "a script callee at frame_depth 2"
    );

    let recursion = format!(
        "\"use strict\"; function f(n) {{ return n === 0 ? 0 : h(f, n - 1); }} f({FORM_DEPTH});"
    );
    assert_eq!(
        run_with(limits_with_depth(FORM_FRAMES), &recursion),
        range_error(),
        "frame_depth {FORM_FRAMES}"
    );
    let mut by_reentry = limits_with_depth(10_000);
    by_reentry.reentry_depth = FORM_FRAMES;
    assert_eq!(
        run_with(by_reentry, &recursion),
        range_error(),
        "reentry_depth {FORM_FRAMES}"
    );
}

/// The plain forms with 10,000 calls (12 in the collect mode, past `frame_depth` 8), with a
/// step budget and a memory budget of their own.
#[test]
fn ten_thousand_calls_end_normally_under_budgets() {
    let calls: u32 = if cfg!(feature = "collect-every-safe-point") {
        12
    } else {
        10_000
    };
    let mut budgets = limits();
    budgets.frame_depth = 8;
    budgets.steps_per_entry = 100_000_000;
    budgets.memory_bytes = 32 * 1024 * 1024;
    for (name, source) in [
        (
            "return f()",
            format!(
                "\"use strict\"; function f(n) {{ if (n === 0) return 0; return f(n - 1); }} f({calls});"
            ),
        ),
        (
            "arrow",
            format!("\"use strict\"; var f = n => n === 0 ? 0 : f(n - 1); f({calls});"),
        ),
        (
            "for in",
            format!(
                "\"use strict\"; function f(n) {{ if (n === 0) return 0; for (var k in {{ a: 1 }}) return f(n - 1); }} f({calls});"
            ),
        ),
        (
            "finally",
            format!(
                "\"use strict\"; function f(n) {{ if (n === 0) return 0; try {{ }} finally {{ return f(n - 1); }} }} f({calls});"
            ),
        ),
    ] {
        assert_eq!(run(budgets, &source), normal("0"), "{name}");
    }
}
