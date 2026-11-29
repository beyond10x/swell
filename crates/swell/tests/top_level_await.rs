//! Top-level `await` and the asynchronous part of module evaluation (ECMA-262 16.2.1.6.1.3,
//! `#sec-innermoduleevaluation` with [[HasTLA]], [[AsyncEvaluationOrder]],
//! [[PendingAsyncDependencies]] and [[AsyncParentModules]]; `#sec-execute-async-module`,
//! `#sec-gather-available-ancestors`, `#sec-async-module-execution-fulfilled`,
//! `#sec-async-module-execution-rejected`), with HOST-99 (`docs/design/host-interface.md`,
//! section 9) and the states decision 10 gives a termination. Written by
//! `story:top-level-await`, on the host and the helpers of `modules.rs`. Run also with the
//! feature `collect-every-safe-point`.
#![cfg(test)]

use crate::modules::{
    SWEEP_STEPS, SWEEP_STRIDE, agent, agent_with, define, define_note, evaluate, evaluate_on_steps,
    graph_modules, link, load, loaded, loader, module, parsed, promise, run, same, shown, state_of,
    status,
};
use crate::support::host::limits;
use crate::support::scripted::Scripted;
use swell::{
    Completion, Cx, HostCall, Limits, ModuleStatus, Outcome, Parsed, PromiseState, Source,
    Termination, Value,
};

/// HOST-99: a module whose body awaits reads `EvaluatingAsync` after `evaluate_module`, its
/// promise pending and its body run up to the `await`; a second `evaluate_module` answers the
/// same promise; the checkpoint that settles the awaited promise runs the rest of the body in
/// the body's own frame (`this` still undefined, the import still read through its module) and
/// leaves the module `Evaluated` with its promise fulfilled.
#[test]
fn host_99_a_module_with_top_level_await_reads_evaluating_async_then_evaluated() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[("./a.js", "export let x = 'x';")],
        "import { x } from './a.js'; note(typeof this); await 0; note(typeof this + ' ' + x);",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(status(&agent, &root), ModuleStatus::EvaluatingAsync);
    assert_eq!(promise(&mut agent, &realm, &evaluated), "Pending");
    assert_eq!(loader(&mut agent).notes, ["undefined"]);
    let again = evaluate(&mut agent, &root);
    assert!(same(&mut agent, &realm, &evaluated, &again));
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    assert_eq!(status(&agent, &root), ModuleStatus::Evaluated);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
    assert_eq!(loader(&mut agent).notes, ["undefined", "undefined x"]);
    assert!(!agent.module_terminated(&root).unwrap());
}

/// `#sec-innermoduleevaluation`, step 12, and `#sec-async-module-execution-fulfilled`: of three
/// modules, the first imports one that awaits twice and one without `await`; the body of the
/// one without runs during `evaluate_module`, the first module's only after the checkpoint
/// ended the awaiting one. A script replaced `Promise.prototype.then` before: neither the
/// `await`s nor the reactions of ExecuteAsyncModule look it up (PerformPromiseThen of the
/// draft, with no capability).
#[test]
fn a_graph_waits_for_its_async_dependency_before_its_body() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    run(
        &mut agent,
        &realm,
        "Promise.prototype.then = function () { note('then'); };",
    );
    let root = loaded(
        &mut agent,
        &realm,
        &[
            (
                "./a.js",
                "note('a1'); await Promise.resolve(); note('a2'); await 1; note('a3');",
            ),
            ("./b.js", "note('b');"),
        ],
        "import './a.js'; import './b.js'; note('root');",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(loader(&mut agent).notes, ["a1", "b"]);
    let read = |agent: &mut swell::Agent<Scripted>, name: &str| {
        let module = parsed(agent, name);
        state_of(agent, &realm, module).0
    };
    assert_eq!(read(&mut agent, "./a.js"), ModuleStatus::EvaluatingAsync);
    assert_eq!(read(&mut agent, "./b.js"), ModuleStatus::Evaluated);
    assert_eq!(status(&agent, &root), ModuleStatus::EvaluatingAsync);
    assert_eq!(promise(&mut agent, &realm, &evaluated), "Pending");
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    assert_eq!(loader(&mut agent).notes, ["a1", "b", "a2", "a3", "root"]);
    assert_eq!(read(&mut agent, "./a.js"), ModuleStatus::Evaluated);
    assert_eq!(status(&agent, &root), ModuleStatus::Evaluated);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
}

