//! `ArrayBuffer` and the host's limits (`story:array-buffer`; ECMA-262 25.1,
//! `#sec-arraybuffer-objects`; `docs/design/host-interface.md`, decisions 2, 6 and 9, and the
//! requirements HOST-11, HOST-122, HOST-230 and HOST-231): the memory budget refuses an
//! allocation, a growth or a copy of a data block with a `RangeError` the script can catch and
//! the agent stays `Alive`; the host's `host_resize_array_buffer` is asked before a `resize`;
//! a host function detaches a buffer; a zero-fill or a copy of bytes charges a step per 64
//! bytes. Run also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use std::cell::Cell;
use support::host::{TestHost, agent, agent_with, limits, realm};
use support::script::{Outcome, define_function, eval_text};
use support::scripted::{Hooks, Scripted};
use swell::{
    Agent, AgentState, Completion, Cx, Handled, HookCx, HostCall, Job, LoadRequest, ObjectRef,
    Outcome as HostOutcome, Parsed, Realm, Source, Termination, Value,
};

/// The text of a String the script answers, as `support::script::show` writes it.
fn text(of: &str) -> Outcome {
    Outcome::Normal(format!("\"{of}\""))
}

/// The bytes an agent with the test limits holds after its realm and a collection: the base of
/// a budget with a room of its own.
fn realm_bytes() -> u64 {
    let mut agent = agent().unwrap();
    let _realm = realm(&mut agent);
    agent.collect().unwrap();
    agent.heap_bytes().unwrap()
}

/// The template of a script that runs the statement in place of `%` and answers `'RangeError'`
/// when the statement throws one, `'no error'` when it does not, and `'other: ...'` for any
/// other throw.
const TRY_RANGE: &str =
    "try { %; 'no error' } catch (e) { e instanceof RangeError ? 'RangeError' : 'other: ' + e }";

/// `TRY_RANGE` around the statement `statement`.
fn try_range(statement: &str) -> String {
    TRY_RANGE.replace('%', statement)
}

/// HOST-11 (`#sec-arraybuffer-length-options`, `#sec-createbytedatablock`): `new ArrayBuffer(n)`
/// of a length over the memory budget throws a `RangeError` the script catches; uncaught it
/// is the run's `Throw`, never `Terminated(MemoryBudget)`; nothing stays charged after it and
/// the agent is `Alive` and allocates a buffer that fits.
#[test]
fn host_11_new_array_buffer_over_the_budget_throws_a_range_error() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    // 2^27 bytes is twice the memory budget of the test limits.
    let caught = try_range("new ArrayBuffer(1 << 27)");
    let resizable = try_range("new ArrayBuffer(8, { maxByteLength: 1 << 27 })");
    assert_eq!(eval_text(&mut agent, &realm, &caught), text("RangeError"));
    assert_eq!(
        eval_text(&mut agent, &realm, &resizable),
        text("RangeError")
    );
    agent.collect().unwrap();
    // `live_bytes()`: the uncaught RangeError may take the last free slot of an arena the realm
    // leaves full and grow it (by 57,344 bytes at 8 host functions of `task test-realm-sizes`),
    // and the arenas keep their capacity; a block left charged is in the live reading. The
    // attempts run six times and the runs reuse their slots.
    let before = agent.live_bytes().unwrap();
    support::host::assert_the_runs_reuse_their_slots(&mut agent, "the refusals", |agent| {
        assert_eq!(eval_text(agent, &realm, &caught), text("RangeError"));
        assert_eq!(eval_text(agent, &realm, &resizable), text("RangeError"));
        assert_eq!(
            eval_text(agent, &realm, "new ArrayBuffer(1 << 27)"),
            Outcome::Throw("RangeError".to_string())
        );
        assert_eq!(agent.state(), AgentState::Alive);
        agent.collect().unwrap();
        assert_eq!(agent.live_bytes().unwrap(), before, "nothing stays charged");
    });

    assert_eq!(
        eval_text(&mut agent, &realm, "String(new ArrayBuffer(16).byteLength)"),
        text("16")
    );
}

/// What the hook of HOST-122 records and answers.
struct Resizes {
    /// The `new_byte_length` of each call of `host_resize_array_buffer`.
    calls: Vec<u64>,
    /// Whether the host answers `Handled` (else `Unhandled`).
    handled: bool,
}

fn host_resize_array_buffer(
    cx: &mut HookCx<'_, Scripted>,
    _buffer: ObjectRef,
    new_byte_length: u64,
) -> Completion<Handled> {
    let resizes = cx.host_mut().state_mut::<Resizes>();
    resizes.calls.push(new_byte_length);
    Ok(if resizes.handled {
        Handled::Handled
    } else {
        Handled::Unhandled
    })
}

