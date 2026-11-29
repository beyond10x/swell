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
    SWEEP_STEPS, SWEEP_STRIDE, agent, agent_with, agent_with_hooks, define, define_note, evaluate,
    evaluate_on_steps, graph_modules, link, load, loaded, loader, module, parsed, promise, run,
    same, shown, state_of, status,
};
use crate::support::host::limits;
use crate::support::scripted::{Hooks, Scripted};
use swell::{
    Completion, Cx, HookCx, HostCall, Limits, ModuleStatus, Outcome, Parsed, PromiseState,
    RealmRef, Source, Termination, Value,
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

/// The host function `cp()`: a microtask checkpoint through its `Cx`, inside the running entry
/// (HOST-193), noted as `cp <promise jobs> <host microtasks>`.
fn host_checkpoint(cx: &mut Cx<'_, Scripted>, _call: HostCall<'_>) -> Completion<Value> {
    let report = cx.perform_microtask_checkpoint()?;
    let line = format!("cp {} {}", report.promise_jobs, report.host_microtasks);
    cx.host_mut()
        .state_mut::<crate::modules::Loader>()
        .notes
        .push(line);
    Ok(Value::Undefined)
}

/// The host function `qc()`: two host microtasks queued, noted `m1` and `m2` when they run, then
/// the checkpoint of [`host_checkpoint`].
fn queue_two_and_checkpoint(cx: &mut Cx<'_, Scripted>, call: HostCall<'_>) -> Completion<Value> {
    for name in ["m1", "m2"] {
        let queued = cx.queue_microtask(Box::new(move |cx: &mut Cx<'_, Scripted>| {
            cx.host_mut()
                .state_mut::<crate::modules::Loader>()
                .notes
                .push(name.to_string());
        }));
        assert!(queued.is_ok(), "{queued:?}");
    }
    host_checkpoint(cx, call)
}

/// HOST-225 (decision 10): a host function called by module code during `evaluate_module` that
/// makes a checkpoint gets `Normal` with both counts 0 at once and the body goes on; the two
/// microtasks it queued, and a promise job queued before it, have not run, and the checkpoint
/// after the evaluation runs the job and both microtasks, in their order, once. The refused
/// checkpoint counts no step of the outer entry: the same body with `qc()` and with `q2()` (the
/// same microtasks, no checkpoint) spends the same steps. Called from a script, with no
/// evaluation running, the same function runs its microtasks at once (HOST-193). A resumed
/// module body and a synchronous body that a settling job runs are inside a checkpoint, where
/// HOST-81 answers 0 and 0 already.
#[test]
fn host_225_a_checkpoint_inside_evaluate_module_takes_no_job() {
    let mut spent = Vec::new();
    for call in ["qc", "q2"] {
        let (mut agent, realm) = checkpoint_agent(limits());
        let root = loaded(
            &mut agent,
            &realm,
            &[],
            &format!(
                "Promise.resolve().then(() => {{ let i = 0; while (i < 50) i++; note('job'); }}); \
                 {call}(); note('body');"
            ),
        );
        link(&mut agent, &root);
        let evaluated = evaluate(&mut agent, &root);
        spent.push(agent.last_entry_steps().unwrap());
        let inside: &[&str] = if call == "qc" {
            &["cp 0 0", "body"]
        } else {
            &["body"]
        };
        assert_eq!(loader(&mut agent).notes, inside, "{call}");
        assert_eq!(
            promise(&mut agent, &realm, &evaluated),
            "Fulfilled(Undefined)"
        );
        drained_then_free(&mut agent, &realm, (1, 2), &["job", "m1", "m2"], call);
    }
    assert_eq!(
        spent[0], spent[1],
        "steps with qc() and with q2(): {spent:?}"
    );

    let (mut agent, realm) = crate::modules::agent();
    define_note(&mut agent, &realm);
    define(&mut agent, &realm, "qc", queue_two_and_checkpoint);
    let root = loaded(
        &mut agent,
        &realm,
        &[("./a.js", "await 0; qc(); note('resumed');")],
        "import './a.js'; qc(); note('settled');",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert!(loader(&mut agent).notes.is_empty());
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    assert_eq!(
        loader(&mut agent).notes,
        [
            "cp 0 0", "resumed", "m1", "m2", "cp 0 0", "settled", "m1", "m2"
        ]
    );
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
}

/// The host function `ev2(specifier)`: `cx.evaluate_module` of the module the hook parsed for
/// `specifier`, noted as `ev ok` or `ev <error>`.
fn evaluate_named(cx: &mut Cx<'_, Scripted>, call: HostCall<'_>) -> Completion<Value> {
    let name = match call.args.first().copied() {
        Some(Value::String(string)) => cx.to_rust_string_lossy(string).unwrap(),
        other => panic!("{other:?}"),
    };
    let module = cx
        .host_mut()
        .state_mut::<crate::modules::Loader>()
        .parsed
        .iter()
        .find(|(parsed, _)| *parsed == name)
        .map(|(_, module)| *module)
        .unwrap();
    let line = match cx.evaluate_module(module) {
        Ok(Ok(_)) => "ev ok".to_string(),
        Ok(Err(abrupt)) => format!("ev abrupt {abrupt:?}"),
        Err(error) => format!("ev {error:?}"),
    };
    cx.host_mut()
        .state_mut::<crate::modules::Loader>()
        .notes
        .push(line);
    Ok(Value::Undefined)
}

/// Every module of the graph of `root` with its status and mark, for a message.
fn graph_states(
    agent: &mut swell::Agent<Scripted>,
    realm: &swell::Realm,
    root: &swell::Module,
) -> Vec<(String, ModuleStatus, bool)> {
    graph_modules(agent, realm, root)
        .into_iter()
        .map(|(name, module)| {
            let (found, marked) = state_of(agent, realm, module);
            (name, found, marked)
        })
        .collect()
}

/// `cx.evaluate_module` of `module` in an entry of its own: the promise rooted, or what the
/// call answered.
fn evaluate_ref(
    agent: &mut swell::Agent<Scripted>,
    realm: &swell::Realm,
    module: swell::ModuleRef,
) -> Result<swell::Root, String> {
    agent
        .with_cx(realm, |cx| match cx.evaluate_module(module) {
            Ok(Ok(value)) => Ok(cx.root(value).unwrap()),
            other => Err(format!("{other:?}")),
        })
        .unwrap()
}

/// `cx.module_evaluation_error` of `module`, shown, or `None`.
fn error_of(
    agent: &mut swell::Agent<Scripted>,
    realm: &swell::Realm,
    module: swell::ModuleRef,
) -> Option<swell::Root> {
    agent
        .with_cx(realm, |cx| cx.module_evaluation_error(module).unwrap())
        .unwrap()
}

/// A first module `source` beside the graph loaded before, whose modules the hook parsed
/// already: parsed, loaded and linked.
fn linked_beside(
    agent: &mut swell::Agent<Scripted>,
    realm: &swell::Realm,
    source: &str,
) -> swell::Module {
    let parsed_module = module(agent, realm, source);
    let graph = load(agent, &parsed_module, None);
    assert_eq!(promise(agent, realm, &graph), "Fulfilled(Undefined)");
    link(agent, &parsed_module);
    parsed_module
}

/// A host function that makes a microtask checkpoint from the body of a module without `await`
/// takes no job (HOST-225), so the job of a sibling whose `await` settled does not run while
/// the first module, which waits for that sibling, is still `evaluating`. After the evaluation
/// and one more checkpoint the graph has settled: the first module's body run and its promise
/// fulfilled.
#[test]
fn a_checkpoint_inside_a_sibling_body_still_settles_the_graph() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    define(&mut agent, &realm, "cp", host_checkpoint);
    let root = loaded(
        &mut agent,
        &realm,
        &[
            ("./a.js", "note('a1'); await 0; note('a2');"),
            ("./b.js", "cp(); note('b');"),
        ],
        "import './a.js'; import './b.js'; note('root');",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    let after = (
        graph_states(&mut agent, &realm, &root),
        promise(&mut agent, &realm, &evaluated),
    );
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    let later = (
        graph_states(&mut agent, &realm, &root),
        promise(&mut agent, &realm, &evaluated),
    );
    let notes = loader(&mut agent).notes.clone();
    assert_eq!(
        (later.1.as_str(), notes.as_slice()),
        (
            "Fulfilled(Undefined)",
            ["a1", "cp 0 0", "b", "a2", "root"]
                .map(String::from)
                .as_slice()
        ),
        "after the evaluation {after:?}; after one more checkpoint {later:?}"
    );
}

/// As above, with the awaiting module in a cycle with the first module: its settling job would
/// meet it still `evaluating` on the stack, and the checkpoint inside the body takes no job
/// (HOST-225). It reads `Evaluated` once the graph settled (HOST-99), and the first module's
/// body runs.
#[test]
fn a_checkpoint_inside_a_cycle_keeps_the_awaiting_module_settling() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    define(&mut agent, &realm, "cp", host_checkpoint);
    let root = loaded(
        &mut agent,
        &realm,
        &[
            (
                "./a.js",
                "import './root.js'; note('a1'); await 0; note('a2');",
            ),
            ("./b.js", "cp(); note('b');"),
        ],
        "import './a.js'; import './b.js'; note('root');",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    let after = (
        graph_states(&mut agent, &realm, &root),
        promise(&mut agent, &realm, &evaluated),
    );
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    let later = (
        graph_states(&mut agent, &realm, &root),
        promise(&mut agent, &realm, &evaluated),
    );
    let notes = loader(&mut agent).notes.clone();
    let a = parsed(&mut agent, "./a.js");
    assert_eq!(
        (
            state_of(&mut agent, &realm, a).0,
            later.1.as_str(),
            notes.as_slice()
        ),
        (
            ModuleStatus::Evaluated,
            "Fulfilled(Undefined)",
            ["a1", "cp 0 0", "b", "a2", "root"]
                .map(String::from)
                .as_slice()
        ),
        "after the evaluation {after:?}; after one more checkpoint {later:?}"
    );
}

/// [[HasTLA]] is "the body Contains `await`", reached or not: a module whose `await` is never
/// reached is asynchronous all the same, and its importer's body runs in the checkpoint, not
/// during `evaluate_module`.
#[test]
fn an_await_never_reached_still_makes_the_module_asynchronous() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[("./a.js", "if (false) await 0; note('a');")],
        "import './a.js'; note('root');",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(loader(&mut agent).notes, ["a"]);
    let a = parsed(&mut agent, "./a.js");
    assert_eq!(
        state_of(&mut agent, &realm, a),
        (ModuleStatus::EvaluatingAsync, false)
    );
    assert_eq!(status(&agent, &root), ModuleStatus::EvaluatingAsync);
    assert_eq!(promise(&mut agent, &realm, &evaluated), "Pending");
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    assert_eq!(loader(&mut agent).notes, ["a", "root"]);
    assert_eq!(
        state_of(&mut agent, &realm, a),
        (ModuleStatus::Evaluated, false)
    );
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
}

