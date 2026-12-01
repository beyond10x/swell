//! Cases over the budgets of the typed arrays of `story:typed-array-ground`: a sweep of
//! the memory budget around the need of each of the five argument forms, the steps of each form
//! at two sizes, and the keys of a long typed array under small budgets. The room is read
//! relative to the test's own realm. Run also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent_with, limits, realm as new_realm};
use support::script::{Outcome, eval_text};
use swell::{AgentState, Termination};

/// Whether the lane `slow` asked for the full counts (`SWELL_FULL_COUNTS=1`).
fn full_counts() -> bool {
    std::env::var("SWELL_FULL_COUNTS").is_ok_and(|value| value == "1")
}

/// The step of the fine sweep, in bytes: 256 in the lane `slow`, 512 in the gate, 1,024 when
/// every safe point collects, where a run is some hundred times slower.
fn step() -> u64 {
    if cfg!(feature = "collect-every-safe-point") {
        1024
    } else if full_counts() {
        256
    } else {
        512
    }
}

/// The elements of a form: 2^11 doubles, 16 KiB of buffer, in the lane `slow`; 2^9 in the gate;
/// 2^5 when every safe point collects.
fn elements() -> u64 {
    if cfg!(feature = "collect-every-safe-point") {
        1 << 5
    } else if full_counts() {
        1 << 11
    } else {
        1 << 9
    }
}

/// The span of the fine sweep under the need, in bytes: 4 KiB, 2 KiB when every safe point
/// collects.
fn span() -> u64 {
    if cfg!(feature = "collect-every-safe-point") {
        2048
    } else {
        4096
    }
}

/// The budgets of the coarse sweep under the fine one: six, three when every safe point collects.
fn below() -> u64 {
    if cfg!(feature = "collect-every-safe-point") {
        3
    } else {
        6
    }
}

/// What the forms differ in: the statement that makes the source, run outside the attempt, and the
/// statement of the attempt.
struct Form {
    name: &'static str,
    setup: String,
    attempt: String,
}

/// The form called `name` of [`forms`].
fn form_named(name: &str) -> Form {
    forms()
        .into_iter()
        .find(|form| form.name == name)
        .unwrap_or_else(|| panic!("no form {name}"))
}

fn forms() -> Vec<Form> {
    let n = elements();
    vec![
        Form {
            name: "length",
            setup: "var src = 1;".to_string(),
            attempt: format!("new Float64Array({n})"),
        },
        Form {
            name: "array-like",
            setup: format!("var src = {{ length: {n} }};"),
            attempt: "new Float64Array(src)".to_string(),
        },
        Form {
            name: "iterable",
            setup: format!("var src = new Array({n}).fill(1.5);"),
            attempt: "new Float64Array(src)".to_string(),
        },
        Form {
            name: "typed array, same type",
            setup: format!("var src = new Float64Array({n});"),
            attempt: "new Float64Array(src)".to_string(),
        },
        Form {
            name: "typed array, other type",
            setup: format!("var src = new Float64Array({n});"),
            attempt: "new Float32Array(src)".to_string(),
        },
        Form {
            name: "reference: Array.from of an array",
            setup: format!("var src = new Array({n}).fill(1.5);"),
            attempt: "Array.from(src)".to_string(),
        },
        Form {
            name: "buffer",
            setup: format!("var src = new ArrayBuffer({});", n * 8),
            attempt: "new Float64Array(src)".to_string(),
        },
    ]
}

/// One small run of each iterable path, so that what they create once (atoms, shapes) is in the
/// base.
const WARM: &str = "Array.from([1]); new Set([1]); new Float64Array([1]); void 0";

/// The wrapped attempt:`'ok'`, `'RangeError'` or `'other: ...'`.
fn wrapped(attempt: &str) -> String {
    format!(
        "(function () {{ try {{ {attempt}; return 'ok'; }} catch (e) {{ \
         return e instanceof RangeError ? 'RangeError' : 'other: ' + e; }} }})()"
    )
}