fn host_enqueue_generic_job(_cx: &mut HookCx<'_, Scripted>, _job: Job) {}
fn host_enqueue_timeout_job(_cx: &mut HookCx<'_, Scripted>, _job: Job, _milliseconds: f64) {}
fn host_enqueue_finalization_registry_cleanup_job(_cx: &mut HookCx<'_, Scripted>, _job: Job) {}
fn host_load_imported_module(_cx: &mut HookCx<'_, Scripted>, _request: LoadRequest) {}
fn host_system_utc_epoch_nanoseconds(_cx: &mut HookCx<'_, Scripted>, _global: ObjectRef) -> i128 {
    0
}

const RESIZE_HOOKS: Hooks = Hooks {
    host_enqueue_generic_job,
    host_enqueue_timeout_job,
    host_enqueue_finalization_registry_cleanup_job,
    host_load_imported_module,
    host_system_utc_epoch_nanoseconds,
    host_resize_array_buffer,
    ..Hooks::PROVIDED
};

/// The completion value of `source` in `realm` as text (a thrown error by its name).
fn scripted_text(agent: &mut Agent<Scripted>, realm: &Realm, source: &str) -> String {
    let script = match agent
        .parse_script(realm, Source::Utf8(source), None)
        .unwrap()
    {
        Parsed::Parsed(script) => script,
        other => panic!("{source:?} answered {other:?}"),
    };
    match agent.evaluate_script(&script).unwrap() {
        HostOutcome::Normal(root) => agent
            .with_cx(realm, |cx| match cx.get(&root).unwrap() {
                Value::String(string) => cx.to_rust_string_lossy(string).unwrap(),
                other => format!("{other:?}"),
            })
            .unwrap(),
        HostOutcome::Throw(root) => agent
            .with_cx(realm, |cx| {
                let Value::Object(error) = cx.get(&root).unwrap() else {
                    panic!("{source:?} threw a value that is not an object");
                };
                let key = swell::PropertyKey::String(cx.new_string("name").unwrap());
                let Ok(Ok(Value::String(name))) = cx.get_property(error, key) else {
                    panic!("{source:?} threw an error with no name");
                };
                format!("throw {}", cx.to_rust_string_lossy(name).unwrap())
            })
            .unwrap(),
        HostOutcome::Terminated(termination) => format!("Terminated({termination:?})"),
    }
}

/// HOST-122 (`#sec-hostresizearraybuffer`, `#sec-arraybuffer.prototype.resize`):
/// `buffer.resize(n)` on a resizable buffer calls `host_resize_array_buffer` with `n`. After
/// `Unhandled` the engine resizes to `n`; after `Handled` it does not resize (a hook has no
/// way to set the length, so `byteLength` reads what it did before). A buffer that is not
/// resizable, a detached one and a length over `maxByteLength` throw before the hook is asked,
/// and a `resize` to the length it has is asked too.
#[test]
fn host_122_resize_calls_the_hook_and_obeys_handled_and_unhandled() {
    let state = Resizes {
        calls: Vec::new(),
        handled: false,
    };
    let mut agent = Agent::new(
        Scripted::new(state, RESIZE_HOOKS),
        support::host::limits(),
        support::host::seeds(),
    )
    .unwrap();
    let realm = match support::host::create_realm(&mut agent, None, None).unwrap() {
        HostOutcome::Normal(realm) => realm,
        other => panic!("create_realm answered {other:?}"),
    };
    let calls = |agent: &mut Agent<Scripted>| agent.host().state::<Resizes>().calls.clone();

    let setup = "var b = new ArrayBuffer(4, { maxByteLength: 16 }); String(b.byteLength);";
    assert_eq!(scripted_text(&mut agent, &realm, setup), "4");
    assert_eq!(calls(&mut agent), Vec::<u64>::new());

    // Unhandled: the engine resizes, to a larger and to a smaller length, and to the same.
    for (length, expected) in [(8_u64, "8"), (2, "2"), (2, "2")] {
        let source = format!("b.resize({length}); String(b.byteLength);");
        assert_eq!(scripted_text(&mut agent, &realm, &source), expected);
    }
    assert_eq!(calls(&mut agent), vec![8, 2, 2]);

    // Handled: the host has refused or taken over the resize; the engine's buffer stays as it
    // was, so every length a script can read is what it was before, and a slice of it has the
    // length it had.
    agent.host_mut().state_mut::<Resizes>().handled = true;
    let read =
        "[b.byteLength, b.maxByteLength, b.resizable, b.detached, b.slice().byteLength].join()";
    assert_eq!(scripted_text(&mut agent, &realm, read), "2,16,true,false,2");
    assert_eq!(
        scripted_text(&mut agent, &realm, "b.resize(12); String(b.byteLength);"),
        "2"
    );
    assert_eq!(
        scripted_text(&mut agent, &realm, "b.resize(0); String(b.byteLength);"),
        "2"
    );
    assert_eq!(scripted_text(&mut agent, &realm, read), "2,16,true,false,2");
    assert_eq!(calls(&mut agent), vec![8, 2, 2, 12, 0]);
    // The engine resizes again once the host leaves the resize to it.
    agent.host_mut().state_mut::<Resizes>().handled = false;
    assert_eq!(
        scripted_text(&mut agent, &realm, "b.resize(3); String(b.byteLength);"),
        "3"
    );
    agent.host_mut().state_mut::<Resizes>().handled = true;
    assert_eq!(calls(&mut agent), vec![8, 2, 2, 12, 0, 3]);

    // No call of the hook for a TypeError or a RangeError.
    let before = calls(&mut agent);
    for (source, expected) in [
        ("new ArrayBuffer(4).resize(2);", "throw TypeError"),
        ("b.resize(17);", "throw RangeError"),
        ("b.resize(-1);", "throw RangeError"),
        (
            "var d = new ArrayBuffer(4, { maxByteLength: 8 }); d.transfer(); d.resize(1);",
            "throw TypeError",
        ),
    ] {
        assert_eq!(
            scripted_text(&mut agent, &realm, source),
            expected,
            "{source}"
        );
    }
    assert_eq!(calls(&mut agent), before);
}

/// A host function `detach(buffer)` that calls `Cx::detach_array_buffer` and answers what the
/// call completed with.
fn detach(cx: &mut Cx<'_, TestHost>, call: HostCall<'_>) -> Completion<Value> {
    let Some(Value::Object(buffer)) = call.args.first().copied() else {
        panic!("detach is called with an object: `Cx` takes an `ObjectRef`");
    };
    cx.detach_array_buffer(buffer)
        .unwrap()
        .map(|()| Value::Undefined)
}

/// HOST-230 (`#sec-detacharraybuffer`): a host function that calls `cx.detach_array_buffer`
/// on an `ArrayBuffer` whose detach key is `undefined` gets `Ok` with a normal completion, and
/// `byteLength` then reads 0 and `detached` reads true; on a value that is not an
/// `ArrayBuffer` it gets `Ok` with a `Throw` completion of a `TypeError` and detaches
/// nothing. A buffer detached twice stays detached with no error.
#[test]
fn host_230_a_host_function_detaches_a_buffer() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    define_function(&mut agent, &realm, "detach", 1, detach, false);

    let source = "var b = new ArrayBuffer(8, { maxByteLength: 16 });\n\
                  var before = b.byteLength + ',' + b.detached + ',' + b.maxByteLength;\n\
                  var r = detach(b);\n\
                  var again = detach(b);\n\
                  [before, r, again, b.byteLength, b.detached, b.maxByteLength, b.resizable].join('/')";
    assert_eq!(
        eval_text(&mut agent, &realm, source),
        text("8,false,16///0/true/0/true")
    );

    // A value that is not an ArrayBuffer: a TypeError, and the object is unchanged.
    let source = "var o = { byteLength: 3, detached: false };\n\
                  var seen = [];\n\
                  for (var v of [o, [], new Map(), function () {}, ArrayBuffer.prototype]) {\n\
                    try { detach(v); seen.push('no error'); }\n\
                    catch (e) { seen.push(e instanceof TypeError ? 'TypeError' : 'other'); }\n\
                  }\n\
                  seen.join(',') + '/' + o.byteLength + ',' + o.detached";
    assert_eq!(
        eval_text(&mut agent, &realm, source),
        text("TypeError,TypeError,TypeError,TypeError,TypeError/3,false")
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// HOST-231 (`#sec-arraybuffer.prototype.resize`, `#sec-arraybuffercopyanddetach`): `resize`,
/// `transfer` and `transferToFixedLength` of a buffer to a length larger than what is left of
/// the memory budget throw a `RangeError` the script can catch, the agent stays `Alive`, the
/// buffer keeps its length and its data and is not detached, and nothing stays charged.
#[test]
fn host_231_resize_and_transfer_over_the_budget_throw_a_range_error() {
    const MIB: u64 = 1 << 20;
    let mut limits = limits();
    limits.memory_bytes = realm_bytes() + 3 * MIB;
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);

    let setup = "var MiB = 1 << 20;\n\
                 var b = new ArrayBuffer(8, { maxByteLength: 2 * MiB });\n\
                 var c = new ArrayBuffer(8);\n\
                 var hog = new ArrayBuffer(2 * MiB);\n\
                 'ready'";
    assert_eq!(eval_text(&mut agent, &realm, setup), text("ready"));

    let attempts = [
        "b.resize(2 * MiB)",
        "c.transfer(2 * MiB)",
        "c.transferToFixedLength(2 * MiB)",
        "b.transfer(2 * MiB)",
        "b.transferToFixedLength(2 * MiB)",
    ];
    let run = |agent: &mut Agent<TestHost>| {
        let mut seen = Vec::new();
        for attempt in attempts {
            seen.push(eval_text(agent, &realm, &try_range(attempt)));
        }
        seen
    };
    // The first round grows the arenas the errors use; the second is the reading.
    assert_eq!(run(&mut agent), vec![text("RangeError"); attempts.len()]);
    agent.collect().unwrap();
    let before = agent.heap_bytes().unwrap();
    assert_eq!(run(&mut agent), vec![text("RangeError"); attempts.len()]);
    assert_eq!(agent.state(), AgentState::Alive);
    agent.collect().unwrap();
    assert_eq!(agent.heap_bytes().unwrap(), before, "nothing stays charged");

    let state = "[b.byteLength, b.detached, b.maxByteLength, c.byteLength, c.detached].join(',')";
    assert_eq!(
        eval_text(&mut agent, &realm, state),
        text("8,false,2097152,8,false")
    );
    // What fits is still allowed: a growth within what is left, and a transfer that fits.
    let fits = "b.resize(MiB / 2); var t = c.transfer(MiB / 4);\n\
                [b.byteLength, c.detached, t.byteLength].join(',')";
    assert_eq!(
        eval_text(&mut agent, &realm, fits),
        text("524288,true,262144")
    );
}

/// An allocation the allocator refuses is a `RangeError`, never an abort or a termination
/// (`#sec-createbytedatablock`: "If it is impossible to create such a Data Block, throw a
/// RangeError exception"; `#sec-allocatearraybuffer`, the NOTE of the resizable case): with a
/// memory budget that allows 2^50 bytes, `new ArrayBuffer(2 ** 50)` and a `resizable` buffer
/// with `maxByteLength` 2^50 are both a `RangeError` and the agent stays `Alive`.
#[test]
fn an_allocator_refusal_is_a_range_error_not_an_abort() {
    let mut limits = limits();
    limits.memory_bytes = 1 << 52;
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    let fixed = try_range("new ArrayBuffer(2 ** 50)");
    let resizable = try_range("new ArrayBuffer(0, { maxByteLength: 2 ** 50 })");
    assert_eq!(eval_text(&mut agent, &realm, &fixed), text("RangeError"));
    assert_eq!(
        eval_text(&mut agent, &realm, &resizable),
        text("RangeError")
    );
    agent.collect().unwrap();
    let before = agent.heap_bytes().unwrap();
    assert_eq!(eval_text(&mut agent, &realm, &fixed), text("RangeError"));
    assert_eq!(
        eval_text(&mut agent, &realm, &resizable),
        text("RangeError")
    );
    assert_eq!(agent.state(), AgentState::Alive);
    agent.collect().unwrap();
    assert_eq!(agent.heap_bytes().unwrap(), before, "nothing stays charged");
    assert_eq!(
        eval_text(&mut agent, &realm, "String(new ArrayBuffer(8).byteLength)"),
        text("8")
    );
}

/// The step unit of the zero-fill and of the byte copy (`story:array-buffer`, one step per 64
/// bytes): under a step budget of 2^18 + 2^17, `new ArrayBuffer(2 ** 24)` is `Normal` and
/// charged 2^18 steps (2^24 / 64, and a handful for the script's own instructions), and
/// `new ArrayBuffer(2 ** 24).slice()` ends in `Terminated(StepBudget)`: the zero-fill takes
/// 2^18 and the copy of `slice` 2^18 more.
#[test]
fn new_array_buffer_charges_a_step_per_64_bytes() {
    const FILL: u64 = (1 << 24) / 64;
    let mut limits = limits();
    limits.steps_per_entry = FILL + FILL / 2;
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);

    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "'' + new ArrayBuffer(2 ** 24).byteLength"
        ),
        text("16777216")
    );
    // The answer is a String, which `show` reads without an entry of its own: an entry of the
    // agent starts the counter again.
    let steps = agent.last_entry_steps().unwrap();
    assert!(
        (FILL..FILL + 64).contains(&steps),
        "{steps} steps for the zero-fill of 2^24 bytes, {FILL} expected"
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "new ArrayBuffer(2 ** 24).slice()"),
        Outcome::Terminated(Termination::StepBudget)
    );
}

