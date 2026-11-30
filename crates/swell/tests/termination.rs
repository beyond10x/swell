//! The state a terminated run leaves (`docs/design/host-interface.md`, decision 10;
//! `docs/design/engine.md`, decision 3): no `catch` or `finally` block runs, the frames are
//! dropped, the agent stays `Alive` after every termination but `EngineFault`, a host function
//! cannot end a termination, and the same script run twice spends the same steps. Run also with
//! the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{TestHost, agent_with, limits, realm};
use support::script::{Outcome, define_function, eval_text};
use swell::{
    Abrupt, Agent, AgentState, Brand, Completion, Cx, HostCall, HostObjectSpec, PropertyKey,
    Prototype, Realm, Root, Termination, Value,
};

/// HOST-69 (`html:killing-scripts`): `var f; try { while (true) {} } finally { f = 1; }` ends
/// in `Terminated(StepBudget)`, and the script `f` then answers `Normal(undefined)`: the
/// `finally` block did not run.
#[test]
fn host_69_finally_does_not_run_after_step_budget() {
    let mut limits = limits();
    limits.steps_per_entry = 1_000;
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var f; try { while (true) {} } finally { f = 1; }"
        ),
        Outcome::Terminated(Termination::StepBudget)
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "f;"),
        Outcome::Normal("undefined".to_string())
    );
    // Nor a `catch` block, nor one of a calling frame.
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var c = 0; function g() { try { while (true) {} } catch (e) { c = 1; } } \
             try { g(); } catch (e) { c = 2; } finally { c = 3; }"
        ),
        Outcome::Terminated(Termination::StepBudget)
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "c;"),
        Outcome::Normal("0".to_string())
    );
}

/// Whether this run is the gate's with the collector at every safe point: the feature
/// `collect-every-safe-point`, without `SWELL_FULL_COUNTS=1` (which the lane `slow` sets).
fn in_the_collect_gate() -> bool {
    cfg!(feature = "collect-every-safe-point")
        && !std::env::var("SWELL_FULL_COUNTS").is_ok_and(|value| value == "1")
}

/// The step budget and the memory room above the realm of
/// [`host_70_agent_stays_alive_after_each_budget`]: 10,000 steps and 64 KiB, the full counts,
/// which the lane `slow` (`SWELL_FULL_COUNTS=1`) runs in both modes; a quarter of each, 2,500
/// steps and 16 KiB, in the gate with the collector at every safe point, where every step
/// collects (the test took 29.0 s there with the full counts at a load of 100 to 110 on 17
/// cores, cargo-nextest). The memory script charges the same bytes per step whatever the
/// budget, so a quarter of the room is filled in a quarter of the steps, and it still ends in
/// the memory budget before the step budget, as with the full counts.
fn host_70_budgets() -> (u64, u64) {
    if in_the_collect_gate() {
        (2_500, 16 * 1024)
    } else {
        (10_000, 64 * 1024)
    }
}