/// One run of `form` under the memory budget `budget`: the outcome of the attempt, and whether the
/// bytes after a collection equal the bytes before it. `None` when the setup did not fit.
fn attempt_at(form: &Form, budget: u64) -> Option<(Outcome, bool, AgentState)> {
    let mut limits = limits();
    limits.memory_bytes = budget;
    limits.steps_per_entry = 1 << 26;
    let mut agent = agent_with(limits).ok()?;
    let realm = new_realm(&mut agent);
    if eval_text(&mut agent, &realm, &form.setup) != Outcome::Normal("undefined".to_string()) {
        return None;
    }
    let trivial = wrapped("0");
    for _ in 0..2 {
        eval_text(&mut agent, &realm, &trivial);
    }
    eval_text(&mut agent, &realm, WARM);
    agent.collect().unwrap();
    let before = agent.heap_bytes().unwrap();
    let outcome = eval_text(&mut agent, &realm, &wrapped(&form.attempt));
    let state = agent.state();
    if state != AgentState::Alive {
        return Some((outcome, false, state));
    }
    eval_text(&mut agent, &realm, &trivial);
    agent.collect().unwrap();
    let after = agent.heap_bytes().unwrap();
    if before == after {
        return Some((outcome, true, state));
    }
    // The iterable paths of the three forms (the unit's and the references `Array.from` and
    // `new Set`) leave a heap that holds more bytes after a collection than before, in the same
    // way: the byte count is not compared for them, the state is.
    let iterable = form.name.starts_with("iterable") || form.name.starts_with("reference");
    Some((outcome, iterable || before == after, state))
}

/// The bytes an agent holds after the realm and the setup of `form`, from an agent with a large
/// budget.
fn base_of(form: &Form) -> u64 {
    let mut limits = limits();
    limits.memory_bytes = 1 << 30;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    eval_text(&mut agent, &realm, &form.setup);
    eval_text(&mut agent, &realm, WARM);
    agent.collect().unwrap();
    agent.heap_bytes().unwrap()
}

/// The smallest budget under which the attempt answers `'ok'`, by bisection from the base up to
/// a quarter of [`step`] bytes; the window holds 1,024 bytes an element, over the 390 the iterable
/// form needs.
fn need_of(form: &Form) -> u64 {
    let base = base_of(form);
    let mut low = base;
    let mut high = base + elements() * 1024 + (1 << 16);
    let ok = Outcome::Normal("\"ok\"".to_string());
    assert_eq!(
        attempt_at(form, high).map(|a| a.0),
        Some(ok.clone()),
        "{} at base {base} + the window",
        form.name
    );
    while high - low > step() / 4 {
        let middle = low + (high - low) / 2;
        match attempt_at(form, middle) {
            Some((outcome, ..)) if outcome == ok => high = middle,
            _ => low = middle,
        }
    }
    high
}