/// The steps of the checkpoint that rejects the graph of `chain` modules above an awaiting
/// module whose body throws after its `await`: the graph loaded, linked and evaluated, then
/// the checkpoint, whose steps are answered with the agent.
fn rejected_chain(chain: usize) -> (swell::Agent<Scripted>, u64) {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let mut sources = vec![(
        "./a.js".to_string(),
        "note('a'); await 0; throw new TypeError('a');".to_string(),
    )];
    for i in 1..chain {
        let below = if i == 1 {
            "./a.js".to_string()
        } else {
            format!("./m{}.js", i - 1)
        };
        sources.push((
            format!("./m{i}.js"),
            format!("import '{below}'; note('m{i}');"),
        ));
    }
    let top = if chain == 1 {
        "./a.js".to_string()
    } else {
        format!("./m{}.js", chain - 1)
    };
    let table: Vec<(&str, &str)> = sources
        .iter()
        .map(|(name, source)| (name.as_str(), source.as_str()))
        .collect();
    let root = loaded(
        &mut agent,
        &realm,
        &table,
        &format!("import '{top}'; note('root');"),
    );
    link(&mut agent, &root);
    let _evaluated = evaluate(&mut agent, &root);
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    let steps = agent.last_entry_steps().unwrap();
    (agent, steps)
}

/// `#sec-async-module-execution-rejected`: an awaiting module whose body throws after its
/// `await` rejects, in the checkpoint, the promise of the graph with the thrown object; it and
/// every module that waits for it read `Evaluated` with that object as their
/// `module_evaluation_error`, and no body above it ever runs. The walk over the waiting
/// modules spends one step for each it visits: one more module in the chain, one more step.
#[test]
fn a_rejected_await_rejects_the_graph_and_every_ancestor() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[
            ("./a.js", "note('a'); await 0; throw new TypeError('a');"),
            ("./b.js", "import './a.js'; note('b');"),
        ],
        "import './b.js'; note('root');",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(promise(&mut agent, &realm, &evaluated), "Pending");
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Rejected(TypeError)"
    );
    let PromiseState::Rejected(reason) = agent.promise_state(&evaluated).unwrap() else {
        panic!("not rejected");
    };
    let error = agent.module_evaluation_error(&root).unwrap().unwrap();
    assert!(same(&mut agent, &realm, &reason, &error));
    assert_eq!(status(&agent, &root), ModuleStatus::Evaluated);
    for name in ["./a.js", "./b.js"] {
        let module = parsed(&mut agent, name);
        let (found, error) = agent
            .with_cx(&realm, |cx| {
                (
                    cx.module_status(module).unwrap(),
                    cx.module_evaluation_error(module).unwrap().unwrap(),
                )
            })
            .unwrap();
        assert_eq!(found, ModuleStatus::Evaluated, "{name}");
        assert!(same(&mut agent, &realm, &reason, &error), "{name}");
    }
    assert_eq!(loader(&mut agent).notes, ["a"]);
    let (_, one) = rejected_chain(1);
    let (mut longer, two) = rejected_chain(2);
    assert_eq!(two, one + 1, "the steps of the rejecting checkpoint");
    assert_eq!(loader(&mut longer).notes, ["a"]);
}

/// `#sec-async-module-execution-fulfilled`, steps 9 to 12: two modules that wait for one
/// awaiting module, each imported by the first module, run in the order their
/// [[AsyncEvaluationOrder]] was given, before the first module, which waits for both.
#[test]
fn two_async_siblings_run_in_async_evaluation_order() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[
            ("./x.js", "await 0; note('x');"),
            ("./a.js", "import './x.js'; note('a');"),
            ("./b.js", "import './x.js'; note('b');"),
        ],
        "import './a.js'; import './b.js'; note('root');",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert!(loader(&mut agent).notes.is_empty());
    for name in ["./x.js", "./a.js", "./b.js"] {
        let module = parsed(&mut agent, name);
        assert_eq!(
            state_of(&mut agent, &realm, module),
            (ModuleStatus::EvaluatingAsync, false),
            "{name}"
        );
    }
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    assert_eq!(loader(&mut agent).notes, ["x", "a", "b", "root"]);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
}