/// HOST-70: after `Terminated(StepBudget)`, `Terminated(MemoryBudget)` and
/// `Terminated(Interrupted)`, `state()` reads `Alive` and the script `1` answers `Normal(1)`.
/// The memory budget is the realm's bytes plus 64 KiB, which the memory script fills with
/// Arrays long before its 10,000 steps (a quarter of each in the collect gate,
/// [`host_70_budgets`]); they are held by its function's frame only, so the collection after
/// the termination frees them for the next script.
///
/// After the memory budget the next entry runs as HOST-188 to HOST-190 state, so the host makes
/// the room HOST-190 states: it holds [`ROOM_FOR_ONE`] charged during the memory script and
/// gives it back after the termination (the budget is the realm's bytes, the room and that
/// charge), and the room for `1` is at least that whatever the script's last refused growth
/// left. Each answer of `1` is read with no allocation (`support::host::number_answer`): a
/// description of it makes the String "1", whose slot can need a growth of the arena of
/// Strings that the room does not cover. Before, the budget was the realm's bytes and the room,
/// and `1` was described: on 2026-11-24 with the collector at every safe point, at a realm of
/// 232 functions (the base of `story:tests-hold-at-any-size-of-the-realm`), a description of
/// `1` was refused (`Terminated(MemoryBudget)` from `ToString`), and at that realm padded by 2
/// to 200 functions none was. The test prints the room after the termination and after the
/// host's credit.
#[test]
fn host_70_agent_stays_alive_after_each_budget() {
    let realm_bytes = {
        let mut agent = support::host::agent().unwrap();
        let _realm = realm(&mut agent);
        agent.heap_bytes().unwrap()
    };
    let (steps, room) = host_70_budgets();
    let mut limits = limits();
    limits.steps_per_entry = steps;
    limits.memory_bytes = realm_bytes + room + ROOM_FOR_ONE;
    let budget = limits.memory_bytes;
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    let one = |agent: &mut Agent<TestHost>, realm: &Realm| {
        support::host::number_answer(agent, realm, "1;")
    };

    assert_eq!(
        eval_text(&mut agent, &realm, "while (true) {}"),
        Outcome::Terminated(Termination::StepBudget)
    );
    assert_eq!(agent.state(), AgentState::Alive);
    assert_eq!(one(&mut agent, &realm), Ok(1.0));

    let held = agent
        .with_cx(&realm, |cx| cx.charge_host_bytes(ROOM_FOR_ONE))
        .unwrap()
        .unwrap();
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "function grow() { var a = []; while (true) a = [a, a]; } grow();"
        ),
        Outcome::Terminated(Termination::MemoryBudget)
    );
    assert_eq!(agent.state(), AgentState::Alive);
    let ended = budget - agent.heap_bytes().unwrap();
    agent.credit_host_bytes(held).unwrap();
    let given = budget - agent.heap_bytes().unwrap();
    println!("room after the memory budget: {ended} bytes, {given} after the host's credit");
    assert!(given >= ROOM_FOR_ONE, "room {given}");
    assert_eq!(one(&mut agent, &realm), Ok(1.0));

    let script = support::script::parse(&mut agent, &realm, "while (true) {}");
    agent.interrupt_handle().interrupt();
    let outcome = agent.evaluate_script(&script).unwrap();
    assert_eq!(
        support::script::describe(&mut agent, &realm, outcome),
        Outcome::Terminated(Termination::Interrupted)
    );
    assert_eq!(agent.state(), AgentState::Alive);
    assert_eq!(one(&mut agent, &realm), Ok(1.0));
}

/// The room the host of [`an_agent_that_ended_in_memory_budget_runs_again_after_a_collection`]
/// holds charged during the fill and gives back after the collection: 16 KiB.
///
/// What it rests on, measured on `7a7bf0a` in both modes: since the parse and compile step is
/// charged to the budget (the copy of the source, the tree, the scope analysis, the compile
/// step's scratch and the code), the second script needs 11,563 bytes of room above
/// `heap_bytes()` to answer `Normal(10)` (its parse peaks there: the tree 3,879 bytes, the
/// compile step's scratch with the bound of one node's expansion, 2,240 bytes; it keeps 2,078
/// in its record, and its run peaks at 1,632 more), and `n;` before it keeps 645 bytes in its
/// record: 12,208 bytes, 4,176 below this room. Without it the room after the collection was
/// what the collection credited, the elements of the fill's `a` and its frame (9,291 bytes in
/// the default mode, 12,363 at 16 KiB), which depends on where the fill's last doubling
/// stopped: the second script then ended in `Terminated(MemoryBudget)` in the default mode and
/// passed by 155 bytes in the collect gate.
const AFTER_FILL_ROOM: u64 = 16 * 1024;

/// The slots of the arena of objects that [`pin_objects`] leaves free in the collect mode: 16.
const FREE_AFTER_THE_PINS: u64 = 16;

/// The least rise of `heap_bytes()` that one object the host keeps cannot make by itself: 2 KiB.
/// Such an object is charged its record's property table; an arena of objects that grows is
/// charged its new slots, at least 16 of 212 bytes.
const GROWTH_FLOOR: u64 = 2 * 1024;

/// The brand of the objects [`pin_objects`] makes.
const PIN_BRAND: Brand = Brand(188);

/// The global object and the keys `pin` and `next` of a realm, rooted once, and the global `pin`
/// declared (`null`), so that a call of [`pin_objects`] makes the objects it keeps and nothing
/// else: no root, no string, no property of the global object.
struct Pins {
    global: Root,
    pin: Root,
    next: Root,
}