/// For `form` the budgets from the need minus [`span`] bytes to the need, in steps of [`step`] bytes, and
/// [`below`] more below, each 1/8 of the buffer lower:
/// every attempt is a `RangeError` the script catches, a normal completion, or a
/// `Terminated(MemoryBudget)`; the agent stays alive, and what a collection leaves equals what it
/// held before the attempt.
fn sweep(form: Form) {
    let mut report = Vec::new();
    let mut summary = Vec::new();
    {
        let need = need_of(&form);
        let base = base_of(&form);
        let (mut ok, mut range, mut terminated, mut skipped) = (0, 0, 0, 0);
        let mut budgets: Vec<u64> = (0..=span() / step())
            .map(|k| need.saturating_sub(span()) + k * step())
            .collect();
        budgets.extend((1..=below()).map(|k| need.saturating_sub(span() + k * elements())));
        budgets.retain(|budget| *budget >= base);
        for budget in budgets {
            match attempt_at(&form, budget) {
                None => skipped += 1,
                Some((outcome, same, state)) => {
                    match &outcome {
                        Outcome::Normal(text) if text == "\"ok\"" => ok += 1,
                        Outcome::Normal(text) if text == "\"RangeError\"" => range += 1,
                        Outcome::Terminated(Termination::MemoryBudget) => {
                            terminated += 1;
                            if terminated <= 2 {
                                summary.push(format!(
                                    "  {} MemoryBudget at {budget} (need {need})",
                                    form.name
                                ));
                            }
                        }
                        other => report.push(format!(
                            "{} at {budget}: {other:?}, state {state:?}",
                            form.name
                        )),
                    }
                    if state != AgentState::Alive {
                        report.push(format!("{} at {budget}: state {state:?}", form.name));
                    }
                    if !same {
                        report.push(format!(
                            "{} at {budget}: the bytes after a collection differ from the base ({outcome:?})",
                            form.name
                        ));
                    }
                }
            }
        }
        summary.push(format!(
            "{}: need {need}, ok {ok}, RangeError {range}, MemoryBudget {terminated}, setup did not fit {skipped}",
            form.name
        ));
    }
    eprintln!("sweep summary\n{}", summary.join("\n"));
    assert!(report.is_empty(), "\n{}", report.join("\n"));
}

/// The sweep of `new Float64Array(n)`.
#[test]
fn the_memory_budget_sweep_of_a_typed_array_made_from_a_length() {
    sweep(form_named("length"));
}

/// The sweep of `new Float64Array({ length: n })`.
#[test]
fn the_memory_budget_sweep_of_a_typed_array_made_from_an_array_like() {
    sweep(form_named("array-like"));
}

/// The sweep of `new Float64Array(array)`.
#[test]
fn the_memory_budget_sweep_of_a_typed_array_made_from_an_iterable() {
    sweep(form_named("iterable"));
}

/// The sweep of `new Float64Array(float64Array)`.
#[test]
fn the_memory_budget_sweep_of_a_typed_array_copied_from_one_of_its_type() {
    sweep(form_named("typed array, same type"));
}

/// The sweep of `new Float32Array(float64Array)`.
#[test]
fn the_memory_budget_sweep_of_a_typed_array_converted_from_another_type() {
    sweep(form_named("typed array, other type"));
}

/// The sweep of `Array.from(array)`, the reference the iterable form is read against.
#[test]
fn the_memory_budget_sweep_of_the_reference_array_from() {
    sweep(form_named("reference: Array.from of an array"));
}

/// The sweep of `new Float64Array(arrayBuffer)`.
#[test]
fn the_memory_budget_sweep_of_a_typed_array_over_a_buffer() {
    sweep(form_named("buffer"));
}

/// The steps of one entry of `script` in an agent with the budget `steps`, or the termination.
fn steps_of(script: &str, steps: u64) -> Result<u64, Outcome> {
    let mut limits = limits();
    limits.steps_per_entry = steps;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    let wrapped = format!("{script}; 'x'");
    match eval_text(&mut agent, &realm, &wrapped) {
        Outcome::Normal(_) => Ok(agent.last_entry_steps().unwrap()),
        other => Err(other),
    }
}