/// `#sec-moduleevaluation`, steps 3 and 4, and `#sec-innermoduleevaluation`, step 11.d.v: a
/// cycle of the first module and `./d.js`, which awaits nothing and ran during the evaluation,
/// and below the first module an awaiting `./b.js` whose body throws. After the checkpoint
/// rejected the cycle's root, `./d.js` holds no error of its own and `module_evaluation_error`
/// answers its cycle root's; `evaluate_module` of `./d.js` and of the first module answer the
/// same rejected promise; an importer of `./d.js` loaded and linked afterwards is rejected with
/// the same object at its own evaluation and keeps it as its own error.
#[test]
fn an_evaluation_after_a_rejection_answers_the_same_error() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[
            ("./d.js", "import './root.js'; note('d');"),
            ("./b.js", "await 0; throw new RangeError('b');"),
        ],
        "import './d.js'; import './b.js'; note('root');",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(loader(&mut agent).notes, ["d"]);
    let d = parsed(&mut agent, "./d.js");
    assert_eq!(
        state_of(&mut agent, &realm, d),
        (ModuleStatus::Evaluated, false)
    );
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    let PromiseState::Rejected(reason) = agent.promise_state(&evaluated).unwrap() else {
        panic!("not rejected");
    };
    assert_eq!(shown(&mut agent, &realm, &reason), "RangeError");
    let error = agent
        .with_cx(&realm, |cx| cx.module_evaluation_error(d).unwrap())
        .unwrap()
        .expect("the cycle root's error");
    assert!(same(&mut agent, &realm, &reason, &error));
    let of_d = agent
        .with_cx(&realm, |cx| match cx.evaluate_module(d) {
            Ok(Ok(value)) => cx.root(value).unwrap(),
            other => panic!("{other:?}"),
        })
        .unwrap();
    assert!(same(&mut agent, &realm, &evaluated, &of_d));
    let again = evaluate(&mut agent, &root);
    assert!(same(&mut agent, &realm, &evaluated, &again));
    let importer = module(&mut agent, &realm, "import './d.js'; note('importer');");
    let graph = load(&mut agent, &importer, None);
    assert_eq!(promise(&mut agent, &realm, &graph), "Fulfilled(Undefined)");
    link(&mut agent, &importer);
    let rejected = evaluate(&mut agent, &importer);
    let PromiseState::Rejected(second) = agent.promise_state(&rejected).unwrap() else {
        panic!("the importer's promise is not rejected");
    };
    assert!(same(&mut agent, &realm, &reason, &second));
    assert_eq!(status(&agent, &importer), ModuleStatus::Evaluated);
    let own = agent.module_evaluation_error(&importer).unwrap().unwrap();
    assert!(same(&mut agent, &realm, &reason, &own));
    assert_eq!(loader(&mut agent).notes, ["d"]);
}

/// The states one module of the graph of the sweep below may read after an evaluation a
/// termination ended (decision 10): those of a graph without `await`, and `EvaluatingAsync`
/// for the awaiting module whose component was done before the termination.
fn allowed(state: (ModuleStatus, bool), checkpointed: bool) -> bool {
    matches!(
        state,
        (ModuleStatus::Linked, false)
            | (ModuleStatus::Evaluating, true)
            | (ModuleStatus::Evaluated, false)
    ) || (!checkpointed && state == (ModuleStatus::EvaluatingAsync, false))
}