/// The outcome of `source` in a fresh agent and realm with the host function `detach`.
fn run_with_detach(source: &str) -> Outcome {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    define_function(&mut agent, &realm, "detach", 1, detach, false);
    eval_text(&mut agent, &realm, source)
}

/// `source` with the helper `T(f)`: the String of `f()`, or the name of what it threw.
fn with_t(source: &str) -> String {
    format!(
        "function T(f) {{ try {{ return String(f()); }} catch (e) {{ return e instanceof Error ? e.name : 'thrown ' + e; }} }}\n{source}"
    )
}

/// A Proxy newTarget whose `prototype` getter answers a fresh object each time and counts.
const FRESH_NT: &str = "var n = 0;\n\
    function mkNt() {\n\
      return new Proxy(function () {}, { get(t, k, r) {\n\
        if (k === 'prototype') { n++; var p = Object.create(ArrayBuffer.prototype); p.tag = n; return p; }\n\
        return Reflect.get(t, k, r); } });\n\
    }\n";

/// The prototype a getter answers is the one the new buffer gets, with a collection at every
/// safe point (run with `--features collect-every-safe-point`), for a fixed and a resizable one.
#[test]
fn fresh_prototype_from_new_target_survives_the_allocation() {
    let source = format!(
        "{FRESH_NT}\
         var out = [];\n\
         for (var i = 0; i < 3; i++) {{\n\
           var b = Reflect.construct(ArrayBuffer, [1 << 18], mkNt());\n\
           var junk = []; for (var j = 0; j < 8; j++) junk.push({{ j }});\n\
           out.push(Object.getPrototypeOf(b).tag === n && b.byteLength === (1 << 18));\n\
         }}\n\
         var b2 = Reflect.construct(ArrayBuffer, [64, {{ maxByteLength: 1 << 20 }}], mkNt());\n\
         out.push(Object.getPrototypeOf(b2).tag === n, b2.maxByteLength, b2.resizable);\n\
         out.join()"
    );
    assert_eq!(
        run_with_detach(&source),
        text("true,true,true,true,1048576,true")
    );
}

/// A length above `maxByteLength` is a RangeError before the prototype is read (step 3.a of
/// AllocateArrayBuffer before step 5), a failing ToIndex before the options are read, a missing
/// `new` before ToIndex, ToIndex before the options.
#[test]
fn constructor_step_order() {
    let source = with_t(&format!(
        "{FRESH_NT}\
         var r = [];\n\
         r.push(T(function () {{ return Reflect.construct(ArrayBuffer, [8, {{ maxByteLength: 4 }}], mkNt()); }}), n);\n\
         r.push(T(function () {{ return Reflect.construct(ArrayBuffer, [-1], mkNt()); }}), n);\n\
         var log = [];\n\
         r.push(T(function () {{ return new ArrayBuffer(-1, {{ get maxByteLength() {{ log.push('max'); return 1; }} }}); }}), log.length);\n\
         r.push(T(function () {{ return new ArrayBuffer({{ valueOf() {{ log.push('len'); return 1; }} }}, {{ get maxByteLength() {{ log.push('max'); return 2; }} }}); }}), log.join('+'));\n\
         var side = 0;\n\
         r.push(T(function () {{ return ArrayBuffer({{ valueOf() {{ side++; return 1; }} }}); }}), side);\n\
         r.join()"
    ));
    assert_eq!(
        run_with_detach(&source),
        text("RangeError,0,RangeError,0,RangeError,0,[object ArrayBuffer],len+max,TypeError,0")
    );
}

/// The length and the options of the constructor.
#[test]
fn constructor_lengths_and_options() {
    let source = with_t(
        "var r = [];\n\
         function d(b) { return b.byteLength + '/' + b.maxByteLength + '/' + b.resizable; }\n\
         r.push(T(function () { return d(new ArrayBuffer()); }));\n\
         r.push(T(function () { return d(new ArrayBuffer(1.9)); }));\n\
         r.push(T(function () { return d(new ArrayBuffer(-0.5)); }));\n\
         r.push(T(function () { return d(new ArrayBuffer(NaN)); }));\n\
         r.push(T(function () { return d(new ArrayBuffer(3, { maxByteLength: undefined })); }));\n\
         r.push(T(function () { return d(new ArrayBuffer(3, {})); }));\n\
         r.push(T(function () { return d(new ArrayBuffer(3, 5)); }));\n\
         r.push(T(function () { return d(new ArrayBuffer(0, { maxByteLength: 0 })); }));\n\
         r.push(T(function () { return d(new ArrayBuffer(1, { maxByteLength: '3' })); }));\n\
         r.push(T(function () { return d(new ArrayBuffer(1, { maxByteLength: null })); }));\n\
         r.push(T(function () { return d(new ArrayBuffer(0, { maxByteLength: null })); }));\n\
         r.push(T(function () { return d(new ArrayBuffer(0, { maxByteLength: -1 })); }));\n\
         r.push(T(function () { return d(new ArrayBuffer(0, { maxByteLength: NaN })); }));\n\
         r.push(T(function () { return d(new ArrayBuffer(Infinity)); }));\n\
         r.push(T(function () { return d(new ArrayBuffer(2 ** 53)); }));\n\
         r.push(T(function () { return d(new ArrayBuffer(0, { maxByteLength: 2 ** 53 })); }));\n\
         r.push(T(function () { return d(new ArrayBuffer(2 ** 53 - 1)); }));\n\
         r.push(T(function () { return d(new ArrayBuffer(0, { get maxByteLength() { throw new SyntaxError('x'); } })); }));\n\
         r.push(T(function () { return d(new ArrayBuffer(4, { get maxByteLength() { var j = []; for (var i = 0; i < 30; i++) j.push({}); return 8; } })); }));\n\
         r.push(T(function () { return Object.getPrototypeOf(Reflect.construct(ArrayBuffer, [1], new Proxy(function () {}, { get(t, k, r) { return k === 'prototype' ? 5 : Reflect.get(t, k, r); } }))) === ArrayBuffer.prototype; }));\n\
         r.join()",
    );
    assert_eq!(
        run_with_detach(&source),
        text(
            "0/0/false,1/1/false,0/0/false,0/0/false,3/3/false,3/3/false,3/3/false,0/0/true,1/3/true,RangeError,0/0/true,RangeError,0/0/true,RangeError,RangeError,RangeError,RangeError,SyntaxError,4/8/true,true"
        )
    );
}