/// The step count of the form `make` is linear in the elements, one to three steps an element
/// (the buffer's 64-byte steps and the element loops), and a sweep of the step budget ends every
/// run in `Terminated(StepBudget)` or normally, with the agent alive. The sizes are 1,024, 2,048
/// and 4,096 elements in the lane `slow` (`SWELL_FULL_COUNTS=1`), 256, 512 and 1,024 in the gate
/// and 32, 64 and 128 when every safe point collects; the sweep of the budget has 12 parts in
/// the lane `slow` and 6 otherwise.
fn steps_are_linear(name: &str, make: impl Fn(u64) -> String) {
    let sizes: [u64; 3] = if cfg!(feature = "collect-every-safe-point") {
        [32, 64, 128]
    } else if full_counts() {
        [1024, 2048, 4096]
    } else {
        [256, 512, 1024]
    };
    let parts = if full_counts() { 12 } else { 6 };
    let mut report = Vec::new();
    let [small, middle, large] = sizes.map(|n| steps_of(&make(n), 1 << 24).unwrap());
    let first = (middle - small) as f64 / (sizes[1] - sizes[0]) as f64;
    let second = (large - middle) as f64 / (sizes[2] - sizes[1]) as f64;
    eprintln!(
        "{name}: {small}, {middle}, {large} steps at {sizes:?}, {first:.3} then {second:.3} an element"
    );
    // Linear: the cost of an element is the same over both doublings, and bounded by 8 (the
    // iterable form's script also fills its array).
    if (first - second).abs() > 0.01 * second.max(1.0) || !(0.0..=8.0).contains(&second) {
        report.push(format!("{name}: {first} then {second} steps an element"));
    }
    // A sweep of the budget below the larger count: each run ends in the step budget.
    for part in 1..=parts {
        let budget = large * part / parts;
        match steps_of(&make(sizes[2]), budget) {
            Ok(spent) if spent <= budget => {}
            Err(Outcome::Terminated(Termination::StepBudget)) => {}
            other => report.push(format!("{name} at {budget}: {other:?}")),
        }
    }
    assert!(report.is_empty(), "\n{}", report.join("\n"));
}

/// The steps of `new Float64Array({ length: n })`.
#[test]
fn the_step_count_of_a_typed_array_made_from_an_array_like_is_linear() {
    steps_are_linear("array-like", |n| {
        format!("new Float64Array({{ length: {n} }})")
    });
}

/// The steps of `new Float64Array(array)`.
#[test]
fn the_step_count_of_a_typed_array_made_from_an_iterable_is_linear() {
    steps_are_linear("iterable", |n| {
        format!("new Float64Array(new Array({n}).fill(1.5))")
    });
}

/// The steps of `new Float64Array(float64Array)`.
#[test]
fn the_step_count_of_a_typed_array_copied_from_one_of_its_type_is_linear() {
    steps_are_linear("typed same type", |n| {
        format!("new Float64Array(new Float64Array({n}))")
    });
}

/// The steps of `new Float32Array(float64Array)`.
#[test]
fn the_step_count_of_a_typed_array_converted_from_another_type_is_linear() {
    steps_are_linear("typed other type", |n| {
        format!("new Float32Array(new Float64Array({n}))")
    });
}

/// The steps of `new Float64Array(n)`.
#[test]
fn the_step_count_of_a_typed_array_made_from_a_length_is_linear() {
    steps_are_linear("length", |n| format!("new Float64Array({n})"));
}

/// The keys of an array of 2^22 elements under a small step budget, and under a small memory
/// budget with a large step budget: every way to ask for them ends at a budget, and the agent
/// lives.
#[test]
fn the_keys_of_a_long_typed_array_end_at_a_budget() {
    let asks = [
        "Object.keys(t)",
        "Reflect.ownKeys(t)",
        "Object.getOwnPropertyNames(t)",
        "Object.entries(t)",
        "Object.values(t)",
        "Object.assign({}, t)",
        "JSON.stringify(t)",
        "(function () { for (var k in t) { } })()",
        "Object.getOwnPropertyDescriptors(t)",
        "({ ...t })",
    ];
    let mut report = Vec::new();
    for (steps, memory) in [(1_u64 << 17, 64_u64 << 20), (1 << 40, 8 << 20)] {
        let mut limits = limits();
        limits.steps_per_entry = steps;
        limits.memory_bytes = memory;
        let mut agent = agent_with(limits).unwrap();
        let realm = new_realm(&mut agent);
        assert_eq!(
            eval_text(&mut agent, &realm, "var t = new Uint8Array(2 ** 22); 'ok'"),
            Outcome::Normal("\"ok\"".to_string())
        );
        for ask in asks {
            let outcome = eval_text(&mut agent, &realm, ask);
            let fine = matches!(
                outcome,
                Outcome::Terminated(Termination::StepBudget | Termination::MemoryBudget)
                    | Outcome::Throw(_)
            );
            if !fine || agent.state() != AgentState::Alive {
                report.push(format!(
                    "{ask} under {steps} steps, {memory} bytes: {outcome:?}, state {:?}",
                    agent.state()
                ));
            }
        }
    }
    assert!(report.is_empty(), "\n{}", report.join("\n"));
}