/// Three `evaluate_module` calls before any checkpoint over one awaiting module `./a.js`: the
/// first module imports it, `r2` imports `./p2.js` which imports it, `q` imports the first
/// module. GatherAvailableAncestors lists the first module, `q`, `./p2.js`, `r2` (its order of
/// visits); sorted by [[AsyncEvaluationOrder]] they run as the first module, `./p2.js`, `r2`,
/// `q`. `evaluate_module` of `./a.js` itself, `evaluating-async`, answers one pending promise
/// on each call, fulfilled by the job that settles it.
#[test]
fn roots_that_share_an_awaiting_module_run_in_async_evaluation_order() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[
            ("./a.js", "await 0; note('a');"),
            ("./p2.js", "import './a.js'; note('p2');"),
        ],
        "import './a.js'; note('p1');",
    );
    link(&mut agent, &root);
    let first = evaluate(&mut agent, &root);
    let r2 = linked_beside(&mut agent, &realm, "import './p2.js'; note('r2');");
    let second = evaluate(&mut agent, &r2);
    let q = linked_beside(&mut agent, &realm, "import './root.js'; note('q');");
    let third = evaluate(&mut agent, &q);
    let a = parsed(&mut agent, "./a.js");
    let of_a = evaluate_ref(&mut agent, &realm, a).unwrap();
    let again = evaluate_ref(&mut agent, &realm, a).unwrap();
    assert!(same(&mut agent, &realm, &of_a, &again));
    assert!(loader(&mut agent).notes.is_empty());
    for (name, kept) in [("p1", &first), ("r2", &second), ("q", &third), ("a", &of_a)] {
        assert_eq!(promise(&mut agent, &realm, kept), "Pending", "{name}");
    }
    assert_eq!(status(&agent, &r2), ModuleStatus::EvaluatingAsync);
    assert_eq!(status(&agent, &q), ModuleStatus::EvaluatingAsync);
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    assert_eq!(loader(&mut agent).notes, ["a", "p1", "p2", "r2", "q"]);
    for (name, kept) in [("p1", &first), ("r2", &second), ("q", &third), ("a", &of_a)] {
        assert_eq!(
            promise(&mut agent, &realm, kept),
            "Fulfilled(Undefined)",
            "{name}"
        );
    }
}

/// An ancestor with two asynchronous dependencies, one fulfilled and one rejected, in both
/// orders of settlement: the ancestor's body never runs, it reads `Evaluated` with the rejected
/// value as its error, its promise is rejected with it, and the fulfilled dependency reads
/// `Evaluated` with no error.
#[test]
fn one_rejected_of_two_dependencies_rejects_in_both_orders() {
    for (a_source, b_source) in [
        (
            "await 0; throw new TypeError('a');",
            "await 0; await 0; await 0; note('b');",
        ),
        (
            "await 0; await 0; await 0; throw new TypeError('a');",
            "await 0; note('b');",
        ),
    ] {
        let (mut agent, realm) = agent();
        define_note(&mut agent, &realm);
        let root = loaded(
            &mut agent,
            &realm,
            &[("./a.js", a_source), ("./b.js", b_source)],
            "import './a.js'; import './b.js'; note('root');",
        );
        link(&mut agent, &root);
        let evaluated = evaluate(&mut agent, &root);
        let checkpoint = agent.perform_microtask_checkpoint().unwrap();
        assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
        assert_eq!(
            promise(&mut agent, &realm, &evaluated),
            "Rejected(TypeError)",
            "{a_source}"
        );
        let PromiseState::Rejected(reason) = agent.promise_state(&evaluated).unwrap() else {
            panic!("not rejected");
        };
        let error = agent.module_evaluation_error(&root).unwrap().unwrap();
        assert!(same(&mut agent, &realm, &reason, &error), "{a_source}");
        assert_eq!(status(&agent, &root), ModuleStatus::Evaluated);
        let b = parsed(&mut agent, "./b.js");
        assert_eq!(
            state_of(&mut agent, &realm, b),
            (ModuleStatus::Evaluated, false)
        );
        assert!(error_of(&mut agent, &realm, b).is_none());
        assert_eq!(loader(&mut agent).notes, ["b"], "{a_source}");
    }
}