/// Property attributes, names, lengths and the tag of everything the unit defines.
#[test]
fn property_attributes_names_and_lengths() {
    let source = with_t(
        "var AP = ArrayBuffer.prototype, r = [];\n\
         function desc(o, k) { var x = Object.getOwnPropertyDescriptor(o, k); if (!x) return 'none'; return (x.get ? 'g' : '') + (x.set ? 's' : '') + ('value' in x ? 'v' : '') + (x.writable ? 'w' : '') + (x.enumerable ? 'e' : '') + (x.configurable ? 'c' : ''); }\n\
         function acc(k) { return Object.getOwnPropertyDescriptor(AP, k).get; }\n\
         r.push(['length', 'name', 'prototype', 'isView'].map(function (k) { return desc(ArrayBuffer, k); }).concat(desc(ArrayBuffer, Symbol.species)).join(' '));\n\
         r.push(['constructor', 'byteLength', 'detached', 'maxByteLength', 'resizable', 'resize', 'slice', 'transfer', 'transferToFixedLength'].map(function (k) { return desc(AP, k); }).concat(desc(AP, Symbol.toStringTag)).join(' '));\n\
         r.push(ArrayBuffer.length + ',' + ArrayBuffer.name + ',' + ArrayBuffer.isView.length + ',' + ArrayBuffer.isView.name);\n\
         r.push(['resize', 'slice', 'transfer', 'transferToFixedLength'].map(function (k) { return AP[k].name + AP[k].length; }).join(','));\n\
         r.push(['byteLength', 'detached', 'maxByteLength', 'resizable'].map(function (k) { return acc(k).name + acc(k).length; }).join(','));\n\
         var sp = Object.getOwnPropertyDescriptor(ArrayBuffer, Symbol.species).get;\n\
         r.push(sp.name + sp.length + (sp.call(5) === 5) + (ArrayBuffer[Symbol.species] === ArrayBuffer));\n\
         r.push(Reflect.ownKeys(AP).map(String).sort().join());\n\
         r.push(Reflect.ownKeys(ArrayBuffer).map(String).sort().join());\n\
         r.push(AP[Symbol.toStringTag] + Object.prototype.toString.call(new ArrayBuffer(1)) + (Object.getPrototypeOf(AP) === Object.prototype) + (Object.getPrototypeOf(ArrayBuffer) === Function.prototype) + (AP.constructor === ArrayBuffer));\n\
         r.push(T(function () { return new AP.slice(); }) + T(function () { return new (acc('byteLength'))(); }) + T(function () { return new ArrayBuffer.isView(); }) + T(function () { return new sp(); }));\n\
         r.push(['isView', 'x', 1, null, undefined, {}, [], new ArrayBuffer(1), new Proxy(new ArrayBuffer(1), {}), new Proxy({}, {})].map(function (v, i) { return i == 0 ? 'f' : ArrayBuffer.isView(v) ? 'T' : 'F'; }).join('') + ArrayBuffer.isView() + ArrayBuffer.isView.call(null, 1));\n\
         r.join('|')",
    );
    let expected = [
        "vc vc v vwc gc",
        "vwc gc gc gc gc vwc vwc vwc vwc vc",
        "1,ArrayBuffer,1,isView",
        "resize1,slice2,transfer0,transferToFixedLength0",
        "get byteLength0,get detached0,get maxByteLength0,get resizable0",
        "get [Symbol.species]0truetrue",
        "Symbol(Symbol.toStringTag),byteLength,constructor,detached,maxByteLength,resizable,resize,slice,transfer,transferToFixedLength",
        "Symbol(Symbol.species),isView,length,name,prototype",
        "ArrayBuffer[object ArrayBuffer]truetruetrue",
        "TypeErrorTypeErrorTypeErrorTypeError",
        "fFFFFFFFFFfalsefalse",
    ]
    .join("|");
    assert_eq!(run_with_detach(&source), text(&expected));
}

/// Accessors and methods on a `this` that is not an ArrayBuffer are a TypeError, on a detached
/// buffer the accessors read 0 and `resizable` stays; the order of the checks of `resize`,
/// `transfer` and `slice` on a detached or fixed-length buffer.
#[test]
fn this_checks_detached_accessors_and_check_order() {
    let source = with_t(
        "var AP = ArrayBuffer.prototype, r = [];\n\
         var names = ['byteLength', 'detached', 'maxByteLength', 'resizable'];\n\
         var bad = [{}, undefined, 1, AP, new Proxy(new ArrayBuffer(1), {})];\n\
         var res = [];\n\
         bad.forEach(function (t) {\n\
           names.forEach(function (k) { res.push(T(function () { return Object.getOwnPropertyDescriptor(AP, k).get.call(t); })); });\n\
           ['resize', 'slice', 'transfer', 'transferToFixedLength'].forEach(function (k) { res.push(T(function () { return AP[k].call(t, 0); })); });\n\
         });\n\
         r.push(res.filter(function (x) { return x !== 'TypeError'; }).length);\n\
         var f = new ArrayBuffer(8), z = new ArrayBuffer(8, { maxByteLength: 16 });\n\
         detach(f); detach(z);\n\
         r.push([f.byteLength, f.maxByteLength, f.resizable, f.detached, z.byteLength, z.maxByteLength, z.resizable, z.detached].join());\n\
         r.push([T(function () { return z.slice(); }), T(function () { return z.resize(1); }), T(function () { return z.resize(-1); }), T(function () { return z.resize(2 ** 53); }), T(function () { return z.transfer(); }), T(function () { return z.transfer(-1); }), T(function () { return z.transferToFixedLength(); }), T(function () { return z.transferToFixedLength(2 ** 53); }), T(function () { return f.resize(-1); }), T(function () { return f.resize(0); })].join());\n\
         var live = new ArrayBuffer(4, { maxByteLength: 8 });\n\
         r.push([T(function () { return live.transfer(9); }), live.detached, T(function () { return live.transfer(2 ** 53); }), live.detached, T(function () { return live.transferToFixedLength(2 ** 53); }), live.detached, T(function () { return live.resize(9); }), T(function () { return live.resize(-1); }), live.byteLength].join());\n\
         r.join('|')",
    );
    assert_eq!(
        run_with_detach(&source),
        text(
            "0|0,0,false,true,0,0,true,true|TypeError,TypeError,RangeError,RangeError,TypeError,RangeError,TypeError,RangeError,TypeError,TypeError|RangeError,false,RangeError,false,RangeError,false,RangeError,RangeError,4"
        )
    );
}

/// The lengths `slice` answers, clamping with negative, huge and non-finite arguments.
#[test]
fn slice_clamping_and_result() {
    let source = with_t(
        "var r = [];\n\
         var b = new ArrayBuffer(10);\n\
         var cases = [[], [-3], [2, -2], [5, 2], [-100, 100], [Infinity], [-Infinity], [undefined, undefined], [0, undefined], [NaN, NaN], [1e300], [0, 2 ** 53], [0, -0], [-0.9, 3.9], ['2', '5'], [null, 4], [10], [9], [11, 12], [-11, -10], [-10, -9]];\n\
         r.push(cases.map(function (a) { return b.slice.apply(b, a).byteLength; }).join());\n\
         var rz = new ArrayBuffer(10, { maxByteLength: 20 });\n\
         var s = rz.slice(2);\n\
         r.push([s.byteLength, s.resizable, s.maxByteLength, s === rz, Object.getPrototypeOf(s) === ArrayBuffer.prototype].join());\n\
         var q = new ArrayBuffer(4);\n\
         Object.setPrototypeOf(q, null);\n\
         var t = ArrayBuffer.prototype.transfer.call(q, 8);\n\
         r.push([Object.getPrototypeOf(t) === ArrayBuffer.prototype, t.byteLength, t.resizable].join());\n\
         r.join('|')",
    );
    assert_eq!(
        run_with_detach(&source),
        text("10,3,6,0,10,0,10,10,10,0,0,10,0,3,3,4,0,1,0,0,1|8,false,8,false,true|true,8,false")
    );
}