impl Pins {
    fn new(agent: &mut Agent<TestHost>, realm: &Realm) -> Pins {
        let global = support::host::global(agent, realm);
        let (pin, next) = agent
            .with_cx(realm, |cx| {
                let object = support::host::object(cx, &global);
                let pin = cx.new_string("pin").unwrap();
                let next = cx.new_string("next").unwrap();
                cx.set(object, PropertyKey::String(pin), Value::Null, true)
                    .unwrap()
                    .unwrap();
                (
                    cx.root(Value::String(pin)).unwrap(),
                    cx.root(Value::String(next)).unwrap(),
                )
            })
            .unwrap();
        Pins { global, pin, next }
    }
}

/// Keeps `count` more objects in the global `pin` of `realm`, as `count` runs of the script `pin
/// = { next: pin };` would: each a host object with no prototype whose property `next` holds the
/// one before it. The host makes them in one call, with no safe point, so that no collection runs
/// while they are made.
fn pin_objects(agent: &mut Agent<TestHost>, realm: &Realm, pins: &Pins, count: u64) {
    agent
        .with_cx(realm, |cx| {
            let (Value::Object(global), Value::String(pin), Value::String(next)) = (
                cx.get(&pins.global).unwrap(),
                cx.get(&pins.pin).unwrap(),
                cx.get(&pins.next).unwrap(),
            ) else {
                panic!("the roots of the pins");
            };
            let (pin, next) = (PropertyKey::String(pin), PropertyKey::String(next));
            for _ in 0..count {
                let previous = cx.get_property(global, pin).unwrap().unwrap();
                let object = cx
                    .new_host_object(HostObjectSpec {
                        prototype: Prototype::Null,
                        brand: PIN_BRAND,
                        data: None,
                        error_kind: None,
                        overrides: None,
                    })
                    .unwrap()
                    .unwrap();
                cx.set(object, next, previous, true).unwrap().unwrap();
                cx.set(global, pin, Value::Object(object), true)
                    .unwrap()
                    .unwrap();
            }
        })
        .unwrap();
}

/// How many objects the host of
/// [`an_agent_that_ended_in_memory_budget_runs_again_after_a_collection`] keeps before its probe
/// and before its fill, so that [`FREE_AFTER_THE_PINS`] slots of the arena of objects of a fresh
/// realm stay free: read in an agent of its own, which keeps one object at a time
/// ([`pin_objects`]) until `heap_bytes()` rises by more than [`GROWTH_FLOOR`]. None in the
/// default mode.
///
/// Why: the fill and the probe keep one object per iteration until the arena grows, and every
/// instruction of theirs collects in the collect mode. On 2026-11-27 in that mode, in the test
/// profile (opt-level 0), the arena of a fresh realm grew at 378,244 bytes, the fill made 645
/// objects, most of them in the free slots below that growth, and the test took 5.1 s alone.
/// The objects the host keeps take those slots with no safe point, so the probe and the fill
/// meet the growth after about [`FREE_AFTER_THE_PINS`] objects, and the fill then makes what
/// the room above the growth holds, as before.
fn pins_before_the_fill() -> u64 {
    if !cfg!(feature = "collect-every-safe-point") {
        return 0;
    }
    let mut agent = support::host::agent().unwrap();
    let realm = realm(&mut agent);
    let pins = Pins::new(&mut agent, &realm);
    let mut before = agent.heap_bytes().unwrap();
    for kept in 0..1_u64 << 16 {
        pin_objects(&mut agent, &realm, &pins, 1);
        let after = agent.heap_bytes().unwrap();
        if after.saturating_sub(before) > GROWTH_FLOOR {
            // The objects kept before this one filled the arena.
            return kept.saturating_sub(FREE_AFTER_THE_PINS);
        }
        before = after;
    }
    panic!("no growth of the arena of objects in 65,536 objects");
}