/// AsyncModuleExecutionFulfilled, step 12.c.ii: an ancestor without `await` whose body throws in
/// the settling job rejects its own ancestors, and the rest of the list still runs: a sibling
/// waiting for the same module runs, and a second graph that waits only for that sibling
/// fulfils.
#[test]
fn a_throw_in_the_settling_job_leaves_the_rest_of_the_list_running() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[
            ("./a.js", "await 0; note('a');"),
            ("./p.js", "import './a.js'; throw new TypeError('p');"),
            ("./q.js", "import './a.js'; note('q');"),
        ],
        "import './p.js'; import './q.js'; note('root');",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    let r2 = linked_beside(&mut agent, &realm, "import './q.js'; note('r2');");
    let second = evaluate(&mut agent, &r2);
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    assert_eq!(loader(&mut agent).notes, ["a", "q", "r2"]);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Rejected(TypeError)"
    );
    assert_eq!(promise(&mut agent, &realm, &second), "Fulfilled(Undefined)");
    let PromiseState::Rejected(reason) = agent.promise_state(&evaluated).unwrap() else {
        panic!("not rejected");
    };
    let p = parsed(&mut agent, "./p.js");
    let of_p = error_of(&mut agent, &realm, p).unwrap();
    assert!(same(&mut agent, &realm, &reason, &of_p));
    let q = parsed(&mut agent, "./q.js");
    assert_eq!(
        state_of(&mut agent, &realm, q),
        (ModuleStatus::Evaluated, false)
    );
    assert!(error_of(&mut agent, &realm, q).is_none());
    assert_eq!(status(&agent, &root), ModuleStatus::Evaluated);
}

/// A throw at the top level before the first `await` rejects the module's capability: the host
/// gets the pending promise, no throw, and the checkpoint rejects it; for an awaiting module
/// below the first module, and for the first module itself.
#[test]
fn a_throw_before_the_first_await_rejects_in_the_checkpoint() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[("./a.js", "note('a'); throw new TypeError('t'); await 0;")],
        "import './a.js'; note('root');",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(promise(&mut agent, &realm, &evaluated), "Pending");
    let a = parsed(&mut agent, "./a.js");
    assert_eq!(
        state_of(&mut agent, &realm, a),
        (ModuleStatus::EvaluatingAsync, false)
    );
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Rejected(TypeError)"
    );
    assert_eq!(loader(&mut agent).notes, ["a"]);
    assert_eq!(
        state_of(&mut agent, &realm, a),
        (ModuleStatus::Evaluated, false)
    );

    let (mut agent, realm) = crate::modules::agent();
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[],
        "note('r'); throw new RangeError('r'); await 0;",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(promise(&mut agent, &realm, &evaluated), "Pending");
    assert_eq!(status(&agent, &root), ModuleStatus::EvaluatingAsync);
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Rejected(RangeError)"
    );
    assert_eq!(status(&agent, &root), ModuleStatus::Evaluated);
    let PromiseState::Rejected(reason) = agent.promise_state(&evaluated).unwrap() else {
        panic!("not rejected");
    };
    let error = agent.module_evaluation_error(&root).unwrap().unwrap();
    assert!(same(&mut agent, &realm, &reason, &error));
}

/// The body's frame across a suspension: a template object of one site made before and after
/// an `await` is one object; an import read after an `await` sees the exporter's value of that
/// time; a function and a class made after an `await` read the import; `this` stays undefined.
#[test]
fn the_body_frame_is_kept_across_a_suspension() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[(
            "./a.js",
            "export let v = 1; export function bump() { v = 2; }",
        )],
        "import { v, bump } from './a.js'; function tag(s) { return s; } const seen = []; \
         for (let i = 0; i < 2; i++) { seen.push(tag`t`); await 0; } \
         note(String(seen[0] === seen[1])); bump(); await null; const f = () => v; \
         note(String(f())); note(typeof this); class K { static m() { return v; } } await 0; \
         note(String(K.m()));",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    assert_eq!(loader(&mut agent).notes, ["true", "2", "undefined", "2"]);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
}

/// Top-level `await` in the positions of a module body that run: `export default await`, inside
/// `try`/`catch`/`finally`, a `for` loop, `for await`, a labelled block, a computed class
/// element name and a computed property name, a template, call arguments, a destructuring
/// default, a spread and an optional chain.
#[test]
fn await_in_each_position_of_a_module_body_runs() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[("./a.js", "export default await Promise.resolve(5);")],
        "import d from './a.js'; note('d' + d); \
         try { await Promise.reject(new TypeError('r')); } catch (e) { note('caught ' + e.name); } \
         finally { await 0; note('fin'); } \
         for (let i = 0; i < 2; i++) { await i; note('i' + i); } \
         for await (const x of [Promise.resolve(1), 2]) note('x' + x); \
         label: { await 0; note('block'); } \
         class C { [await Promise.resolve('k')] = 1; static [await 'm']() { return 'sm'; } } \
         note(Object.keys(new C()).join() + ' ' + C.m()); \
         const o = { [await 'p']: 1 }; note(Object.keys(o).join()); \
         note(`t${await 'x'}`); \
         const { z = await 'z' } = {}; note(z); \
         note([...await [1, 2]].join()); \
         note(String((await null)?.x)); \
         note('end');",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    assert_eq!(
        loader(&mut agent).notes,
        [
            "d5",
            "caught TypeError",
            "fin",
            "i0",
            "i1",
            "x1",
            "x2",
            "block",
            "k sm",
            "p",
            "tx",
            "z",
            "1,2",
            "undefined",
            "end"
        ]
    );
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
}

/// The early errors that stand once the hold is gone: an `await` in arrow parameters (plain or
/// `async`), in a field initializer, in a static block, in a plain function, and `await` as an
/// identifier, each in a module; in a script `await` is still an identifier and an
/// AwaitExpression outside an `async` function is refused; eval code inside a module body
/// cannot `await`.
#[test]
fn the_early_errors_of_await_stand_after_the_lift() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    for text in [
        "(a = await 0) => a;",
        "async (a = await 0) => a;",
        "class C { x = await 0; }",
        "class C { static { await 0; } }",
        "function f() { await 0; }",
        "var await;",
        "({ await });",
        "export default (x = await 0) => x;",
    ] {
        match agent
            .parse_module(&realm, Source::Utf8(text), None)
            .unwrap()
        {
            Parsed::Errors(_) => {}
            other => panic!("{text:?} answered {other:?}"),
        }
    }
    match agent
        .parse_script(&realm, Source::Utf8("var await = 1; await;"), None)
        .unwrap()
    {
        Parsed::Parsed(_) => {}
        other => panic!("the script answered {other:?}"),
    }
    match agent
        .parse_script(&realm, Source::Utf8("await 0;"), None)
        .unwrap()
    {
        Parsed::Errors(_) => {}
        other => panic!("the script answered {other:?}"),
    }
    let root = loaded(
        &mut agent,
        &realm,
        &[],
        "try { eval('await 0'); } catch (e) { note(e.name); } await 0; note('ok');",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    assert_eq!(loader(&mut agent).notes, ["SyntaxError", "ok"]);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
}