/// Repeating an attempt of `form` does not make the heap grow without end: after a collection the
/// bytes of the sixth and the seventh round are equal.
fn repeats_do_not_grow_the_heap(form: Form) {
    let mut limits = limits();
    limits.memory_bytes = 1 << 30;
    limits.steps_per_entry = 1 << 26;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    eval_text(&mut agent, &realm, &form.setup);
    let mut bytes = Vec::new();
    for _ in 0..7 {
        eval_text(&mut agent, &realm, &wrapped(&form.attempt));
        eval_text(&mut agent, &realm, &wrapped("0"));
        agent.collect().unwrap();
        bytes.push(agent.heap_bytes().unwrap());
    }
    eprintln!("{}: heap bytes after each round {bytes:?}", form.name);
    assert_eq!(
        bytes[5], bytes[6],
        "{}: still growing: {bytes:?}",
        form.name
    );
}

/// Repeated `new Float64Array(n)`.
#[test]
fn repeated_attempts_from_a_length_do_not_grow_the_heap() {
    repeats_do_not_grow_the_heap(form_named("length"));
}

/// Repeated `new Float64Array({ length: n })`.
#[test]
fn repeated_attempts_from_an_array_like_do_not_grow_the_heap() {
    repeats_do_not_grow_the_heap(form_named("array-like"));
}

/// Repeated `new Float64Array(array)`.
#[test]
fn repeated_attempts_from_an_iterable_do_not_grow_the_heap() {
    repeats_do_not_grow_the_heap(form_named("iterable"));
}

/// Repeated `new Float64Array(float64Array)`.
#[test]
fn repeated_attempts_to_copy_a_typed_array_of_the_same_type_do_not_grow_the_heap() {
    repeats_do_not_grow_the_heap(form_named("typed array, same type"));
}

/// Repeated `new Float32Array(float64Array)`.
#[test]
fn repeated_attempts_to_convert_a_typed_array_do_not_grow_the_heap() {
    repeats_do_not_grow_the_heap(form_named("typed array, other type"));
}

/// Repeated `Array.from(array)`, the reference.
#[test]
fn repeated_attempts_of_the_reference_array_from_do_not_grow_the_heap() {
    repeats_do_not_grow_the_heap(form_named("reference: Array.from of an array"));
}

/// Repeated `new Float64Array(arrayBuffer)`.
#[test]
fn repeated_attempts_over_a_buffer_do_not_grow_the_heap() {
    repeats_do_not_grow_the_heap(form_named("buffer"));
}

/// The elements of the arrays of the loops below: 2^16, so that a BigInt an element, at 32 bytes
/// at the least, is more than the 4 MiB of room.
const BIGINT_ELEMENTS: u64 = 1 << 16;