/// Decision 10 (`docs/design/host-interface.md`, "Module evaluation"): a module whose body
/// spins after its `await` reads `EvaluatingAsync` after `evaluate_module`; the checkpoint that
/// resumes it ends in `Terminated(StepBudget)` and leaves it, and the first module that waits
/// for it, `EvaluatingAsync`, neither marked, the promise pending; a later checkpoint answers
/// `Normal` with nothing run and changes nothing, and `evaluate_module` answers the same
/// pending promise. And `evaluate_module` of a graph of an awaiting module and one without,
/// ended by the step budget at every `SWEEP_STRIDE`-th count of steps left (`ev(left)` of
/// `modules.rs`), leaves each module in a state of a graph without `await` or, for the awaiting
/// module done before the termination, `EvaluatingAsync`, which some count reaches; the
/// checkpoint after it ends normally and leaves no module `EvaluatingAsync`.
#[test]
fn a_termination_inside_an_awaited_body_leaves_the_module_evaluating_async() {
    let (mut agent, realm) = agent_with(Limits {
        steps_per_entry: 1_000,
        ..limits()
    });
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[("./a.js", "note('a'); await 0; note('spin'); for (;;) {}")],
        "import './a.js'; note('root');",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    let a = parsed(&mut agent, "./a.js");
    let both = |agent: &mut swell::Agent<Scripted>| {
        [
            state_of(agent, &realm, a),
            (
                status(agent, &root),
                agent.module_terminated(&root).unwrap(),
            ),
        ]
    };
    let waiting = [(ModuleStatus::EvaluatingAsync, false); 2];
    assert_eq!(both(&mut agent), waiting);
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(
        matches!(checkpoint, Outcome::Terminated(Termination::StepBudget)),
        "{checkpoint:?}"
    );
    assert_eq!(both(&mut agent), waiting);
    assert_eq!(promise(&mut agent, &realm, &evaluated), "Pending");
    let later = agent.perform_microtask_checkpoint().unwrap();
    let Outcome::Normal(report) = later else {
        panic!("{later:?}");
    };
    assert_eq!((report.promise_jobs, report.host_microtasks), (0, 0));
    assert_eq!(both(&mut agent), waiting);
    assert_eq!(promise(&mut agent, &realm, &evaluated), "Pending");
    let again = evaluate(&mut agent, &root);
    assert!(same(&mut agent, &realm, &evaluated, &again));
    assert_eq!(loader(&mut agent).notes, ["a", "spin"]);

    let (mut terminated, mut waiting_seen) = (0, 0);
    for left in (0..400u64).step_by(SWEEP_STRIDE as usize) {
        let context = format!("{left} steps left");
        let (mut agent, realm) = agent_with(Limits {
            steps_per_entry: SWEEP_STEPS,
            ..limits()
        });
        define_note(&mut agent, &realm);
        define(&mut agent, &realm, "ev", evaluate_on_steps);
        let root = loaded(
            &mut agent,
            &realm,
            &[
                ("./a.js", "note('a1'); await 0; note('a2');"),
                (
                    "./c.js",
                    "let s = 0; for (let i = 0; i < 3; i++) s += i; note('c');",
                ),
            ],
            "import './a.js'; import './c.js'; note('root');",
        );
        link(&mut agent, &root);
        let script = match agent
            .parse_script(&realm, Source::Utf8(&format!("ev({left});")), None)
            .unwrap()
        {
            Parsed::Parsed(script) => script,
            other => panic!("{other:?}"),
        };
        let ended = agent.evaluate_script(&script).unwrap();
        if loader(&mut agent).notes.last().map(String::as_str) == Some("ev ok") {
            assert_eq!(loader(&mut agent).notes, ["a1", "c", "ev ok"], "{context}");
            assert!(terminated > 2, "{terminated} counts ended the evaluation");
            assert!(waiting_seen > 0, "no count ended it with a module waiting");
            return;
        }
        assert!(
            matches!(ended, Outcome::Terminated(Termination::StepBudget)),
            "{context}: {ended:?}"
        );
        terminated += 1;
        let modules = graph_modules(&mut agent, &realm, &root);
        for (name, module) in &modules {
            let state = state_of(&mut agent, &realm, *module);
            assert!(allowed(state, false), "{context}: {name} reads {state:?}");
            if state.0 == ModuleStatus::EvaluatingAsync {
                waiting_seen += 1;
            }
        }
        let checkpoint = agent.perform_microtask_checkpoint().unwrap();
        assert!(
            matches!(checkpoint, Outcome::Normal(_)),
            "{context}: {checkpoint:?}"
        );
        for (name, module) in &modules {
            let state = state_of(&mut agent, &realm, *module);
            assert!(
                allowed(state, true),
                "{context}: {name} reads {state:?} after a checkpoint"
            );
        }
    }
    panic!("no count evaluated the graph");
}

/// The host function `burn(n)`: it spends `n` steps of the running entry.
fn burn(cx: &mut Cx<'_, Scripted>, call: HostCall<'_>) -> Completion<Value> {
    let steps = match call.args.first().copied() {
        Some(Value::Number(n)) => n as u64,
        _ => 0,
    };
    cx.charge_steps(steps)?;
    Ok(Value::Undefined)
}

/// The number of parents of the awaiting module of the graph below.
const PARENTS: usize = 200;

/// The comparisons the sort of an ascending list of `length` modules makes
/// (`module/async_eval.rs`, "Steps"): a merge sort of runs of 1, 2, 4, ..., in which each merge
/// of two runs whose left one is all smaller compares each module of the left run once.
fn sorted_comparisons(length: usize) -> u64 {
    let mut compared = 0u64;
    let mut width = 1;
    while width < length {
        let mut start = 0;
        while start + width < length {
            compared += width as u64;
            start += 2 * width;
        }
        width *= 2;
    }
    compared
}