/// The checkpoint turns an `await` of `awaited` takes, in a module body (`module`) or in an
/// `async` function of a script, counted by a chain of promise jobs started before it, with the
/// value it gave.
fn await_turns(in_module: bool, awaited: &str) -> String {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    run(
        &mut agent,
        &realm,
        "var T = { n: 0 }; function tick() { if (T.n < 12) Promise.resolve().then(() => { \
         T.n++; tick(); }); }",
    );
    let body = format!(
        "tick(); const before = T.n; const got = await ({awaited}); \
         note(String(T.n - before) + ' ' + got);"
    );
    if in_module {
        let root = loaded(&mut agent, &realm, &[], &body);
        link(&mut agent, &root);
        let _evaluated = evaluate(&mut agent, &root);
    } else {
        run(
            &mut agent,
            &realm,
            &format!("(async function () {{ {body} }})();"),
        );
    }
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    loader(&mut agent).notes.join(";")
}

/// `#sec-await` in a module body as in an `async` function for `awaited`: the same number of
/// checkpoint turns and the same value, and the thenable's `then` called (noted first) exactly
/// when `awaited` is a thenable.
fn assert_turns_of_an_async_function(awaited: &str) {
    let module = await_turns(true, awaited);
    let function = await_turns(false, awaited);
    assert_eq!(module, function, "{awaited}");
    assert_eq!(
        module.starts_with("then;"),
        awaited.contains("then"),
        "{module}"
    );
}

/// An `await` of a native promise in a module takes the turns of an `async` function.
#[test]
fn an_await_of_a_native_promise_takes_the_turns_of_an_async_function() {
    assert_turns_of_an_async_function("Promise.resolve(1)");
}

/// An `await` of a thenable in a module takes the turns of an `async` function, and its `then`
/// is called.
#[test]
fn an_await_of_a_thenable_takes_the_turns_of_an_async_function() {
    assert_turns_of_an_async_function("{ then(r) { note('then'); r(1); } }");
}

/// An `await` of a value that is no promise in a module takes the turns of an `async` function.
#[test]
fn an_await_of_a_value_takes_the_turns_of_an_async_function() {
    assert_turns_of_an_async_function("1");
}

/// An `await` of a promise of a chain in a module takes the turns of an `async` function.
#[test]
fn an_await_of_a_promise_of_a_chain_takes_the_turns_of_an_async_function() {
    assert_turns_of_an_async_function("Promise.reject(1).catch((x) => x)");
}

/// The patches of the script below record each call of `Promise.prototype.then`, of a
/// `constructor` getter of `Promise.prototype`, of a `Symbol.species` getter of `Promise`, of
/// `Promise.resolve` and of a `then` getter of `Object.prototype`.
const PROMISE_PATCHES: &str = "globalThis.calls = []; \
    Object.defineProperty(Promise.prototype, 'constructor', { get() { calls.push('constructor'); \
    return Promise; }, configurable: true }); \
    Object.defineProperty(Promise, Symbol.species, { get() { calls.push('species'); \
    return Promise; }, configurable: true }); \
    const resolve0 = Promise.resolve; Promise.resolve = function (v) { calls.push('resolve'); \
    return resolve0.call(this, v); }; \
    const then0 = Promise.prototype.then; Promise.prototype.then = function (a, b) { \
    calls.push('then'); return then0.call(this, a, b); }; \
    Object.defineProperty(Object.prototype, 'then', { get() { calls.push('objthen'); \
    return undefined; }, configurable: true });";

/// ExecuteAsyncModule attaches its reactions with PerformPromiseThen and no capability, and the
/// top-level capability is settled with no call: with every patch above made before, a graph of
/// an awaiting module and its importer records no call; and an `await` of a native promise in a
/// module body records what the same `await` records in an `async` function (the `constructor`
/// read of PromiseResolve).
#[test]
fn patched_promise_functions_see_no_call_of_the_graph() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    run(&mut agent, &realm, PROMISE_PATCHES);
    let root = loaded(
        &mut agent,
        &realm,
        &[("./a.js", "await 0; note('a');")],
        "import './a.js'; note('root');",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    run(&mut agent, &realm, "note('calls ' + calls.join());");
    assert_eq!(loader(&mut agent).notes, ["a", "root", "calls "]);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );

    let mut seen = Vec::new();
    for in_module in [true, false] {
        let (mut agent, realm) = crate::modules::agent();
        define_note(&mut agent, &realm);
        run(&mut agent, &realm, PROMISE_PATCHES);
        let body = "const p = new Promise((r) => r(1)); await p; note('calls ' + calls.join());";
        if in_module {
            let root = loaded(&mut agent, &realm, &[], body);
            link(&mut agent, &root);
            let _evaluated = evaluate(&mut agent, &root);
        } else {
            run(
                &mut agent,
                &realm,
                &format!("(async function () {{ {body} }})();"),
            );
        }
        let checkpoint = agent.perform_microtask_checkpoint().unwrap();
        assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
        seen.push(loader(&mut agent).notes.join(";"));
    }
    assert_eq!(seen[0], seen[1]);
}

/// Decision 10 against the premise of the walk for a marked module: an awaiting dependency
/// suspended (`evaluating-async`, its parent recorded), then a later sibling's body cut by the
/// step budget inside the same `evaluate_module`. The checkpoint resumes the dependency, which
/// settles without running the marked first module; `evaluate_module` of the dependency then
/// answers a fulfilled promise, a new importer of it evaluates, and a new importer of the first
/// module answers `ModuleTerminated`.
#[test]
fn a_suspended_dependency_below_a_terminated_evaluation_settles_alone() {
    let (mut agent, realm) = agent_with(Limits {
        steps_per_entry: 1_000,
        ..limits()
    });
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[
            ("./a.js", "note('a1'); await 0; note('a2');"),
            ("./c.js", "for (;;) {}"),
        ],
        "import './a.js'; import './c.js'; note('root');",
    );
    link(&mut agent, &root);
    let ended = agent.evaluate_module(&root).unwrap();
    assert!(
        matches!(ended, Outcome::Terminated(Termination::StepBudget)),
        "{ended:?}"
    );
    let a = parsed(&mut agent, "./a.js");
    let c = parsed(&mut agent, "./c.js");
    assert_eq!(
        state_of(&mut agent, &realm, a),
        (ModuleStatus::EvaluatingAsync, false)
    );
    assert_eq!(
        state_of(&mut agent, &realm, c),
        (ModuleStatus::Evaluating, true)
    );
    assert_eq!(status(&agent, &root), ModuleStatus::Evaluating);
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    assert_eq!(loader(&mut agent).notes, ["a1", "a2"]);
    assert_eq!(
        state_of(&mut agent, &realm, a),
        (ModuleStatus::Evaluated, false)
    );
    assert_eq!(
        (
            status(&agent, &root),
            agent.module_terminated(&root).unwrap()
        ),
        (ModuleStatus::Evaluating, true)
    );
    let of_a = evaluate_ref(&mut agent, &realm, a).unwrap();
    assert_eq!(promise(&mut agent, &realm, &of_a), "Fulfilled(Undefined)");
    let importer = linked_beside(&mut agent, &realm, "import './a.js'; note('n');");
    let of_importer = evaluate(&mut agent, &importer);
    assert_eq!(
        promise(&mut agent, &realm, &of_importer),
        "Fulfilled(Undefined)"
    );
    assert_eq!(loader(&mut agent).notes, ["a1", "a2", "n"]);
    let above = linked_beside(&mut agent, &realm, "import './root.js'; note('m');");
    let refused = agent.evaluate_module(&above);
    assert!(
        matches!(refused, Err(swell::HostError::ModuleTerminated)),
        "{refused:?}"
    );
}