/// Where the arena of objects of `agent` grows next, as the fill below meets it: the script
/// `a.push({});`, run once per entry on a global Array `a`, keeps one more object and one more
/// element each time, as an iteration of the fill does, until one run raises `heap_bytes()` by
/// more than 64 bytes for each object kept and 16 more. An object `{}` and its element are
/// charged a few hundred bytes, and the elements of `a` grow by doubling, 16 bytes an element,
/// so to at most 32 bytes for each object kept; the arena of objects grows by doubling too, 212
/// bytes a slot, to at least as many slots as objects are kept, and at least 16. Answers the
/// reading before that run and the rise; the agent keeps the objects, so it is a probe and not
/// the agent under test.
fn next_object_doubling(agent: &mut Agent<TestHost>, realm: &Realm) -> (u64, u64) {
    let declare = support::script::parse(agent, realm, "var a = [];");
    let outcome = agent.evaluate_script(&declare).unwrap();
    assert!(matches!(outcome, swell::Outcome::Normal(_)), "{outcome:?}");
    let script = support::script::parse(agent, realm, "a.push({});");
    let mut before = agent.heap_bytes().unwrap();
    for kept in 0..1_u64 << 16 {
        let outcome = agent.evaluate_script(&script).unwrap();
        assert!(matches!(outcome, swell::Outcome::Normal(_)), "{outcome:?}");
        let after = agent.heap_bytes().unwrap();
        let rise = after.saturating_sub(before);
        if rise > 64 * (kept + 16) {
            return (before, rise);
        }
        before = after;
    }
    panic!("no growth of the arena of objects in 65,536 objects");
}

