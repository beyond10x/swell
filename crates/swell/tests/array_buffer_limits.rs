//! `ArrayBuffer` and the host's limits (`story:array-buffer`; ECMA-262 25.1,
//! `#sec-arraybuffer-objects`; `docs/design/host-interface.md`, decisions 2, 6 and 9, and the
//! requirements HOST-11, HOST-122, HOST-230 and HOST-231): the memory budget refuses an
//! allocation, a growth or a copy of a data block with a `RangeError` the script can catch and
//! the agent stays `Alive`; the host's `host_resize_array_buffer` is asked before a `resize`;
//! a host function detaches a buffer; a zero-fill or a copy of bytes charges a step per 64
//! bytes. Run also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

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
    let before = agent.heap_bytes().unwrap();

    assert_eq!(eval_text(&mut agent, &realm, &caught), text("RangeError"));
    assert_eq!(
        eval_text(&mut agent, &realm, &resizable),
        text("RangeError")
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "new ArrayBuffer(1 << 27)"),
        Outcome::Throw("RangeError".to_string())
    );
    assert_eq!(agent.state(), AgentState::Alive);
    agent.collect().unwrap();
    assert_eq!(agent.heap_bytes().unwrap(), before, "nothing stays charged");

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

    // Handled: the engine does not resize.
    agent.host_mut().state_mut::<Resizes>().handled = true;
    assert_eq!(
        scripted_text(&mut agent, &realm, "b.resize(12); String(b.byteLength);"),
        "2"
    );
    assert_eq!(calls(&mut agent), vec![8, 2, 2, 12]);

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