/// A termination inside a settling job cuts the list of AsyncModuleExecutionFulfilled: the
/// first module (which spins) and the root of a second graph wait for the same awaiting module,
/// and the second graph does not depend on the first. Decision 10: the modules the job had
/// gathered and not yet run stay `evaluating-async`, whichever graph they belong to, their
/// promises pending, and no later checkpoint runs them; `evaluate_module` of the second root
/// answers its same pending promise and runs no body. The agent is not faulted: a graph that
/// never shared the awaiting module evaluates and settles.
#[test]
fn a_termination_in_the_settling_job_leaves_an_independent_graph_waiting() {
    let (mut agent, realm) = agent_with(Limits {
        steps_per_entry: 1_000,
        ..limits()
    });
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[
            ("./a.js", "await 0; note('a');"),
            ("./p2.js", "import './a.js'; note('p2');"),
        ],
        "import './a.js'; note('p1'); for (;;) {}",
    );
    link(&mut agent, &root);
    let _first = evaluate(&mut agent, &root);
    let r2 = linked_beside(&mut agent, &realm, "import './p2.js'; note('r2');");
    let second = evaluate(&mut agent, &r2);
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(
        matches!(checkpoint, Outcome::Terminated(Termination::StepBudget)),
        "{checkpoint:?}"
    );
    let p2 = parsed(&mut agent, "./p2.js");
    let waiting = |agent: &mut swell::Agent<Scripted>| {
        (
            state_of(agent, &realm, p2),
            status(agent, &r2),
            promise(agent, &realm, &second),
            loader(agent).notes.clone(),
        )
    };
    let expected = (
        (ModuleStatus::EvaluatingAsync, false),
        ModuleStatus::EvaluatingAsync,
        "Pending".to_string(),
        vec!["a".to_string(), "p1".to_string()],
    );
    assert_eq!(waiting(&mut agent), expected);
    let later = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(later, Outcome::Normal(_)), "{later:?}");
    assert_eq!(waiting(&mut agent), expected);
    let again = evaluate(&mut agent, &r2);
    assert!(same(&mut agent, &realm, &second, &again));
    let more = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(more, Outcome::Normal(_)), "{more:?}");
    assert_eq!(waiting(&mut agent), expected);
    let apart = linked_beside(&mut agent, &realm, "await 0; note('apart');");
    let of_apart = evaluate(&mut agent, &apart);
    let settled = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(settled, Outcome::Normal(_)), "{settled:?}");
    assert_eq!(
        promise(&mut agent, &realm, &of_apart),
        "Fulfilled(Undefined)"
    );
    assert_eq!(loader(&mut agent).notes, ["a", "p1", "apart"]);
}

/// `Slots::AsyncModule` holds the module for the collector: a graph the host no longer roots
/// (its `Module` dropped) is reached, between the end of the awaiting body and the job of
/// onFulfilled, through that closure alone; the checkpoint must settle it (with a collection
/// at every safe point).
#[test]
fn a_graph_the_host_dropped_settles_after_collections() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[("./a.js", "await 0; note('a');")],
        "import './a.js'; note('root');",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    drop(root);
    loader(&mut agent).parsed.clear();
    let collected = agent.collect().unwrap();
    assert!(matches!(collected, Outcome::Normal(_)), "{collected:?}");
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    assert_eq!(loader(&mut agent).notes, ["a", "root"]);
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
}