/// An agent that ended in `Terminated(MemoryBudget)` runs again after a collection.
///
/// How the budget is found, from readings the test makes itself: a probe agent with the test
/// limits makes its realm and pushes one object per entry on an Array, as the fill does
/// ([`next_object_doubling`]), until the arena of objects grows; the reading before that growth
/// is `doubles_at` and the growth is
/// `doubling`. The agent under test has `memory_bytes` `doubles_at + doubling` plus `room` (64
/// KiB; 4 KiB with the collector at every safe point, in the gate and in the lane `slow` alike,
/// where each safe point walks the whole heap: with 64 KiB and the pins the test took 4.4 s
/// alone in the lane's collect build on 2026-11-27, over its bound of 2.5) plus
/// [`AFTER_FILL_ROOM`], which its host holds charged (`charge_host_bytes`) during the fill. So
/// the fill below, which keeps every object it makes, passes that growth of the arena whatever
/// the realm holds, and ends by memory about `room` further on (each iteration adds an element
/// to `a`, whose capacity is charged as it doubles, so the room lasts far fewer iterations than
/// the million steps). `collect()` answers `Normal`, the host gives its charge back
/// (`credit_host_bytes`), `n` reads the objects the fill made, and a second script that makes
/// ten objects and an Array answers `Normal(10)`: its records take the slots the fill's records
/// left free, which are more than it needs since the fill made at least `room` worth of objects
/// past the growth, and its parse and run take the room the credit gave back, which is at least
/// [`AFTER_FILL_ROOM`] whatever the fill's last doublings did: `heap_bytes()` is at most
/// `memory_bytes` after the termination (HOST-171), the collection lowers it, and the credit
/// lowers it by that much.
///
/// In the collect mode the host of the probe and of the agent under test first keeps all but
/// [`FREE_AFTER_THE_PINS`] of the free slots of the arena of objects
/// ([`pins_before_the_fill`]), so that the probe and the fill meet the growth after a few
/// objects rather than after every free slot of the realm.
///
/// `n` and the answer of the second script are read with no allocation
/// (`support::host::number_answer`): `eval_text` writes a Number as a String the engine makes,
/// and where the arena of Strings has no free slot left that String needs the arena to grow,
/// which the room cannot hold. Measured on 2026-11-26 with `Math.random` in the realm: at
/// `SWELL_TEST_REALM_FUNCTIONS` 200 the padded realm leaves that arena two free slots after a
/// collection and the third String grows it by 53,248 bytes; in the collect mode the room after
/// the credit was 39,310 bytes, and the String of the second script's `10` ended in
/// `Terminated(MemoryBudget)`.
///
/// The budget is not taken from the realm's own reading plus a constant: the fill ends where
/// the arena of objects runs out of slots, and how many it has free above a realm moves with
/// every object a realm gains. Measured on 2026-11-24 in the collect mode: the realm's charge
/// was 214,160 bytes with 256 slots of objects; the realm plus 32 KiB let the fill make 15
/// objects before the growth to 512 slots (54,272 bytes) was refused, and the second script
/// found free slots. With the 11 functions of `story:math-constants-and-exact-functions` the
/// realm's charge was 219,907, the fill made 4 objects before that refusal, and the second
/// script, which needed the same growth, was refused it with 28,451 bytes of room. The test
/// prints the probe's readings, `n`, and the room and `live_bytes()` after the collection; that
/// day in the collect mode, at the realm of that story, the arena grew by 54,272 bytes at
/// 222,702, the budget was 309,742, the fill made 260 objects and the room after the credit was
/// 31,246 bytes; with its `Math` table installed a second time the realm had passed 256 slots,
/// the arena grew from 512 by 108,544 bytes at 286,682, and the fill made 760.
#[test]
fn an_agent_that_ended_in_memory_budget_runs_again_after_a_collection() {
    let kept = pins_before_the_fill();
    let fill =
        "var n = 0; function fill() { var a = []; while (true) { a.push({}); n++; } } fill();";
    let again =
        "(function () { var a = []; for (var i = 0; i < 10; i++) a.push({}); return a.length; })()";
    // The three scripts the test runs after its readings, parsed once and let go before them, and
    // the two that answer run once and collected, by the probe and by the agent under the budget
    // alike: their parses and runs make Strings, environments and objects that take slots and,
    // where a realm fills an arena to its capacity, grow it by tens of KiB, which the budget's
    // room does not hold. The growth stays charged once the scripts are let go, so it is in
    // `doubles_at`, and the parses and runs after the fill find the slots.
    let warm_parses = |agent: &mut Agent<TestHost>, realm: &Realm| {
        for source in [fill, "n;", again] {
            drop(support::script::parse(agent, realm, source));
        }
        assert_eq!(
            support::host::number_answer(agent, realm, "var n = 0; n;"),
            Ok(0.0)
        );
        assert_eq!(support::host::number_answer(agent, realm, again), Ok(10.0));
        // Room in the atom table for the names the probe and the fill parse: 128 names no
        // other script uses, parsed and let go. A realm that leaves the table full takes the
        // first new name of a parse as a growth of 41,984 bytes (at 202 host functions, the
        // probe's `var a = [];` after the keys of `Pins`), in the probe's reading and not in
        // the agent's, or the other way round. The table keeps the room it grew to, charged.
        let names = (0..128)
            .map(|i| format!("warmName{i}"))
            .collect::<Vec<_>>()
            .join(", ");
        drop(support::script::parse(
            agent,
            realm,
            &format!("var {names};"),
        ));
        assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
    };
    let (doubles_at, doubling) = {
        let mut probe = support::host::agent().unwrap();
        let realm = realm(&mut probe);
        warm_parses(&mut probe, &realm);
        let pins = Pins::new(&mut probe, &realm);
        pin_objects(&mut probe, &realm, &pins, kept);
        next_object_doubling(&mut probe, &realm)
    };
    let room = if cfg!(feature = "collect-every-safe-point") {
        4
    } else {
        64
    } * 1024;
    let mut limits = limits();
    limits.memory_bytes = doubles_at + doubling + room + AFTER_FILL_ROOM;
    let budget = limits.memory_bytes;
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    warm_parses(&mut agent, &realm);
    let pins = Pins::new(&mut agent, &realm);
    pin_objects(&mut agent, &realm, &pins, kept);
    let held = agent
        .with_cx(&realm, |cx| cx.charge_host_bytes(AFTER_FILL_ROOM))
        .unwrap()
        .unwrap();

    assert_eq!(
        eval_text(&mut agent, &realm, fill),
        Outcome::Terminated(Termination::MemoryBudget)
    );
    let ended_at = agent.heap_bytes().unwrap();
    assert!(
        ended_at >= doubles_at + doubling,
        "the fill ended at {ended_at}, before the arena's growth of {doubling} at {doubles_at}"
    );
    assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
    agent.credit_host_bytes(held).unwrap();
    let after = budget - agent.heap_bytes().unwrap();
    assert!(after >= AFTER_FILL_ROOM, "room {after}");
    let live = agent.live_bytes().unwrap();
    let made = support::host::number_answer(&mut agent, &realm, "n;")
        .unwrap_or_else(|outcome| panic!("n did not answer: {outcome}"));
    println!(
        "the arena of objects grows by {doubling} bytes at {doubles_at}; budget {budget}; the \
         fill ended at {ended_at} and made {made} objects; after the collection and the credit: \
         room {after} bytes, live_bytes {live}"
    );
    assert_eq!(
        support::host::number_answer(&mut agent, &realm, again),
        Ok(10.0)
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// The room HOST-190 states for the script `1`: 3 KiB. Measured once the compile step charged
/// what a node's expansion holds as it is made, in both modes: `1` needs 2,228 bytes of room
/// above `heap_bytes()` to answer and `1 + 1` needs 2,322 (3,440 and 3,895 before, when the
/// step charged a bound of 2,240 bytes for one node's expansion that takes 224).
const ROOM_FOR_ONE: u64 = 3 * 1024;

/// What the host of [`after_a_fill`] holds charged during the fill and gives back after it.
const HELD_DURING_FILL: u64 = 16 * 1024;

/// An agent after `var a = []; while (true) a.push({});`, a loop that keeps every object it
/// makes, ended in `Terminated(MemoryBudget)`, and a `collect()`: `memory_bytes` is the realm's
/// bytes, 64 KiB and [`HELD_DURING_FILL`], which the host charged (`charge_host_bytes`) before
/// the loop. Before the loop the host kept a root of the String `"kept"`. The agent, its realm,
/// the host's charge, the root and `memory_bytes`.
fn after_a_fill() -> (
    swell::Agent<TestHost>,
    swell::Realm,
    swell::HostBytes,
    swell::Root,
    u64,
) {
    let realm_bytes = {
        let mut agent = support::host::agent().unwrap();
        let _realm = realm(&mut agent);
        agent.heap_bytes().unwrap()
    };
    let mut limits = limits();
    limits.memory_bytes = realm_bytes + 64 * 1024 + HELD_DURING_FILL;
    let budget = limits.memory_bytes;
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    let swell::Outcome::Normal(kept) = support::script::eval(&mut agent, &realm, "'kept'") else {
        panic!("'kept' did not answer");
    };
    let held = agent
        .with_cx(&realm, |cx| cx.charge_host_bytes(HELD_DURING_FILL))
        .unwrap()
        .unwrap();
    assert_eq!(
        eval_text(&mut agent, &realm, "var a = []; while (true) a.push({});"),
        Outcome::Terminated(Termination::MemoryBudget)
    );
    assert!(agent.heap_bytes().unwrap() <= budget);
    assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
    (agent, realm, held, kept, budget)
}

/// The host charges what is free of `budget` past `room`, so that `memory_bytes - heap_bytes()`
/// reads exactly `room`; the charge.
fn leave_room(
    agent: &mut swell::Agent<TestHost>,
    realm: &swell::Realm,
    budget: u64,
    room: u64,
) -> swell::HostBytes {
    let free = budget - agent.heap_bytes().unwrap();
    let charge = agent
        .with_cx(realm, |cx| cx.charge_host_bytes(free - room))
        .unwrap()
        .unwrap();
    assert_eq!(budget - agent.heap_bytes().unwrap(), room, "the room left");
    charge
}

/// HOST-188: after the fill of [`after_a_fill`] ended in `Terminated(MemoryBudget)` and the host
/// charged all the room left, so that `memory_bytes - heap_bytes()` reads 0, the calls that take
/// no memory answer: `state()` reads `Alive`, `collect()` answers `Normal`, the root the host
/// kept reads `"kept"`, the script `1` answers `Terminated(MemoryBudget)` (HOST-189), and
/// dropping the root, `credit_host_bytes` of both charges and dropping the agent end without a
/// fault or a panic.
#[test]
fn host_188_calls_that_take_no_memory_answer_with_a_room_of_0() {
    let (mut agent, realm, held, kept, budget) = after_a_fill();
    let free = budget - agent.heap_bytes().unwrap();
    let rest = leave_room(&mut agent, &realm, budget, 0);
    assert_eq!(agent.state(), AgentState::Alive);
    assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
    assert_eq!(
        budget - agent.heap_bytes().unwrap(),
        0,
        "the room after collect"
    );
    let read = agent
        .with_cx(&realm, |cx| {
            let value = cx.get(&kept).unwrap();
            support::script::show(cx, value)
        })
        .unwrap();
    assert_eq!(read, "\"kept\"");
    assert_eq!(
        eval_text(&mut agent, &realm, "1;"),
        Outcome::Terminated(Termination::MemoryBudget)
    );
    assert_eq!(agent.state(), AgentState::Alive);
    drop(kept);
    assert_eq!(agent.credit_host_bytes(rest).unwrap(), free);
    assert_eq!(agent.credit_host_bytes(held).unwrap(), HELD_DURING_FILL);
    assert_eq!(agent.state(), AgentState::Alive);
    drop(agent);
}

/// The script `1` in `realm`, parsed and evaluated: the Number it answered and the steps it
/// spent, read before the answer is read (a read begins an entry).
///
/// The answer is read with no allocation (`support::host::number_of`), so that the room
/// HOST-190 states, [`ROOM_FOR_ONE`], is the script's alone. A description of the Number
/// (`support::script::describe`) makes the String "1", whose slot needs a growth of the arena of
/// Strings when the realm left that arena full, and where that falls moves with every String a
/// realm holds: on 2026-11-24, at a realm of 232 functions (the base of
/// `story:tests-hold-at-any-size-of-the-realm`), a description of the `1` that had answered was
/// refused (`Terminated(MemoryBudget)` from `ToString`) in both modes, and at that realm padded
/// by 2 to 200 functions none was.
fn one(agent: &mut swell::Agent<TestHost>, realm: &swell::Realm) -> (Result<f64, String>, u64) {
    let outcome = support::script::eval(agent, realm, "1;");
    let steps = agent.last_entry_steps().unwrap();
    (support::host::number_of(agent, realm, outcome), steps)
}

/// HOST-189 and HOST-190 after a loop that keeps every object it makes ended in
/// `Terminated(MemoryBudget)` ([`after_a_fill`]): with 1,000 bytes of room, read as
/// `memory_bytes - heap_bytes()` with no trial entry, the script `1` answers
/// `Terminated(MemoryBudget)` twice in a row with the same `heap_bytes()` after each, and
/// `parse_script` of it answers `Parsed::Terminated(MemoryBudget)` with that reading; `state()`
/// reads `Alive` after each and `collect()` answers `Normal`. After the host gave back what it
/// charged during the fill and the room it took (`credit_host_bytes`), the room is at least
/// those 16 KiB whatever the loop's last refused growth left; with the room set to
/// [`ROOM_FOR_ONE`], `1` answers `Normal(1)` with the steps it spends in an agent that never
/// ended in the memory budget and has the same room.
#[test]
fn host_189_190_one_runs_after_a_memory_budget_termination_once_the_host_made_room() {
    let (mut agent, realm, held, _kept, budget) = after_a_fill();
    let small = leave_room(&mut agent, &realm, budget, 1_000);
    let mut after = Vec::new();
    for _ in 0..2 {
        assert_eq!(
            eval_text(&mut agent, &realm, "1;"),
            Outcome::Terminated(Termination::MemoryBudget)
        );
        assert_eq!(agent.state(), AgentState::Alive);
        after.push(agent.heap_bytes().unwrap());
    }
    assert_eq!(after[0], after[1], "heap_bytes() after each");
    assert!(matches!(
        agent
            .parse_script(&realm, swell::Source::Utf8("1;"), None)
            .unwrap(),
        swell::Parsed::Terminated(Termination::MemoryBudget)
    ));
    assert_eq!(agent.heap_bytes().unwrap(), after[0]);
    assert_eq!(agent.state(), AgentState::Alive);
    assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));

    agent.credit_host_bytes(small).unwrap();
    agent.credit_host_bytes(held).unwrap();
    let room = budget - agent.heap_bytes().unwrap();
    assert!(room >= HELD_DURING_FILL, "room {room}");
    let _rest = leave_room(&mut agent, &realm, budget, ROOM_FOR_ONE);
    let (answer, steps) = one(&mut agent, &realm);
    assert_eq!(answer, Ok(1.0));
    assert!(steps > 0);

    let fresh_budget = limits().memory_bytes;
    let mut fresh = agent_with(limits()).unwrap();
    let fresh_realm = support::host::realm(&mut fresh);
    assert!(fresh.collect().is_ok());
    let _fresh_rest = leave_room(&mut fresh, &fresh_realm, fresh_budget, ROOM_FOR_ONE);
    assert_eq!(one(&mut fresh, &fresh_realm), (answer, steps));
    println!(
        "after the fill: room {room} bytes once the host gave its charges back; 1 spent {steps} steps"
    );
}