/// The species constructor of `slice` answers a fresh buffer, detaches or resizes the receiver,
/// answers the receiver itself, a buffer that is too small, detached, or no buffer.
#[test]
fn slice_species_constructor_cases() {
    let source = with_t(
        "var r = [], b;\n\
         function mk(species, resizable) {\n\
           var x = resizable ? new ArrayBuffer(16, { maxByteLength: 32 }) : new ArrayBuffer(16);\n\
           x.constructor = {}; x.constructor[Symbol.species] = species; return x;\n\
         }\n\
         b = mk(function (n) { return new ArrayBuffer(n + 8); });\n\
         r.push(T(function () { var s = b.slice(2, 10); return s.byteLength + ':' + b.byteLength; }));\n\
         b = mk(function (n) { detach(b); return new ArrayBuffer(n); });\n\
         r.push(T(function () { return b.slice(2, 10); }));\n\
         b = mk(function (n) { b.resize(6); return new ArrayBuffer(n); }, true);\n\
         r.push(T(function () { var s = b.slice(4, 12); return s.byteLength + ':' + b.byteLength; }));\n\
         b = mk(function (n) { b.resize(2); return new ArrayBuffer(n); }, true);\n\
         r.push(T(function () { var s = b.slice(4, 12); return s.byteLength + ':' + b.byteLength; }));\n\
         b = mk(function (n) { b.resize(0); return new ArrayBuffer(n); }, true);\n\
         r.push(T(function () { var s = b.slice(0, 12); return s.byteLength + ':' + b.byteLength; }));\n\
         b = mk(function (n) { b.resize(32); return new ArrayBuffer(n); }, true);\n\
         r.push(T(function () { var s = b.slice(4, 12); return s.byteLength + ':' + b.byteLength; }));\n\
         b = mk(function (n) { return b; });\n\
         r.push(T(function () { return b.slice(0, 4); }));\n\
         b = mk(function (n) { return new ArrayBuffer(n - 1); });\n\
         r.push(T(function () { return b.slice(0, 4); }));\n\
         b = mk(function (n) { return new ArrayBuffer(n); });\n\
         r.push(T(function () { return b.slice(0, 4).byteLength; }));\n\
         b = mk(function (n) { return {}; });\n\
         r.push(T(function () { return b.slice(0, 4); }));\n\
         b = mk(function (n) { return 1; });\n\
         r.push(T(function () { return b.slice(0, 4); }));\n\
         b = mk(function (n) { var x = new ArrayBuffer(n); detach(x); return x; });\n\
         r.push(T(function () { return b.slice(0, 4); }));\n\
         b = mk(function (n) { return new ArrayBuffer(n, { maxByteLength: 100 }); });\n\
         r.push(T(function () { var s = b.slice(0, 4); return s.byteLength + ',' + s.resizable; }));\n\
         b = mk(function (n) { return new ArrayBuffer(1); });\n\
         r.push(T(function () { return b.slice(5, 5).byteLength; }));\n\
         b = mk(1);\n\
         r.push(T(function () { return b.slice(); }));\n\
         b = mk(undefined);\n\
         r.push(T(function () { return b.slice(1).byteLength; }));\n\
         b = mk(null);\n\
         r.push(T(function () { return b.slice(1).byteLength; }));\n\
         b = new ArrayBuffer(4); b.constructor = 1;\n\
         r.push(T(function () { return b.slice(); }));\n\
         b = new ArrayBuffer(4); b.constructor = undefined;\n\
         r.push(T(function () { return b.slice(1).byteLength; }));\n\
         b = new ArrayBuffer(4); b.constructor = { get [Symbol.species]() { throw new RangeError('s'); } };\n\
         r.push(T(function () { return b.slice(); }));\n\
         b = mk(function (n) { for (var i = 0; i < 40; i++) ({}); return new ArrayBuffer(n); });\n\
         r.push(T(function () { return b.slice(1, 9).byteLength; }));\n\
         r.join()",
    );
    assert_eq!(
        run_with_detach(&source),
        text(
            "16:16,TypeError,8:6,8:2,12:0,8:32,TypeError,TypeError,4,TypeError,TypeError,TypeError,4,true,1,TypeError,15,15,TypeError,3,RangeError,8"
        )
    );
}

/// `resize` and `transfer` whose argument's `valueOf` detaches, resizes or transfers the buffer.
#[test]
fn resize_and_transfer_argument_side_effects() {
    let source = with_t(
        "var r = [], b;\n\
         function fresh() { return new ArrayBuffer(8, { maxByteLength: 16 }); }\n\
         b = fresh();\n\
         r.push(T(function () { return b.resize({ valueOf() { detach(b); return 4; } }); }));\n\
         b = fresh();\n\
         r.push(T(function () { b.resize({ valueOf() { b.resize(2); return 12; } }); return b.byteLength; }));\n\
         b = fresh();\n\
         r.push(T(function () { return b.resize({ valueOf() { b.transfer(); return 4; } }); }));\n\
         b = fresh();\n\
         r.push(T(function () { return b.resize({ valueOf() { throw new RangeError('v'); } }); }) + b.byteLength);\n\
         b = fresh();\n\
         r.push(T(function () { return b.transfer({ valueOf() { detach(b); return 4; } }); }));\n\
         b = fresh();\n\
         r.push(T(function () { return b.transferToFixedLength({ valueOf() { b.transfer(); return 4; } }); }));\n\
         b = fresh();\n\
         r.push(T(function () { var t = b.transfer({ valueOf() { b.resize(2); return 12; } }); return [t.byteLength, t.maxByteLength, t.resizable, b.detached].join(); }));\n\
         b = fresh();\n\
         r.push(T(function () { var log = [], t = b.transfer({ valueOf() { log.push('v'); for (var i = 0; i < 30; i++) ({}); return 16; } }); return [log.join(), t.byteLength, t.maxByteLength, t.resizable, b.detached, b.byteLength].join(); }));\n\
         b = fresh();\n\
         r.push(T(function () { var t = b.transferToFixedLength(); return [t.byteLength, t.maxByteLength, t.resizable, b.detached].join(); }));\n\
         b = fresh();\n\
         r.push(T(function () { var t = b.transfer(4); var u = t.transfer(); return [u.byteLength, u.maxByteLength, u.resizable, t.detached, b.detached].join(); }));\n\
         b = new ArrayBuffer(8);\n\
         r.push(T(function () { var t = b.transfer(16); return [t.byteLength, t.maxByteLength, t.resizable, b.detached].join(); }));\n\
         r.join('|')",
    );
    assert_eq!(
        run_with_detach(&source),
        text(
            "TypeError|12|TypeError|RangeError8|TypeError|TypeError|12,16,true,true|v,16,16,true,true,0|8,8,false,true|4,16,true,true,true|16,16,false,true"
        )
    );
}

/// The live bytes of the heap after `source` ran to a normal end and a collection. The live
/// reading, not `heap_bytes()`: a record the test makes may take the last free slot of an arena
/// the realm leaves full and grow it once (114,688 bytes at 17 host functions of `task
/// test-realm-sizes`), and the arenas keep their capacity (`docs/design/engine.md`, decision 4);
/// a block's bytes, charged or credited, are in both readings.
fn bytes_after(agent: &mut Agent<TestHost>, realm: &Realm, source: &str) -> u64 {
    let outcome = eval_text(agent, realm, source);
    assert!(
        matches!(outcome, Outcome::Normal(_)),
        "{source}: {outcome:?}"
    );
    agent.collect().unwrap();
    agent.live_bytes().unwrap()
}

/// What a buffer of `n` bytes costs: `n` plus one constant for the record; `detach`, `transfer`
/// and the collection of an unreachable buffer give the block back; a growth charges the bytes
/// it adds; a shrink keeps the room (the unit's documented choice). The whole runs six times in
/// one agent, and `heap_bytes()` after a collection is the same after the third run and the
/// sixth (`support::host::assert_the_runs_reuse_their_slots`): the live readings above leave the
/// free slots out.
#[test]
fn buffer_bytes_are_charged_and_given_back() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    define_function(&mut agent, &realm, "detach", 1, detach, false);
    support::host::assert_the_runs_reuse_their_slots(&mut agent, "the buffers", |agent| {
        charge_and_give_back(agent, &realm);
    });
}

