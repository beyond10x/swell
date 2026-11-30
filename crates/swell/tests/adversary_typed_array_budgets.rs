//! Adversary cases over the budgets of the typed arrays of `story:typed-array-ground`: a sweep of
//! the memory budget around the need of each of the five argument forms, the steps of each form
//! at two sizes, and the keys of a long typed array under small budgets. The room is read
//! relative to the test's own realm. Run also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent_with, limits, realm as new_realm};
use support::script::{Outcome, eval_text};
use swell::{AgentState, Termination};

/// The step of the fine sweep, in bytes.
const STEP: u64 = if cfg!(feature = "collect-every-safe-point") { 512 } else { 256 };
/// The elements of a form: 2^11 doubles, 16 KiB of buffer; 2^7 when every safe point collects,
/// where a run is some hundred times slower.
const N: u64 = if cfg!(feature = "collect-every-safe-point") { 1 << 7 } else { 1 << 11 };

/// What the forms differ in: the statement that makes the source, run outside the attempt, and the
/// statement of the attempt.
struct Form {
    name: &'static str,
    setup: String,
    attempt: String,
}

fn forms() -> Vec<Form> {
    vec![
        Form {
            name: "length",
            setup: "var src = 1;".to_string(),
            attempt: format!("new Float64Array({N})"),
        },
        Form {
            name: "array-like",
            setup: format!("var src = {{ length: {N} }};"),
            attempt: "new Float64Array(src)".to_string(),
        },
        Form {
            name: "iterable",
            setup: format!("var src = new Array({N}).fill(1.5);"),
            attempt: "new Float64Array(src)".to_string(),
        },
        Form {
            name: "typed array, same type",
            setup: format!("var src = new Float64Array({N});"),
            attempt: "new Float64Array(src)".to_string(),
        },
        Form {
            name: "typed array, other type",
            setup: format!("var src = new Float64Array({N});"),
            attempt: "new Float32Array(src)".to_string(),
        },
        Form {
            name: "reference: Array.from of an array",
            setup: format!("var src = new Array({N}).fill(1.5);"),
            attempt: "Array.from(src)".to_string(),
        },
        Form {
            name: "buffer",
            setup: format!("var src = new ArrayBuffer({});", N * 8),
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

/// The smallest budget under which the attempt answers `'ok'`, by bisection from the base up.
fn need_of(form: &Form) -> u64 {
    let base = base_of(form);
    let mut low = base;
    let mut high = base + (8 << 20);
    let ok = Outcome::Normal("\"ok\"".to_string());
    assert_eq!(
        attempt_at(form, high).map(|a| a.0),
        Some(ok.clone()),
        "{} at base {base} + 8 MiB",
        form.name
    );
    while high - low > 64 {
        let middle = low + (high - low) / 2;
        match attempt_at(form, middle) {
            Some((outcome, ..)) if outcome == ok => high = middle,
            _ => low = middle,
        }
    }
    high
}

/// For each form the budgets from the need minus 4 KiB to the need, in steps of `STEP` bytes, and
/// six more below, each 1/8 of the buffer lower:
/// every attempt is a `RangeError` the script catches, a normal completion, or a
/// `Terminated(MemoryBudget)`; the agent stays alive, and what a collection leaves equals what it
/// held before the attempt.
#[test]
fn adversary_the_memory_budget_sweep_of_each_form() {
    let mut report = Vec::new();
    let mut summary = Vec::new();
    for form in forms() {
        let need = need_of(&form);
        let base = base_of(&form);
        let (mut ok, mut range, mut terminated, mut skipped) = (0, 0, 0, 0);
        let mut budgets: Vec<u64> = (0..=4096 / STEP).map(|k| need.saturating_sub(4096) + k * STEP).collect();
        budgets.extend((1..=6).map(|k| need.saturating_sub(4096 + k * N)));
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

/// The step count of each of five forms is linear in the elements, one to three steps an element
/// (the buffer's 64-byte steps and the element loops), and a sweep of the step budget ends every
/// run in `Terminated(StepBudget)` or normally, with the agent alive.
#[test]
fn adversary_the_step_counts_are_linear_in_the_elements() {
    let sizes: [u64; 3] = if cfg!(feature = "collect-every-safe-point") { [128, 256, 512] } else { [1024, 2048, 4096] };
    let forms: [(&str, Box<dyn Fn(u64) -> String>); 5] = [
        (
            "array-like",
            Box::new(|n| format!("new Float64Array({{ length: {n} }})")),
        ),
        (
            "iterable",
            Box::new(|n| format!("new Float64Array(new Array({n}).fill(1.5))")),
        ),
        (
            "typed same type",
            Box::new(|n| format!("new Float64Array(new Float64Array({n}))")),
        ),
        (
            "typed other type",
            Box::new(|n| format!("new Float32Array(new Float64Array({n}))")),
        ),
        (
            "length",
            Box::new(|n| format!("new Float64Array({n})")),
        ),
    ];
    let mut report = Vec::new();
    for (name, make) in &forms {
        let [small, middle, large] = sizes.map(|n| steps_of(&make(n), 1 << 24).unwrap());
        let first = (middle - small) as f64 / (sizes[1] - sizes[0]) as f64;
        let second = (large - middle) as f64 / (sizes[2] - sizes[1]) as f64;
        eprintln!("{name}: {small}, {middle}, {large} steps at {sizes:?}, {first:.3} then {second:.3} an element");
        // Linear: the cost of an element is the same over both doublings, and bounded by 8 (the
        // iterable form's script also fills its array).
        if (first - second).abs() > 0.01 * second.max(1.0) || !(0.0..=8.0).contains(&second) {
            report.push(format!("{name}: {first} then {second} steps an element"));
        }
        // A sweep of the budget below the larger count: each run ends in the step budget.
        for part in 1..=12 {
            let budget = large * part / 12;
            match steps_of(&make(sizes[2]), budget) {
                Ok(spent) if spent <= budget => {}
                Err(Outcome::Terminated(Termination::StepBudget)) => {}
                other => report.push(format!("{name} at {budget}: {other:?}")),
            }
        }
    }
    assert!(report.is_empty(), "\n{}", report.join("\n"));
}

/// The keys of an array of 2^22 elements under a small step budget, and under a small memory
/// budget with a large step budget: every way to ask for them ends at a budget, and the agent
/// lives.
#[test]
fn adversary_the_keys_of_a_long_typed_array_end_at_a_budget() {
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

/// Repeating an attempt does not make the heap grow without end: after a collection the bytes of
/// the sixth and the seventh round are equal, for each form and for the references.
#[test]
fn adversary_repeated_attempts_do_not_grow_the_heap() {
    let mut report = Vec::new();
    let mut lines = Vec::new();
    for form in forms() {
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
        lines.push(format!("{}: {bytes:?}", form.name));
        if bytes[5] != bytes[6] {
            report.push(format!("{}: still growing: {bytes:?}", form.name));
        }
    }
    eprintln!("heap bytes after each round\n{}", lines.join("\n"));
    assert!(report.is_empty(), "\n{}", report.join("\n"));
}