/// An agent with `steps_per_entry` `steps` that loaded, linked and evaluated the graph of
/// `parents` modules that each import the awaiting `./x.js`, all imported by the first module;
/// `./x.js` calls `burn(k)` after its `await`.
fn many_parents(
    parents: usize,
    steps: u64,
) -> (
    swell::Agent<Scripted>,
    swell::Realm,
    swell::Module,
    swell::Root,
) {
    let (mut agent, realm) = agent_with(Limits {
        steps_per_entry: steps,
        ..limits()
    });
    define_note(&mut agent, &realm);
    define(&mut agent, &realm, "burn", burn);
    run(&mut agent, &realm, "globalThis.k = 0;");
    let mut sources = vec![("./x.js".to_string(), "await 0; burn(k);".to_string())];
    let mut first = String::new();
    for i in 0..parents {
        sources.push((format!("./p{i}.js"), "import './x.js';".to_string()));
        first.push_str(&format!("import './p{i}.js'; "));
    }
    let table: Vec<(&str, &str)> = sources
        .iter()
        .map(|(name, source)| (name.as_str(), source.as_str()))
        .collect();
    let root = loaded(&mut agent, &realm, &table, &first);
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    (agent, realm, root, evaluated)
}

/// `#sec-gather-available-ancestors` and the sort of `#sec-async-module-execution-fulfilled`
/// (`module/async_eval.rs`, "Steps"): with 200 modules waiting for one awaiting module, the
/// checkpoint that ends it spends one step for each module the gathering visits (each of the
/// 200, and the first module once from each), one for each comparison of the sort, and the
/// steps of each body; so it spends that much more than with one waiting module. With the
/// steps of the entry spent up to the middle of the gathering (`burn(k)` in the awaiting
/// module), the checkpoint ends in `Terminated(StepBudget)` there: the awaiting module reads
/// `Evaluated`, every waiting one `EvaluatingAsync`, no body of them ran and the promise is
/// pending; a later checkpoint runs nothing and changes nothing.
#[test]
fn gather_available_ancestors_of_many_parents_ends_in_step_budget() {
    const ROOMY: u64 = 1_000_000;
    let mut full = Vec::new();
    for parents in [1, PARENTS] {
        let (mut agent, realm, root, evaluated) = many_parents(parents, ROOMY);
        let checkpoint = agent.perform_microtask_checkpoint().unwrap();
        assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
        assert_eq!(status(&agent, &root), ModuleStatus::Evaluated);
        assert_eq!(
            promise(&mut agent, &realm, &evaluated),
            "Fulfilled(Undefined)"
        );
        full.push(agent.last_entry_steps().unwrap());
    }
    let more = (PARENTS - 1) as u64;
    let gathered = 2 * more;
    let compared = sorted_comparisons(PARENTS + 1) - sorted_comparisons(2);
    let bodies = 3 * more;
    assert_eq!(full[1] - full[0], gathered + compared + bodies, "{full:?}");

    let tail = 2 * PARENTS as u64 + sorted_comparisons(PARENTS + 1) + 3 * (PARENTS as u64 + 1);
    let before = full[1] - tail;
    let budget = 100_000;
    let (mut agent, realm, root, evaluated) = many_parents(PARENTS, budget);
    let k = budget - before - PARENTS as u64;
    run(&mut agent, &realm, &format!("globalThis.k = {k};"));
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(
        matches!(checkpoint, Outcome::Terminated(Termination::StepBudget)),
        "{checkpoint:?}"
    );
    let x = parsed(&mut agent, "./x.js");
    assert_eq!(
        state_of(&mut agent, &realm, x),
        (ModuleStatus::Evaluated, false)
    );
    let modules = graph_modules(&mut agent, &realm, &root);
    let waiting = |agent: &mut swell::Agent<Scripted>| {
        modules
            .iter()
            .filter(|(name, _)| name != "./x.js")
            .all(|(_, module)| {
                state_of(agent, &realm, *module) == (ModuleStatus::EvaluatingAsync, false)
            })
    };
    assert!(waiting(&mut agent));
    assert_eq!(promise(&mut agent, &realm, &evaluated), "Pending");
    let later = agent.perform_microtask_checkpoint().unwrap();
    let Outcome::Normal(report) = later else {
        panic!("{later:?}");
    };
    assert_eq!((report.promise_jobs, report.host_microtasks), (0, 0));
    assert!(waiting(&mut agent));
    assert_eq!(promise(&mut agent, &realm, &evaluated), "Pending");
    assert!(loader(&mut agent).notes.is_empty());
    let again = evaluate(&mut agent, &root);
    assert!(same(&mut agent, &realm, &evaluated, &again));
}