/// One run of [`buffer_bytes_are_charged_and_given_back`] in `agent`, whose realm has `detach`.
fn charge_and_give_back(agent: &mut Agent<TestHost>, realm: &Realm) {
    bytes_after(agent, realm, "var g = null; 'ok'");
    let base = bytes_after(agent, realm, "g = null; 'ok'");
    let mut deltas = Vec::new();
    for n in [0_u64, 1, 64, 65, 1 << 20] {
        let held = bytes_after(agent, realm, &format!("g = new ArrayBuffer({n}); 'ok'"));
        deltas.push((n, held - base));
        let freed = bytes_after(agent, realm, "g = null; 'ok'");
        assert_eq!(
            freed, base,
            "a collected buffer of {n} bytes gives all back"
        );
    }
    let record = deltas[0].1;
    for &(n, delta) in &deltas {
        assert_eq!(
            delta,
            record + n,
            "bytes held by a buffer of n bytes: {deltas:?}"
        );
    }
    // detach gives the block back at once, the record stays until the collection.
    let held = bytes_after(
        agent,
        realm,
        "g = new ArrayBuffer(1 << 20); detach(g); 'ok'",
    );
    assert_eq!(held - base, record, "detach credits the block");
    bytes_after(agent, realm, "g = null; 'ok'");
    // transfer: the old block's bytes are given back, the new ones charged.
    let held = bytes_after(
        agent,
        realm,
        "g = new ArrayBuffer(1 << 20).transfer(64); 'ok'",
    );
    assert_eq!(
        held - base,
        record + 64,
        "transfer keeps only the new block"
    );
    bytes_after(agent, realm, "g = null; 'ok'");
    // resize: a growth charges the difference.
    let small = bytes_after(
        agent,
        realm,
        "g = new ArrayBuffer(8, { maxByteLength: 1 << 20 }); 'ok'",
    );
    assert_eq!(small - base, record + 8);
    let grown = bytes_after(agent, realm, "g.resize(1 << 16); 'ok'");
    assert_eq!(
        grown - small,
        (1 << 16) - 8,
        "a growth charges the difference"
    );
    let shrunk = bytes_after(agent, realm, "g.resize(8); 'ok'");
    assert_eq!(
        shrunk, grown,
        "a shrink keeps the room and the charge (documented)"
    );
}

/// A `transfer` to the same length needs the second block while the first is held: the peak is
/// twice the block, a RangeError when the second does not fit, the first untouched. What the
/// refusal leaves is read as `live_bytes()`: the RangeError may take the last free slot of an
/// arena the realm leaves full and grow it once (114,688 bytes at 11 host functions of `task
/// test-realm-sizes`), and the arenas keep their capacity (`docs/design/engine.md`, decision 4).
/// The budget is half a block above the room of a probe that ran the setup and a RangeError of
/// its own and parsed the three scripts after them (`support::host::realm_room`), as the agent
/// runs the setup and the same RangeError before its reading: they grow an arena once where the
/// realm leaves it full, and the room above them is the half block, at every size of the realm.
#[test]
fn transfer_of_the_same_length_needs_room_for_two_blocks() {
    const MIB: u64 = 1 << 20;
    let setup = "var a = new ArrayBuffer(1 << 20); 'ok'";
    let warm = try_range("new ArrayBuffer(1e300)");
    let attempt = try_range("a.transfer()");
    let read = "[a.byteLength, a.detached, a.maxByteLength].join()";
    let shorter = "var t = a.transfer(1 << 18); [a.detached, t.byteLength].join()";
    let prepare = |agent: &mut Agent<TestHost>, realm: &Realm| {
        define_function(agent, realm, "detach", 1, detach, false);
        assert_eq!(eval_text(agent, realm, setup), text("ok"));
        assert_eq!(eval_text(agent, realm, &warm), text("RangeError"));
    };
    let base = support::host::realm_room(|agent, realm| {
        prepare(agent, realm);
        for source in [attempt.as_str(), read, shorter] {
            support::script::parse(agent, realm, source);
        }
    })
    .bytes;
    let mut limits = limits();
    limits.memory_bytes = base + MIB / 2;
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    prepare(&mut agent, &realm);
    agent.collect().unwrap();
    let before = agent.live_bytes().unwrap();
    assert_eq!(eval_text(&mut agent, &realm, &attempt), text("RangeError"));
    assert_eq!(
        eval_text(&mut agent, &realm, read),
        text("1048576,false,1048576")
    );
    assert_eq!(agent.state(), AgentState::Alive);
    agent.collect().unwrap();
    assert_eq!(agent.live_bytes().unwrap(), before);
    // To a shorter length it fits, and the buffer is then detached.
    assert_eq!(eval_text(&mut agent, &realm, shorter), text("true,262144"));
}

const SWEEP: &str = "(function () { try { var a = new ArrayBuffer(1 << 15, { maxByteLength: 1 << 16 }); a.resize(1 << 16); var t = a.transfer(); var s = t.slice(); return 'done'; } catch (e) { return e instanceof RangeError ? 'RangeError' : 'other: ' + e; } })()";

/// What the sweep script does under the memory budget `memory_bytes`: the outcome of the first
/// run, the state after a second identical run, and the bytes after a collection that follows
/// each of the two runs.
fn sweep_run(memory_bytes: u64) -> (Outcome, Outcome, AgentState, u64, u64) {
    let mut limits = limits();
    limits.memory_bytes = memory_bytes;
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    let first = eval_text(&mut agent, &realm, SWEEP);
    agent.collect().unwrap();
    let after_first = agent.heap_bytes().unwrap();
    let second = eval_text(&mut agent, &realm, SWEEP);
    agent.collect().unwrap();
    let after_second = agent.heap_bytes().unwrap();
    (first, second, agent.state(), after_first, after_second)
}

/// A budget sweep over `new ArrayBuffer`, `resize`, `transfer`, `slice` of 64 KiB: each run ends
/// in a RangeError, a normal completion or (in the 72-byte window where the block fits and the
/// record of the object does not: see the edge test below) `Terminated(MemoryBudget)`; the agent
/// is alive and a second run leaves no more behind than the first. The base is the room of a probe
/// that ran the script once (`support::host::realm_room`): its records grow an arena once where
/// the realm leaves it full (114,688 bytes at 17 host functions of `task test-realm-sizes`, more
/// than the 16 KiB above the most the script holds), and every agent of the sweep grows it the
/// same way under its budget. The sweep tries 9 budgets, every 512 bytes from 4,096 below the
/// least budget the script completes under to 128 above it.
#[test]
fn memory_sweep_leaks_nothing_and_keeps_the_agent_alive() {
    let done = text("done");
    let base = support::host::realm_room(|agent, realm| {
        assert_eq!(eval_text(agent, realm, SWEEP), done);
    })
    .bytes;
    // The least budget the script completes under.
    let (mut low, mut high) = (base + 3 * (1 << 15), base + (2 << 16) + (1 << 14));
    assert_ne!(
        sweep_run(low).0,
        done,
        "96 KiB is below what the script holds"
    );
    assert_eq!(sweep_run(high).0, done);
    while high - low > 64 {
        let middle = low + (high - low) / 2;
        if sweep_run(middle).0 == done {
            high = middle;
        } else {
            low = middle;
        }
    }
    let need = high;
    let mut seen = std::collections::BTreeMap::<String, u32>::new();
    let mut budget = need.saturating_sub(4096);
    while budget <= need + 128 {
        let (first, second, state, after_first, after_second) = sweep_run(budget);
        *seen.entry(format!("{first:?}")).or_default() += 1;
        assert_eq!(
            state,
            AgentState::Alive,
            "budget {budget} (need {need}): {first:?}"
        );
        assert!(
            first == done
                || first == text("RangeError")
                || first == Outcome::Terminated(Termination::MemoryBudget),
            "budget {budget} (need {need}): {first:?}"
        );
        assert_eq!(second, first, "budget {budget} (need {need})");
        assert_eq!(
            after_second, after_first,
            "budget {budget} (need {need}): a second run left bytes behind"
        );
        budget += 512;
    }
    assert!(
        seen.len() >= 2 && seen.contains_key(&format!("{done:?}")),
        "{seen:?}: a normal end and a refusal are both seen"
    );
}