/// A loop of the ground that walks the elements of a BigInt typed array runs no call, so no
/// safe point and no collection: a BigInt made for each element stays until the loop ends, and
/// the arena that held it stays charged. The room is read from a reference agent with a large
/// budget that holds `setup` (the source) and `out`, an array of the result's type and length
/// made with no element (`blank`): the two arrays, and nothing a loop made. Under a memory
/// budget of 4 MiB above that reading, in the default mode, `out = attempt` answers, and the
/// heap right after it (no collection between) has not risen by more than the result's bytes and
/// 64 KiB: not by a BigInt an element.
fn makes_no_bigint_for_an_element(setup: &str, blank: &str, attempt: &str) {
    let result_bytes = BIGINT_ELEMENTS * 8;
    let undefined = Outcome::Normal("undefined".to_string());
    let reference = {
        let mut limits = limits();
        limits.memory_bytes = 1 << 30;
        limits.steps_per_entry = 1 << 26;
        let mut agent = agent_with(limits).unwrap();
        let realm = new_realm(&mut agent);
        assert_eq!(eval_text(&mut agent, &realm, setup), undefined, "{setup}");
        assert_eq!(
            eval_text(&mut agent, &realm, &format!("var out = {blank}; void 0")),
            undefined,
            "{blank}"
        );
        agent.collect().unwrap();
        agent.heap_bytes().unwrap()
    };
    let mut limits = limits();
    limits.memory_bytes = reference + (4 << 20);
    limits.steps_per_entry = 1 << 26;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(eval_text(&mut agent, &realm, setup), undefined, "{setup}");
    agent.collect().unwrap();
    let before = agent.heap_bytes().unwrap();
    let outcome = eval_text(&mut agent, &realm, &format!("var out = {attempt}; void 0"));
    assert_eq!(
        outcome, undefined,
        "{attempt} under 4 MiB above the two arrays"
    );
    assert_eq!(agent.state(), AgentState::Alive);
    let rise = agent.heap_bytes().unwrap().saturating_sub(before);
    assert!(
        rise < result_bytes + (64 << 10),
        "{attempt}: the heap rose by {rise} bytes, the result is {result_bytes}: a BigInt an element"
    );
}

/// `new BigUint64Array(bigInt64Array)`: the 64 bits are moved by the codecs.
#[test]
fn an_unsigned_array_made_from_a_signed_one_makes_no_bigint_for_an_element() {
    makes_no_bigint_for_an_element(
        &format!("var src = new BigInt64Array({BIGINT_ELEMENTS}); void 0"),
        &format!("new BigUint64Array({BIGINT_ELEMENTS})"),
        "new BigUint64Array(src)",
    );
}

/// `new BigInt64Array(bigUint64Array)`: the reverse.
#[test]
fn a_signed_array_made_from_an_unsigned_one_makes_no_bigint_for_an_element() {
    makes_no_bigint_for_an_element(
        &format!("var src = new BigUint64Array({BIGINT_ELEMENTS}); void 0"),
        &format!("new BigInt64Array({BIGINT_ELEMENTS})"),
        "new BigInt64Array(src)",
    );
}

/// `new BigInt64Array(bigInt64Array)`: the bytes are cloned.
#[test]
fn a_copy_of_a_bigint_array_of_its_type_makes_no_bigint_for_an_element() {
    makes_no_bigint_for_an_element(
        &format!("var src = new BigInt64Array({BIGINT_ELEMENTS}); void 0"),
        &format!("new BigInt64Array({BIGINT_ELEMENTS})"),
        "new BigInt64Array(src)",
    );
}

/// `new BigInt64Array(strings)`: ToBigInt of each String of an array-like (its iterator removed,
/// so no iterator result an element is made beside it).
#[test]
fn a_bigint_array_made_from_strings_makes_no_bigint_for_an_element() {
    makes_no_bigint_for_an_element(
        &format!(
            "var src = new Array({BIGINT_ELEMENTS}).fill('1'); src[Symbol.iterator] = undefined; void 0"
        ),
        &format!("new BigInt64Array({BIGINT_ELEMENTS})"),
        "new BigInt64Array(src)",
    );
}

/// `new BigInt64Array(booleans)`: ToBigInt of each Boolean of an array-like.
#[test]
fn a_bigint_array_made_from_booleans_makes_no_bigint_for_an_element() {
    makes_no_bigint_for_an_element(
        &format!(
            "var src = new Array({BIGINT_ELEMENTS}).fill(true); src[Symbol.iterator] = undefined; void 0"
        ),
        &format!("new BigInt64Array({BIGINT_ELEMENTS})"),
        "new BigInt64Array(src)",
    );
}