/// A chain of waiting modules above one awaiting module, each the only parent of the next, on
/// the stack of the smallest limits of the stack tests: GatherAvailableAncestors (fulfilled)
/// and AsyncModuleExecutionRejected walk it without recursion.
#[test]
fn a_long_chain_of_waiting_modules_settles_on_a_small_stack() {
    let limits = crate::support::stack::stack_limits(1);
    let stack = crate::support::host::stack_with_room(limits);
    let length: usize = if cfg!(feature = "collect-every-safe-point") {
        200
    } else {
        2_000
    };
    crate::support::host::stack_thread(stack)
        .spawn(move || {
            for (leaf, expected) in [
                ("await 0;", "Fulfilled(Undefined)"),
                ("await 0; throw new TypeError('x');", "Rejected(TypeError)"),
            ] {
                let (mut agent, realm) = agent_with(limits);
                define_note(&mut agent, &realm);
                let mut sources = vec![("./m0.js".to_string(), leaf.to_string())];
                for i in 1..length {
                    sources.push((format!("./m{i}.js"), format!("import './m{}.js';", i - 1)));
                }
                let table: Vec<(&str, &str)> = sources
                    .iter()
                    .map(|(name, source)| (name.as_str(), source.as_str()))
                    .collect();
                let root = loaded(
                    &mut agent,
                    &realm,
                    &table,
                    &format!("import './m{}.js'; note('root');", length - 1),
                );
                link(&mut agent, &root);
                let evaluated = evaluate(&mut agent, &root);
                let checkpoint = agent.perform_microtask_checkpoint().unwrap();
                assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
                assert_eq!(promise(&mut agent, &realm, &evaluated), expected);
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

/// `host_clean_up_after_job` of [`CLEAN_UP_NOTED`]: a job that ended in a throw is noted as
/// `clean-up <error kind>`; a job that ended normally is not noted.
fn note_clean_up(
    cx: &mut HookCx<'_, Scripted>,
    _realm: Option<RealmRef>,
    result: Result<(), Value>,
) {
    let Err(value) = result else {
        return;
    };
    let line = match cx.error_summary(value).unwrap() {
        Some(summary) => format!("clean-up {}", summary.kind.name()),
        None => "clean-up other".to_string(),
    };
    cx.host_mut()
        .state_mut::<crate::modules::Loader>()
        .notes
        .push(line);
}

/// The hooks of `modules.rs` with [`note_clean_up`].
const CLEAN_UP_NOTED: Hooks = Hooks {
    host_load_imported_module: crate::modules::host_load_imported_module,
    host_clean_up_after_job: note_clean_up,
    ..Hooks::PROVIDED
};

/// A resumption of a suspended module body refused at the re-entry bound (a checkpoint made by
/// a host function, `reentry_depth` 0), as for an `async` function (`engine.md`, decision 3,
/// "`async` functions on suspended frames", item 4; decision 10): the job ends with the
/// `RangeError` of the bound, which `host_clean_up_after_job` gets as `Err`, once; the module
/// stays `evaluating-async` and its promise pending, after the script and after one more
/// checkpoint from the host, which runs nothing.
#[test]
fn a_resumption_refused_at_the_reentry_bound() {
    let (mut agent, realm) = agent_with_hooks(
        CLEAN_UP_NOTED,
        Limits {
            reentry_depth: 0,
            ..limits()
        },
    );
    define_note(&mut agent, &realm);
    define(&mut agent, &realm, "cp", host_checkpoint);
    let root = loaded(&mut agent, &realm, &[], "note('a'); await 0; note('b');");
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    let script = match agent
        .parse_script(&realm, Source::Utf8("cp(); note('after');"), None)
        .unwrap()
    {
        Parsed::Parsed(script) => script,
        other => panic!("{other:?}"),
    };
    let ran = agent.evaluate_script(&script).unwrap();
    assert!(matches!(ran, Outcome::Normal(_)), "{ran:?}");
    let left = |agent: &mut swell::Agent<Scripted>| {
        (
            status(agent, &root),
            promise(agent, &realm, &evaluated),
            loader(agent).notes.clone(),
        )
    };
    let expected = (
        ModuleStatus::EvaluatingAsync,
        "Pending".to_string(),
        ["a", "clean-up RangeError", "cp 1 0", "after"]
            .map(String::from)
            .to_vec(),
    );
    assert_eq!(left(&mut agent), expected);
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    let Outcome::Normal(report) = checkpoint else {
        panic!("{checkpoint:?}");
    };
    assert_eq!((report.promise_jobs, report.host_microtasks), (0, 0));
    assert_eq!(left(&mut agent), expected);
}

/// The graph of figure 5 of `#sec-example-cyclic-module-record-graphs`: A imports B and C, B
/// imports D, D imports A, C imports D and E, every module awaits, E settles before D. Table
/// 44: every module `evaluating-async` after `evaluate_module`, D and E run to their `await`;
/// then E, then D settle, B and C run in [[AsyncEvaluationOrder]] (1 before 3), and A last.
/// Then the cycles of two: both awaiting; only the first module awaiting (the other is
/// `evaluated` at once, and its `evaluate_module` answers the first module's pending promise);
/// only the second awaiting.
#[test]
fn the_draft_example_and_cycles_of_two_run_in_the_draft_order() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    let root = loaded(
        &mut agent,
        &realm,
        &[
            (
                "./b.js",
                "import './d.js'; note('b1'); await 0; note('b2');",
            ),
            (
                "./c.js",
                "import './d.js'; import './e.js'; note('c1'); await 0; note('c2');",
            ),
            (
                "./d.js",
                "import './root.js'; note('d1'); await 0; await 0; note('d2');",
            ),
            ("./e.js", "note('e1'); await 0; note('e2');"),
        ],
        "import './b.js'; import './c.js'; note('a1'); await 0; note('a2');",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(loader(&mut agent).notes, ["d1", "e1"]);
    for (name, found, marked) in graph_states(&mut agent, &realm, &root) {
        assert_eq!(
            (found, marked),
            (ModuleStatus::EvaluatingAsync, false),
            "{name}"
        );
    }
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    assert_eq!(
        loader(&mut agent).notes,
        ["d1", "e1", "e2", "d2", "b1", "c1", "b2", "c2", "a1", "a2"]
    );
    for (name, found, marked) in graph_states(&mut agent, &realm, &root) {
        assert_eq!((found, marked), (ModuleStatus::Evaluated, false), "{name}");
    }
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );

    for (first, second, during, after) in [
        (
            "import './b.js'; note('a1'); await 0; note('a2');",
            "import './root.js'; note('b1'); await 0; note('b2');",
            &["b1"][..],
            &["b1", "b2", "a1", "a2"][..],
        ),
        (
            "import './b.js'; note('a1'); await 0; note('a2');",
            "import './root.js'; note('b');",
            &["b", "a1"][..],
            &["b", "a1", "a2"][..],
        ),
        (
            "import './b.js'; note('a');",
            "import './root.js'; note('b1'); await 0; note('b2');",
            &["b1"][..],
            &["b1", "b2", "a"][..],
        ),
    ] {
        let (mut agent, realm) = crate::modules::agent();
        define_note(&mut agent, &realm);
        let root = loaded(&mut agent, &realm, &[("./b.js", second)], first);
        link(&mut agent, &root);
        let evaluated = evaluate(&mut agent, &root);
        assert_eq!(loader(&mut agent).notes, during, "{first} / {second}");
        assert_eq!(status(&agent, &root), ModuleStatus::EvaluatingAsync);
        let b = parsed(&mut agent, "./b.js");
        let b_status = state_of(&mut agent, &realm, b).0;
        if second == "import './root.js'; note('b');" {
            assert_eq!(b_status, ModuleStatus::Evaluated);
            let of_b = evaluate_ref(&mut agent, &realm, b).unwrap();
            assert!(same(&mut agent, &realm, &evaluated, &of_b));
            assert_eq!(promise(&mut agent, &realm, &of_b), "Pending");
        } else {
            assert_eq!(b_status, ModuleStatus::EvaluatingAsync);
        }
        let checkpoint = agent.perform_microtask_checkpoint().unwrap();
        assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
        assert_eq!(loader(&mut agent).notes, after, "{first} / {second}");
        assert_eq!(
            promise(&mut agent, &realm, &evaluated),
            "Fulfilled(Undefined)"
        );
        assert_eq!(
            state_of(&mut agent, &realm, b),
            (ModuleStatus::Evaluated, false)
        );
    }
}

/// HOST-44 with a suspended body: between two checkpoints no Evaluate runs, so `evaluate_module`
/// of another graph is allowed; a host function called by the body before its first `await`
/// (inside Evaluate) is refused, and one called by the body resumed from a job is allowed.
#[test]
fn host_44_holds_inside_evaluate_only() {
    let (mut agent, realm) = agent();
    define_note(&mut agent, &realm);
    define(&mut agent, &realm, "ev2", evaluate_named);
    let root = loaded(
        &mut agent,
        &realm,
        &[
            ("./a.js", "ev2('./o2.js'); await 0; ev2('./o2.js');"),
            ("./o1.js", "note('o1');"),
            ("./o2.js", "note('o2');"),
        ],
        "import './a.js'; note('root');",
    );
    link(&mut agent, &root);
    let other1 = linked_beside(&mut agent, &realm, "import './o1.js'; note('other1');");
    let _other2 = linked_beside(&mut agent, &realm, "import './o2.js';");
    let evaluated = evaluate(&mut agent, &root);
    let between = evaluate(&mut agent, &other1);
    assert_eq!(
        promise(&mut agent, &realm, &between),
        "Fulfilled(Undefined)"
    );
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(checkpoint, Outcome::Normal(_)), "{checkpoint:?}");
    assert_eq!(
        loader(&mut agent).notes,
        [
            "ev EvaluationInProgress",
            "o1",
            "other1",
            "o2",
            "ev ok",
            "root"
        ]
    );
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
}

/// The host function `q2()`: the two host microtasks of [`queue_two_and_checkpoint`], queued
/// without a checkpoint.
fn queue_two(cx: &mut Cx<'_, Scripted>, _call: HostCall<'_>) -> Completion<Value> {
    for name in ["m1", "m2"] {
        let queued = cx.queue_microtask(Box::new(move |cx: &mut Cx<'_, Scripted>| {
            cx.host_mut()
                .state_mut::<crate::modules::Loader>()
                .notes
                .push(name.to_string());
        }));
        assert!(queued.is_ok(), "{queued:?}");
    }
    Ok(Value::Undefined)
}

thread_local! {
    /// The interrupt handle `intr()` uses.
    static INTERRUPT_HANDLE: std::cell::Cell<Option<swell::InterruptHandle>> =
        const { std::cell::Cell::new(None) };
    /// The realm `sc()` parses its script in.
    static SCRIPT_REALM: std::cell::RefCell<Option<swell::Realm>> =
        const { std::cell::RefCell::new(None) };
}

/// The host function `intr()`: the agent's interrupt flag set.
fn interrupt_now(_cx: &mut Cx<'_, Scripted>, _call: HostCall<'_>) -> Completion<Value> {
    INTERRUPT_HANDLE.with(|slot| {
        if let Some(handle) = slot.take() {
            handle.interrupt();
        }
    });
    Ok(Value::Undefined)
}

/// The host function `sc()`: the script `qc(); note('inner');` parsed and run through its `Cx`.
fn script_inside(cx: &mut Cx<'_, Scripted>, _call: HostCall<'_>) -> Completion<Value> {
    let realm = SCRIPT_REALM
        .with(|slot| {
            slot.borrow()
                .as_ref()
                .map(|realm| cx.realm_ref(realm).unwrap())
        })
        .unwrap();
    let script = match cx
        .parse_script(realm, Source::Utf8("qc(); note('inner');"), None)
        .unwrap()
    {
        Parsed::Parsed(script) => script,
        other => panic!("{other:?}"),
    };
    cx.evaluate_script(script).unwrap()?;
    Ok(Value::Undefined)
}

/// An agent with `note`, `qc`, `q2`, `ev2`, `intr` and `sc`.
fn checkpoint_agent(limits: Limits) -> (swell::Agent<Scripted>, swell::Realm) {
    let (mut agent, realm) = agent_with(limits);
    define_note(&mut agent, &realm);
    define(&mut agent, &realm, "qc", queue_two_and_checkpoint);
    define(&mut agent, &realm, "q2", queue_two);
    define(&mut agent, &realm, "ev2", evaluate_named);
    define(&mut agent, &realm, "intr", interrupt_now);
    define(&mut agent, &realm, "sc", script_inside);
    (agent, realm)
}

/// After an evaluation ended: the host's checkpoint runs what was queued inside it with the
/// counts `expected` and the notes `queued`; a second runs nothing (none twice); `qc()` called
/// by a script then runs its two microtasks at once (HOST-193).
fn drained_then_free(
    agent: &mut swell::Agent<Scripted>,
    realm: &swell::Realm,
    expected: (u64, u64),
    queued: &[&str],
    what: &str,
) {
    loader(agent).notes.clear();
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    let Outcome::Normal(report) = checkpoint else {
        panic!("{what}: {checkpoint:?}");
    };
    assert_eq!(
        (
            (report.promise_jobs, report.host_microtasks),
            loader(agent).notes.clone()
        ),
        (
            expected,
            queued.iter().map(|s| s.to_string()).collect::<Vec<_>>()
        ),
        "{what}: the checkpoint after the evaluation"
    );
    loader(agent).notes.clear();
    let again = agent.perform_microtask_checkpoint().unwrap();
    let Outcome::Normal(report) = again else {
        panic!("{what}: {again:?}");
    };
    assert_eq!(
        (
            (report.promise_jobs, report.host_microtasks),
            loader(agent).notes.len()
        ),
        ((0, 0), 0),
        "{what}: a second checkpoint"
    );
    run(agent, realm, "qc();");
    assert_eq!(
        loader(agent).notes,
        ["m1", "m2", "cp 0 2"],
        "{what}: qc() from a script"
    );
    loader(agent).notes.clear();
}

/// `evaluating` is put back after a body that throws (an end of an evaluation): the
/// microtasks `qc()` queued inside run in the host's checkpoint after it, once, in order,
/// and `qc()` from a script then runs its own at once. The three tests below hold the other
/// ends.
#[test]
fn the_refusal_ends_with_a_throw_of_the_evaluation() {
    let (mut agent, realm) = checkpoint_agent(limits());
    let root = loaded(&mut agent, &realm, &[], "qc(); note('body'); throw 1;");
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(loader(&mut agent).notes, ["cp 0 0", "body"]);
    assert!(promise(&mut agent, &realm, &evaluated).starts_with("Rejected"));
    drained_then_free(&mut agent, &realm, (0, 2), &["m1", "m2"], "throw");
}

/// `evaluating` is put back after the three terminations of an evaluation: by steps, by
/// memory and by an interrupt; the microtasks `qc()` queued inside survive each and run in
/// the host's checkpoint after it, once, in order. The memory budget is reached with 256 KiB
/// of it left (host bytes charged first), so the body's strings stay small.
#[test]
fn the_refusal_ends_with_each_termination_of_the_evaluation() {
    let (mut agent, realm) = checkpoint_agent(Limits {
        steps_per_entry: 1_000,
        ..limits()
    });
    let root = loaded(&mut agent, &realm, &[], "qc(); for (;;) {}");
    link(&mut agent, &root);
    let outcome = agent.evaluate_module(&root).unwrap();
    assert!(
        matches!(outcome, Outcome::Terminated(Termination::StepBudget)),
        "{outcome:?}"
    );
    assert_eq!(loader(&mut agent).notes, ["cp 0 0"]);
    drained_then_free(&mut agent, &realm, (0, 2), &["m1", "m2"], "steps");

    let (mut agent, realm) = checkpoint_agent(limits());
    let root = loaded(
        &mut agent,
        &realm,
        &[],
        "qc(); (function () { var a = []; for (;;) a.push('x'.repeat(4096) + a.length); })();",
    );
    link(&mut agent, &root);
    let eaten = crate::modules::leave_room(&mut agent, &realm, 256 * 1024);
    let outcome = agent.evaluate_module(&root).unwrap();
    assert!(
        matches!(outcome, Outcome::Terminated(Termination::MemoryBudget)),
        "{outcome:?}"
    );
    assert_eq!(loader(&mut agent).notes, ["cp 0 0"]);
    drop(eaten);
    let collected = agent.collect().unwrap();
    assert!(matches!(collected, Outcome::Normal(_)), "{collected:?}");
    drained_then_free(&mut agent, &realm, (0, 2), &["m1", "m2"], "memory");

    let (mut agent, realm) = checkpoint_agent(limits());
    INTERRUPT_HANDLE.with(|slot| slot.set(Some(agent.interrupt_handle())));
    let root = loaded(&mut agent, &realm, &[], "qc(); intr(); for (;;) {}");
    link(&mut agent, &root);
    let outcome = agent.evaluate_module(&root).unwrap();
    assert!(
        matches!(outcome, Outcome::Terminated(Termination::Interrupted)),
        "{outcome:?}"
    );
    assert_eq!(loader(&mut agent).notes, ["cp 0 0"]);
    drained_then_free(&mut agent, &realm, (0, 2), &["m1", "m2"], "interrupt");
}

/// `evaluating` is put back after the answers of `evaluate_module` that run no body or end
/// it early: an `EvaluationInProgress` answer inside, a module `Evaluated` already and a
/// `ModuleStatus { found: New }` answer.
#[test]
fn the_refusal_ends_with_each_answer_of_evaluate_module() {
    let (mut agent, realm) = checkpoint_agent(limits());
    let root = loaded(
        &mut agent,
        &realm,
        &[("./a.js", "note('a');")],
        "import './a.js'; qc(); ev2('./a.js'); note('root');",
    );
    link(&mut agent, &root);
    let evaluated = evaluate(&mut agent, &root);
    assert_eq!(
        loader(&mut agent).notes,
        ["a", "cp 0 0", "ev EvaluationInProgress", "root"]
    );
    drained_then_free(&mut agent, &realm, (0, 2), &["m1", "m2"], "in progress");
    let again = evaluate(&mut agent, &root);
    assert!(same(&mut agent, &realm, &evaluated, &again));
    drained_then_free(&mut agent, &realm, (0, 0), &[], "evaluated already");
    let fresh = module(&mut agent, &realm, "qc();");
    assert!(
        matches!(
            agent.evaluate_module(&fresh),
            Err(swell::HostError::ModuleStatus {
                found: ModuleStatus::New
            })
        ),
        "a module not linked"
    );
    drained_then_free(&mut agent, &realm, (0, 0), &[], "module status");
}

/// `evaluating` is put back after `Cx::evaluate_module` from a script, of a body that ends
/// normally and of one that throws: the microtasks queued inside run when the script's own
/// `qc()` makes its checkpoint, in their order.
#[test]
fn the_refusal_ends_with_cx_evaluate_module_from_a_script() {
    let (mut agent, realm) = checkpoint_agent(limits());
    let root = loaded(
        &mut agent,
        &realm,
        &[("./x.js", "qc(); note('x');"), ("./y.js", "qc(); throw 2;")],
        "import './x.js'; import './y.js';",
    );
    link(&mut agent, &root);
    run(&mut agent, &realm, "ev2('./x.js'); ev2('./y.js'); qc();");
    assert_eq!(
        loader(&mut agent).notes,
        [
            "cp 0 0", "x", "ev ok", "cp 0 0", "ev ok", "m1", "m2", "m1", "m2", "m1", "m2", "cp 0 6"
        ]
    );
    drained_then_free(&mut agent, &realm, (0, 0), &[], "cx.evaluate_module");
}

/// The refusal holds on every path inside `evaluate_module`: `qc()` reached from a function the
/// body calls, a getter, a Proxy trap, a callback of a built-in, a `toString` of a coercion and
/// a script the host function `sc()` runs through its `Cx`. Each answers 0 and 0 and the body
/// goes on; the host's checkpoint runs all twelve microtasks in their order, once.
#[test]
fn the_refusal_holds_on_every_path_inside_the_evaluation() {
    let (mut agent, realm) = checkpoint_agent(limits());
    let root = loaded(
        &mut agent,
        &realm,
        &[],
        "function f() { qc(); } f(); \
         var o = { get g() { qc(); return 1; } }; o.g; \
         var p = new Proxy({}, { get() { qc(); return 2; } }); p.x; \
         [1].map(() => qc()); \
         '' + { toString() { qc(); return ''; } }; \
         sc(); note('body');",
    );
    link(&mut agent, &root);
    SCRIPT_REALM.with(|slot| *slot.borrow_mut() = Some(realm));
    let evaluated = evaluate(&mut agent, &root);
    let realm = SCRIPT_REALM.with(|slot| slot.borrow_mut().take()).unwrap();
    assert_eq!(
        loader(&mut agent).notes,
        [
            "cp 0 0", "cp 0 0", "cp 0 0", "cp 0 0", "cp 0 0", "cp 0 0", "inner", "body"
        ]
    );
    assert_eq!(
        promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
    let queued = ["m1", "m2"].repeat(6);
    drained_then_free(&mut agent, &realm, (0, 12), &queued, "paths");
}

/// The section "Termination" of `async_eval.rs`: a module whose body a termination cut stays
/// `evaluating-async`, not marked, its promise and that of every module waiting for it pending,
/// and no later checkpoint changes them; `evaluate_module` answers the same pending promise and
/// runs no body. Once for a resumed body cut, once for a synchronous body a settling job ran.
#[test]
fn a_body_a_termination_cut_stays_evaluating_async() {
    for (a, root_source, cut) in [
        (
            "await 0; note('a'); for (;;) {}",
            "import './a.js'; note('root');",
            "./a.js",
        ),
        (
            "await 0; note('a');",
            "import './a.js'; note('root'); for (;;) {}",
            "",
        ),
    ] {
        let (mut agent, realm) = checkpoint_agent(Limits {
            steps_per_entry: 1_000,
            ..limits()
        });
        let root = loaded(&mut agent, &realm, &[("./a.js", a)], root_source);
        link(&mut agent, &root);
        let evaluated = evaluate(&mut agent, &root);
        let checkpoint = agent.perform_microtask_checkpoint().unwrap();
        assert!(
            matches!(checkpoint, Outcome::Terminated(Termination::StepBudget)),
            "{checkpoint:?}"
        );
        let module_a = parsed(&mut agent, "./a.js");
        let notes = loader(&mut agent).notes.clone();
        let ran: &[&str] = if cut.is_empty() {
            &["a", "root"]
        } else {
            &["a"]
        };
        assert_eq!(notes, ran, "{root_source}");
        let left = |agent: &mut swell::Agent<Scripted>| {
            (
                state_of(agent, &realm, module_a),
                status(agent, &root),
                agent.module_terminated(&root).unwrap(),
                promise(agent, &realm, &evaluated),
                loader(agent).notes.clone(),
            )
        };
        let expected = (
            (
                if cut.is_empty() {
                    ModuleStatus::Evaluated
                } else {
                    ModuleStatus::EvaluatingAsync
                },
                false,
            ),
            ModuleStatus::EvaluatingAsync,
            false,
            "Pending".to_string(),
            notes,
        );
        assert_eq!(left(&mut agent), expected, "{root_source}");
        let later = agent.perform_microtask_checkpoint().unwrap();
        let Outcome::Normal(report) = later else {
            panic!("{later:?}");
        };
        assert_eq!((report.promise_jobs, report.host_microtasks), (0, 0));
        assert_eq!(left(&mut agent), expected, "{root_source}");
        let again = evaluate(&mut agent, &root);
        assert!(same(&mut agent, &realm, &evaluated, &again));
        let more = agent.perform_microtask_checkpoint().unwrap();
        assert!(matches!(more, Outcome::Normal(_)), "{more:?}");
        assert_eq!(left(&mut agent), expected, "{root_source}");
    }
}