/// A host function that calls its argument, catches the termination it answers and returns
/// `undefined`, counting its calls.
fn catcher(cx: &mut Cx<'_, TestHost>, call: HostCall<'_>) -> Completion<Value> {
    cx.host_mut().count += 1;
    let function = call.args.first().copied().unwrap_or(Value::Undefined);
    let answer = cx.call(function, Value::Undefined, &[]).unwrap();
    assert_eq!(answer, Err(Abrupt::Terminated(Termination::StepBudget)));
    // Every later call of the run answers the same termination (decision 10).
    assert_eq!(
        cx.call(function, Value::Undefined, &[]).unwrap(),
        Err(Abrupt::Terminated(Termination::StepBudget))
    );
    Ok(Value::Undefined)
}

/// HOST-72: a host function that catches `Abrupt::Terminated` from `cx.call` and returns
/// `Ok(Value::Undefined)` does not end the termination: the outermost entry answers
/// `Terminated` with the same reason and no further script statement runs.
#[test]
fn host_72_a_host_function_cannot_end_a_termination() {
    let mut limits = limits();
    limits.steps_per_entry = 1_000;
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    define_function(&mut agent, &realm, "catcher", 1, catcher, false);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var after = 0; function spin() { while (true) {} } \
             try { catcher(spin); } finally { after = 2; } after = 1;"
        ),
        Outcome::Terminated(Termination::StepBudget)
    );
    assert_eq!(agent.host().count, 1);
    assert_eq!(
        eval_text(&mut agent, &realm, "after;"),
        Outcome::Normal("0".to_string())
    );
}