/// Steps: the count is one per 64 bytes, in the fill, the copy of `slice` and of `transfer`, and
/// in the growth of `resize`; and the budget is exact.
#[test]
fn steps_are_linear_in_the_bytes_and_the_budget_is_exact() {
    fn steps(limit: Option<u64>, source: &str) -> (Outcome, u64) {
        let mut limits = limits();
        if let Some(limit) = limit {
            limits.steps_per_entry = limit;
        }
        let mut agent = agent_with(limits).unwrap();
        let realm = realm(&mut agent);
        let outcome = eval_text(&mut agent, &realm, source);
        let spent = agent.last_entry_steps().unwrap();
        if matches!(outcome, Outcome::Terminated(_)) {
            assert_eq!(agent.state(), AgentState::Alive);
        }
        (outcome, spent)
    }
    let ops: [(&str, u64, &str); 4] = [
        ("fill", 1, "new ArrayBuffer(N).byteLength > 0 ? 'x' : 'y'"),
        (
            "slice",
            3,
            "new ArrayBuffer(N).slice().byteLength > 0 ? 'x' : 'y'",
        ),
        (
            "transfer",
            3,
            "new ArrayBuffer(N).transfer().byteLength > 0 ? 'x' : 'y'",
        ),
        (
            "resize",
            1,
            "var b = new ArrayBuffer(0, { maxByteLength: N }); b.resize(N); b.byteLength > 0 ? 'x' : 'y'",
        ),
    ];
    for (name, per_block, template) in ops {
        let at = |n: u64| template.replace('N', &n.to_string());
        let small = steps(None, &at(1 << 16)).1;
        let middle = steps(None, &at(1 << 18)).1;
        let large = steps(None, &at(1 << 20)).1;
        assert_eq!(
            middle - small,
            per_block * 3 * (1 << 16) / 64,
            "{name}: {small} {middle} {large}"
        );
        assert_eq!(
            large - middle,
            per_block * 3 * (1 << 18) / 64,
            "{name}: {small} {middle} {large}"
        );
        for less in [1, 2, 63, 64, 65, 130] {
            let (outcome, _) = steps(Some(large - less), &at(1 << 20));
            assert_eq!(
                outcome,
                Outcome::Terminated(Termination::StepBudget),
                "{name} {less}"
            );
        }
        let (outcome, spent) = steps(Some(large), &at(1 << 20));
        assert_eq!(outcome, text("x"), "{name}");
        assert_eq!(spent, large, "{name}");
    }
}

/// A `resize` that ends in `Terminated(StepBudget)` after its growth was reserved: the buffer
/// still reads its old length, and the bytes it holds are the bytes of the length.
#[test]
fn a_resize_cut_by_the_step_budget_leaves_no_capacity_charged() {
    let mut limits = limits();
    limits.steps_per_entry = 1000;
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var b = new ArrayBuffer(0, { maxByteLength: 1 << 20 }); 'ok'"
        ),
        text("ok")
    );
    agent.collect().unwrap();
    // `live_bytes()`: the records of the attempt may take the last free slot of an arena the
    // realm leaves full and grow it (by 57,344 bytes at 9 host functions of `task
    // test-realm-sizes`), and the arenas keep their capacity; room left charged is in the live
    // reading. The attempt runs six times and the runs reuse their slots.
    let before = agent.live_bytes().unwrap();
    support::host::assert_the_runs_reuse_their_slots(&mut agent, "the cut growths", |agent| {
        assert_eq!(
            eval_text(agent, &realm, "b.resize(1 << 20)"),
            Outcome::Terminated(Termination::StepBudget)
        );
        assert_eq!(eval_text(agent, &realm, "'' + b.byteLength"), text("0"));
        agent.collect().unwrap();
        assert_eq!(
            agent.live_bytes().unwrap(),
            before,
            "the room of the cut growth is still charged"
        );
    });
}

/// `transfer`, `transferToFixedLength` and `slice` cut by the step budget after their new block
/// was made: the source keeps its length, its bytes and is not detached, and nothing stays
/// charged (the dropped block credits at once). The attempts run six times in one agent, and
/// `heap_bytes()` after a collection is the same after the third round and the sixth
/// (`support::host::assert_the_runs_reuse_their_slots`): the live reading leaves the free slots
/// out.
#[test]
fn a_transfer_cut_by_the_step_budget_leaves_no_capacity_charged() {
    let mut limits = limits();
    // The fill of 2^16 bytes costs 1024 steps; the new block's fill and the copy cost 2048 more.
    limits.steps_per_entry = 1500;
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    for setup in [
        "var c = new ArrayBuffer(1 << 16); 'ok'",
        "var r = new ArrayBuffer(1 << 16, { maxByteLength: 1 << 20 }); 'ok'",
    ] {
        assert_eq!(eval_text(&mut agent, &realm, setup), text("ok"));
    }
    agent.collect().unwrap();
    // `live_bytes()`: an attempt's records may take the last free slot of an arena the realm
    // leaves full and grow it (by 57,344 bytes at 64 host functions of `task test-realm-sizes`),
    // and the arenas keep their capacity; capacity left charged is in both readings.
    let before = agent.live_bytes().unwrap();
    support::host::assert_the_runs_reuse_their_slots(&mut agent, "the attempts", |agent| {
        for attempt in [
            "c.transfer()",
            "c.transferToFixedLength()",
            "c.transfer(1 << 17)",
            "c.slice()",
            "r.transfer()",
            "r.transferToFixedLength()",
            "r.slice()",
            "r.resize(1 << 20)",
        ] {
            assert_eq!(
                eval_text(agent, &realm, attempt),
                Outcome::Terminated(Termination::StepBudget),
                "{attempt}"
            );
            assert_eq!(agent.state(), AgentState::Alive, "{attempt}");
            assert_eq!(
                eval_text(
                    agent,
                    &realm,
                    "[c.byteLength, c.detached, r.byteLength, r.detached, r.maxByteLength].join()"
                ),
                text("65536,false,65536,false,1048576"),
                "{attempt}"
            );
            agent.collect().unwrap();
            assert_eq!(
                agent.live_bytes().unwrap(),
                before,
                "{attempt} left capacity charged"
            );
        }
    });
}

thread_local! {
    static SAVED: Cell<Option<ObjectRef>> = const { Cell::new(None) };
}

/// A host function that keeps the object it is given, for a test that uses the handle later.
fn grab(_cx: &mut Cx<'_, TestHost>, call: HostCall<'_>) -> Completion<Value> {
    if let Some(Value::Object(object)) = call.args.first().copied() {
        SAVED.with(|saved| saved.set(Some(object)));
    }
    Ok(Value::Undefined)
}