/// The argument of `fib` in [`same_script_twice_gives_the_same_steps_and_value`] and the value
/// it answers: `fib(12)`, 144, the full count, in the default mode; `fib(7)`, 13, with the
/// collector at every safe point, where every step collects, in the gate and in the lane `slow`
/// (`SWELL_FULL_COUNTS=1`) alike (the test took 43.3 s there with `fib(12)`, 465 calls a run
/// and four runs, at a load of 100 to 110 on 17 cores, cargo-nextest, and 4.4 CPU seconds alone
/// in the lane, measured on 2026-11-22). `fib(7)` makes 41 calls a run, each with its frames
/// live across the collections of the calls below it, which is what the collect mode looks at,
/// and its steps are compared run for run in the same way.
fn fib_argument_and_value() -> (u32, u32) {
    if cfg!(feature = "collect-every-safe-point") {
        (7, 13)
    } else {
        (12, 144)
    }
}

/// The epic, item 13 (decision 13, non-determinism): the same script run twice, in two fresh
/// agents and twice in one, answers the same value and spends the same steps.
#[test]
fn same_script_twice_gives_the_same_steps_and_value() {
    let (n, fib) = fib_argument_and_value();
    let source = format!(
        "function fib(n) {{ return n < 2 ? n : fib(n - 1) + fib(n - 2); }} \
         var o = {{ a: 1, b: 2 }}; var s = \"\"; for (var k in o) s += k + o[k]; \
         var caught; try {{ null.x; }} catch (e) {{ caught = e.name; }} \
         s + fib({n}) + caught;"
    );
    let source = source.as_str();
    let mut answers = Vec::new();
    for _ in 0..2 {
        let mut agent = agent_with(limits()).unwrap();
        let realm = realm(&mut agent);
        for _ in 0..2 {
            let outcome = eval_text(&mut agent, &realm, source);
            answers.push((outcome, agent.last_entry_steps().unwrap()));
        }
    }
    assert_eq!(
        answers[0].0,
        Outcome::Normal(format!("\"a1b2{fib}TypeError\""))
    );
    assert!(answers[0].1 > 0);
    for answer in &answers {
        assert_eq!(answer, &answers[0]);
    }
}