/// `Cx::detach_array_buffer` in a realm other than the buffer's, twice, with a stale handle and
/// with the handle of another agent.
#[test]
fn host_detach_in_another_realm_stale_and_foreign() {
    let mut agent = agent().unwrap();
    let realm_a = realm(&mut agent);
    let realm_b = realm(&mut agent);
    define_function(&mut agent, &realm_a, "grab", 1, grab, false);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm_a,
            "var keep = new ArrayBuffer(8, { maxByteLength: 16 }); grab(keep); 'ok'"
        ),
        text("ok")
    );
    let saved = SAVED.with(Cell::get).unwrap();
    for _ in 0..2 {
        let done = agent
            .with_cx(&realm_b, |cx| {
                cx.detach_array_buffer(saved).map(|c| c.is_ok())
            })
            .unwrap();
        assert_eq!(done, Ok(true));
    }
    assert_eq!(
        eval_text(
            &mut agent,
            &realm_a,
            "[keep.byteLength, keep.detached, keep.maxByteLength, keep.resizable].join()"
        ),
        text("0,true,0,true")
    );
    // Stale: the buffer was collected.
    assert_eq!(
        eval_text(
            &mut agent,
            &realm_a,
            "var tmp = new ArrayBuffer(8); grab(tmp); tmp = null; 'ok'"
        ),
        text("ok")
    );
    let stale = SAVED.with(Cell::get).unwrap();
    agent.collect().unwrap();
    let answer = agent
        .with_cx(&realm_a, |cx| {
            cx.detach_array_buffer(stale).map(|c| c.is_ok())
        })
        .unwrap();
    assert!(answer.is_err(), "a stale handle: {answer:?}");
    assert_eq!(agent.state(), AgentState::Alive);
    // Foreign: the buffer of another agent.
    let mut other = support::host::agent().unwrap();
    let other_realm = realm(&mut other);
    define_function(&mut other, &other_realm, "grab", 1, grab, false);
    assert_eq!(
        eval_text(
            &mut other,
            &other_realm,
            "var k = new ArrayBuffer(4); grab(k); 'ok'"
        ),
        text("ok")
    );
    let foreign = SAVED.with(Cell::get).unwrap();
    let answer = agent
        .with_cx(&realm_a, |cx| {
            cx.detach_array_buffer(foreign).map(|c| c.is_ok())
        })
        .unwrap();
    assert!(answer.is_err(), "a foreign handle: {answer:?}");
    assert_eq!(agent.state(), AgentState::Alive);
    assert_eq!(
        eval_text(&mut other, &other_realm, "'' + k.byteLength"),
        text("4")
    );
}

/// A resizable buffer whose length equals its `maxByteLength` needs room for the block once: the
/// probe of `maxByteLength` is asked while the block of the length is held, so the two are
/// charged at once, and a budget with room for one 1 MiB block refuses a resizable buffer of
/// 1 MiB with `maxByteLength` 1 MiB, though the fixed-length buffer of 1 MiB and the final state
/// of the resizable one hold the same bytes.
#[test]
fn resizable_buffer_at_its_max_needs_room_for_one_block_only() {
    const MIB: u64 = 1 << 20;
    let mut limits = limits();
    limits.memory_bytes = realm_bytes() + MIB + MIB / 2;
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "new ArrayBuffer(1 << 20).byteLength > 0 ? 'x' : 'y'"
        ),
        text("x"),
        "the fixed-length buffer fits"
    );
    agent.collect().unwrap();
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "new ArrayBuffer(1 << 20, { maxByteLength: 1 << 20 }).byteLength > 0 ? 'x' : 'y'"
        ),
        text("x"),
        "the resizable buffer of the same bytes fits"
    );
}

/// A `transfer` of a resizable buffer at its `maxByteLength` holds the old block and one block
/// more at its peak (the probe of `maxByteLength` runs before the block of the length, and the
/// two never are held at once): room for the old block and one more block of 1 MiB is enough, and
/// with room for less a RangeError throws and the buffer is whole.
#[test]
fn resizable_transfer_needs_the_old_block_and_one_more() {
    const MIB: u64 = 1 << 20;
    let script = "var a = new ArrayBuffer(1 << 20, { maxByteLength: 1 << 20 }); 'ok'";
    let mut limits = limits();
    limits.memory_bytes = realm_bytes() + 2 * MIB + MIB / 4;
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    assert_eq!(eval_text(&mut agent, &realm, script), text("ok"));
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var t = a.transfer(); [a.detached, t.byteLength, t.resizable].join()"
        ),
        text("true,1048576,true")
    );

    let mut tight = crate::support::host::limits();
    tight.memory_bytes = realm_bytes() + MIB + MIB / 2;
    let mut agent = agent_with(tight).unwrap();
    let realm = support::host::realm(&mut agent);
    assert_eq!(eval_text(&mut agent, &realm, script), text("ok"));
    assert_eq!(
        eval_text(&mut agent, &realm, &try_range("a.transfer()")),
        text("RangeError")
    );
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "[a.detached, a.byteLength, a.maxByteLength].join()"
        ),
        text("false,1048576,1048576")
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// The script of the edge test: `new ArrayBuffer(1 MiB)`, a caught RangeError answered as such.
/// The block is the most the run asks at once, more than the parse of the script and more than
/// a growth of an arena at every size of `task test-realm-sizes`: with a block of 4 KiB the
/// least budget was set by whichever of those was the largest, which moved with the realm.
const EDGE: &str = "(function () { try { new ArrayBuffer(1048576); return 'done'; } catch (e) { return e instanceof RangeError ? 'RangeError' : 'other'; } })()";

/// The warm-up of the edge test: the records of both ways of [`EDGE`] (the function, a buffer of
/// no bytes, a RangeError of a length past the most), garbage once it answers. Its run and a
/// collection leave free slots for the records of the edge run, so that no record of that run
/// grows an arena the realm leaves full (by 114,688 bytes at 11 host functions of `task
/// test-realm-sizes`, where the window between the block and the record was that growth wide).
const EDGE_WARM: &str = "(function () { new ArrayBuffer(0); try { new ArrayBuffer(1e300); return 'none'; } catch (e) { return e instanceof RangeError ? 'warm' : 'other'; } })()";

/// What `new ArrayBuffer(1 MiB)` does under the memory budget `memory_bytes`, after the warm-up
/// and a collection.
fn edge_run(memory_bytes: u64) -> (Outcome, AgentState) {
    let mut limits = limits();
    limits.memory_bytes = memory_bytes;
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    assert_eq!(eval_text(&mut agent, &realm, EDGE_WARM), text("warm"));
    agent.collect().unwrap();
    let outcome = eval_text(&mut agent, &realm, EDGE);
    (outcome, agent.state())
}

/// Every fourth budget around the least one under which `new ArrayBuffer(1 MiB)` ends normally,
/// from 256 below it to 8 above (the window of the record is 72 wide): the budgets go from a `RangeError` (the block is refused, the script
/// catches it) through a narrow window of `Terminated(MemoryBudget)` (the block fits and the
/// 72-byte record of the object does not: the record is charged as every object is) to a normal
/// end; no other outcome, no budget in the order of the three out of place, and the agent stays
/// `Alive` at each.
#[test]
fn the_exact_edge_of_the_memory_budget_around_a_block() {
    fn rank(outcome: &Outcome) -> u8 {
        match outcome {
            Outcome::Normal(text) if text == "\"RangeError\"" => 0,
            Outcome::Terminated(Termination::MemoryBudget) => 1,
            Outcome::Normal(text) if text == "\"done\"" => 2,
            other => panic!("an outcome that is none of the three: {other:?}"),
        }
    }
    let done = text("done");
    // The room of a probe that ran the warm-up, collected and parsed the edge script, as every
    // agent of the search does: the records grow an arena once where the realm leaves it full
    // (114,688 bytes at 17 host functions of `task test-realm-sizes`), and every agent of the
    // search grows it the same way. The search is the block and 16 KiB above it.
    let base = support::host::realm_room(|agent, realm| {
        assert_eq!(eval_text(agent, realm, EDGE_WARM), text("warm"));
        agent.collect().unwrap();
        support::script::parse(agent, realm, EDGE);
    })
    .bytes;
    let (mut low, mut high) = (base, base + (1 << 20) + (1 << 14));
    assert_eq!(edge_run(high).0, done);
    while high - low > 1 {
        let middle = low + (high - low) / 2;
        if edge_run(middle).0 == done {
            high = middle;
        } else {
            low = middle;
        }
    }
    let edge = high;
    let mut ranks = Vec::new();
    for budget in (edge - 256..=edge + 8).step_by(4) {
        let (outcome, state) = edge_run(budget);
        assert_eq!(state, AgentState::Alive, "budget {budget}: {outcome:?}");
        ranks.push(rank(&outcome));
    }
    assert!(
        ranks.windows(2).all(|pair| pair[0] <= pair[1]),
        "the outcomes are out of order below {edge}: {ranks:?}"
    );
    let terminated = ranks.iter().filter(|&&rank| rank == 1).count();
    assert!(
        terminated <= 32,
        "{terminated} budgets end the run in MemoryBudget: {ranks:?}"
    );
    assert_eq!(ranks[0], 0, "a RangeError 256 bytes below the edge");
    assert_eq!(*ranks.last().unwrap(), 2, "a normal end above the edge");
}
